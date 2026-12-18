<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { type OutItem, forget, send, useOutbox } from '../answer/outbox'
import { ApiError } from '../api'
import { unfoldTouched } from '../code/unfold'
import { outboxWord } from '../answer/status'
import type { PageWithAnswers } from '../types'
import { realMove, trackPointer } from '../ui/pointer'
import CommentBox from './CommentBox.vue'
import CommentControl from './CommentControl.vue'
import CommentLayer from './CommentLayer.vue'
import CommentStatus from './CommentStatus.vue'
import ReportBody from './ReportBody.vue'
import { type Anchor, QUOTE_LIMIT, anchorOf, locate, quoteFits, rangeOf, readAnchor } from './anchor'
import { type CommentThread, commentThreads } from './comments'
import { selectionFinisher } from './finish'
import { lineBoxes } from './layer'

// A report: the service's `report_html`, drawn by `ReportBody` (sanitised
// into an open shadow root with its own stylesheet), and comments on what
// you select in it. Comments on the version shown are highlighted with the
// CSS Custom Highlight API, which leaves the report's DOM alone. A highlight
// inside folded code would never show, so each fill or recolour opens the
// folds the comments touch (add-code-blocks D15); a later repaint leaves a
// fold the reader closed again alone.
//
// Comments still in the outbox are painted too, from when they are sent,
// except one the outbox has given up on (add-comment-popover D23). The
// comment layer beside the report draws rings and markers; the pointer over
// the report hovers every highlight under it (D18), and a marker pins its
// comment, underlined through a second highlight (D7, D20).
//
// A comment starts at a finished selection (D2): `selectionchange` only
// records what is selected, and the Comment control shows at the selection's
// end once the selection is finished (`finish.ts`). A changed selection takes
// it away. Comment opens the compose box in its place (D3), which keeps the
// anchor and version it was opened with until it sends or closes, wherever
// the agent's new versions move the text. Escape closes one surface per press
// (D28), and a polite status says what screen readers can't see (D29).
const props = defineProps<{
  page: PageWithAnswers
  /** Threads with a reply you haven't seen (the reply pill's notes). */
  unseen?: ReadonlySet<string>
}>()

/** The registered highlight for comments. report.css styles `::highlight(ao-comment)`. */
const HIGHLIGHT = 'ao-comment'
/** The pinned comment, painted over the others: report.css underlines `::highlight(ao-comment-pinned)`. */
const PINNED = 'ao-comment-pinned'
/** The shadow root `ReportBody` draws the report in, once it has, and its host. */
const root = shallowRef<ShadowRoot>()
const host = shallowRef<HTMLElement>()
const layer = ref<InstanceType<typeof CommentLayer>>()
const status = ref<InstanceType<typeof CommentStatus>>()
const noneUnseen: ReadonlySet<string> = new Set()

/** What a selection in the report quotes, on the version it was made on, and whether that is over the limit. */
interface Picked {
  anchor: Anchor
  version: number
  tooLong: boolean
}

/** The current selection in the report, recorded on every `selectionchange`; undefined when there is none to comment on. */
let selected: Picked | undefined
/** The Comment control: what it offers to quote, and the end of the selection's last line box in page coordinates. */
const control = shallowRef<Picked & { at: { x: number; y: number; height: number } }>()
/**
 * A selection whose control was closed (Escape) or used (Comment): finishing
 * it again, as releasing that very key does, offers nothing until the
 * selection changes.
 */
let spent: Anchor | undefined
/** The comment being written: what it quotes, on the version it was selected on, and where its box hangs. */
interface Draft {
  anchor: Anchor
  version: number
  at: { x: number; y: number }
}
const draft = shallowRef<Draft>()
/** What had focus before Comment was pressed: the compose box gives it back when it closes. */
let returnFocus: Element | null = null
/** Whether focus was on the control itself when Comment was pressed (from the keyboard): the control goes, so the box gives focus back to the text instead. */
let fromControl = false
const controlView = ref<InstanceType<typeof CommentControl>>()
/** Narrow windows put the control below the line, clear of the system's selection menu (D15). */
const narrow = ref(false)

const outbox = useOutbox(() => props.page.id)
/** This page's comments still on their way, or refused. */
const pending = computed(() => outbox.value.filter((i) => i.body.kind === 'comment'))

/**
 * Comments this view sent, kept until the page lists them. The outbox lets
 * go of a comment as soon as the service stores it, before the page reads it
 * back; meanwhile it is still painted from here, so nothing flickers (D23).
 * A refused one goes from here at once; the outbox keeps it, failed and
 * unpainted, until it is dismissed.
 */
const sent = shallowRef<OutItem[]>([])
/** The outbox's items, with those sent from here that are stored but not listed yet. */
const inFlight = computed(() => {
  const live = outbox.value
  return [...live, ...sent.value.filter((s) => !live.some((i) => i.clientId === s.clientId))]
})
watch(
  () => props.page.answers,
  (answers) => {
    const listed = new Set(answers.map((a) => a.client_id))
    if (sent.value.some((s) => listed.has(s.clientId))) sent.value = sent.value.filter((s) => !listed.has(s.clientId))
  },
)

function dismiss(clientId: string): void {
  forget(clientId)
  sent.value = sent.value.filter((s) => s.clientId !== clientId)
}

/** Every comment thread on the page, stored or on its way. */
const threads = computed(() => commentThreads(props.page.answers, props.page.replies, inFlight.value))
/** The comments painted on the version shown, in document order, with their ranges. */
const painted = shallowRef<{ thread: CommentThread; range: Range }[]>([])
/** The pinned comment, by client id: it keeps its pin when the stored comment replaces the sent one. */
const pinnedClient = ref<string>()
const pinned = computed(() => threads.value.find((t) => t.clientId === pinnedClient.value)?.id)
/** The comments under the pointer, in document order. */
const hovered = shallowRef<string[]>([])

function itemText(data: unknown): string {
  const t = (data as { text?: unknown } | null)?.text
  return typeof t === 'string' ? t : ''
}

function itemQuote(anchor: unknown): string {
  return readAnchor(anchor)?.quote ?? ''
}

/**
 * Draws the comments on the version shown, stored or on their way (older
 * ones are listed only; one the outbox gave up on isn't drawn), and returns
 * their ranges, in document order.
 */
function paint(): Range[] {
  const shown = root.value
  if (!shown || typeof Highlight === 'undefined') return []
  const found: { thread: CommentThread; range: Range }[] = []
  for (const thread of threads.value) {
    if (thread.version !== props.page.version || thread.state.kind === 'not_sent') continue
    const range = locate(shown, thread.anchor)
    if (range) found.push({ thread, range })
  }
  found.sort((a, b) => a.range.compareBoundaryPoints(Range.START_TO_START, b.range) || a.range.compareBoundaryPoints(Range.END_TO_END, b.range))
  const old = painted.value
  // The same text as painted (a state changed, or the stored comment replaced the sent one): the
  // highlight is left as it is, so nothing is drawn again.
  const same = found.length === old.length && found.every((p, i) => sameRange(p.range, old[i]?.range))
  painted.value = same ? found.map((p, i) => ({ thread: p.thread, range: old[i]?.range ?? p.range })) : found
  const ranges = painted.value.map((p) => p.range)
  if (!same) {
    if (ranges.length > 0) CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges))
    else CSS.highlights.delete(HIGHLIGHT)
  }
  paintPinned()
  return ranges
}

function sameRange(a: Range, b: Range | undefined): boolean {
  return (
    b !== undefined &&
    a.startContainer === b.startContainer &&
    a.startOffset === b.startOffset &&
    a.endContainer === b.endContainer &&
    a.endOffset === b.endOffset
  )
}

/** The range `ao-comment-pinned` holds now. */
let pinnedRange: Range | undefined

/** Underlines the pinned comment's range, over the others. */
function paintPinned(): void {
  if (typeof Highlight === 'undefined') return
  const range = painted.value.find((p) => p.thread.id === pinned.value)?.range
  if (range === pinnedRange) return
  pinnedRange = range
  if (!range) {
    CSS.highlights.delete(PINNED)
    return
  }
  const highlight = new Highlight(range)
  highlight.priority = 1
  CSS.highlights.set(PINNED, highlight)
}

/** A marker was pressed (a click, or Enter or Space on it): pins its comment, or unpins it if it is pinned. */
function pin(id: string): void {
  const thread = threads.value.find((t) => t.id === id)
  if (!thread) return
  pinnedClient.value = pinnedClient.value === thread.clientId ? undefined : thread.clientId
}

/** Where the pointer last really moved over the report, waiting for the next frame's hover test. */
let pointer: { x: number; y: number } | undefined
let pointerFrame = 0

/** Hovers every highlight under the pointer (D18): only on a real move with no button down, once per frame. */
function onPointerMove(e: PointerEvent): void {
  if (e.pointerType === 'touch' || e.buttons !== 0 || !realMove(e)) return
  pointer = { x: e.clientX, y: e.clientY }
  if (pointerFrame !== 0) return
  pointerFrame = requestAnimationFrame(() => {
    pointerFrame = 0
    if (!pointer) return
    const ids = layer.value?.hitAt(pointer.x, pointer.y) ?? []
    if (ids.length !== hovered.value.length || ids.some((id, i) => id !== hovered.value[i])) hovered.value = ids
  })
}

function onPointerLeave(): void {
  pointer = undefined
  if (hovered.value.length > 0) hovered.value = []
}

/** Paints, then opens the folded code the comments touch. Opening changes no text, so the ranges stay valid. */
function paintAndUnfold(body: ShadowRoot): void {
  unfoldTouched(body, paint())
}

/** `ReportBody` has written the report (again): the comments are drawn anew, and the selection read again. */
function filled(body: ShadowRoot): void {
  root.value = body
  host.value = body.host as HTMLElement
  onSelection()
  paintAndUnfold(body)
}

/**
 * A code view coloured after `filled`, replacing text nodes the highlights
 * and the selection ran over: paint again, and put the selection back from
 * its offsets, which colouring doesn't move (add-code-blocks D14), so the
 * Comment control stays where it is, for the same quote.
 */
function recoloured(body: ShadowRoot): void {
  root.value = body
  const anchor = selected?.anchor
  const range = anchor ? rangeOf(body, anchor.start, anchor.end) : null
  if (range) {
    document.getSelection()?.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset)
  }
  paintAndUnfold(body)
}

const sameAnchor = (a: Anchor | undefined, b: Anchor | undefined) =>
  a !== undefined && b !== undefined && a.start === b.start && a.end === b.end && a.quote === b.quote

/** The selection in the report, through `getComposedRanges`, which sees into the shadow root. */
function readSelection(): (Picked & { range: StaticRange }) | undefined {
  const shown = root.value
  const selection = document.getSelection()
  const range = shown && selection ? selection.getComposedRanges({ shadowRoots: [shown] })[0] : undefined
  const anchor = shown && range && !range.collapsed ? anchorOf(shown, range) : null
  if (!range || !anchor || anchor.quote.trim() === '') return undefined
  return { anchor, version: props.page.version, tooLong: !quoteFits(anchor.quote), range }
}

/** Records the selection; a changed one takes the Comment control away (it is offered again once finished). */
function onSelection(): void {
  const now = readSelection()
  selected = now && { anchor: now.anchor, version: now.version, tooLong: now.tooLong }
  if (!sameAnchor(spent, selected?.anchor)) spent = undefined
  if (control.value && !sameAnchor(control.value.anchor, selected?.anchor)) control.value = undefined
}

/** The end of a range's last line box in the report, in page coordinates. */
function endOf(range: AbstractRange): { x: number; y: number; height: number } | undefined {
  const shown = root.value
  if (!shown) return undefined
  const lines = lineBoxes(shown, range, new DOMRect())
  const last = lines.boxes[lines.boxes.length - 1]
  const end = lines.end ?? (last && { x: last.left + last.width, y: last.top, height: last.height })
  return end && { x: end.x + window.scrollX, y: end.y + window.scrollY, height: end.height }
}

/** A selection was finished (D2): offer the Comment control at its end, or take it away if there's nothing to comment on. */
function onFinish(): void {
  const now = readSelection()
  if (!now) {
    control.value = undefined
    return
  }
  if (sameAnchor(spent, now.anchor) || sameAnchor(control.value?.anchor, now.anchor)) return
  const at = endOf(now.range)
  if (!at) return
  control.value = { anchor: now.anchor, version: now.version, tooLong: now.tooLong, at }
  status.value?.say(now.tooLong ? `Comments can quote at most ${QUOTE_LIMIT} characters.` : 'Comment available')
}

/** The window changed size and the text may have wrapped anew: the control and the compose box move with it. */
function onResize(): void {
  const c = control.value
  const now = c && readSelection()
  const at = c && now && sameAnchor(now.anchor, c.anchor) ? endOf(now.range) : undefined
  if (c && at) control.value = { ...c, at }
  const d = draft.value
  const shown = root.value
  const range = d && shown && d.version === props.page.version ? locate(shown, d.anchor) : null
  const end = range ? endOf(range) : undefined
  if (d && end) draft.value = { ...d, at: { x: end.x, y: end.y + end.height } }
}

/** Closes the Comment control; the same selection, finished again, doesn't bring it back. */
function closeControl(): void {
  spent = control.value?.anchor
  control.value = undefined
}

/** The element with focus, looking into shadow roots (the report's own controls, a chart's Show Table). */
function deepActive(): Element | null {
  let el = document.activeElement
  while (el?.shadowRoot?.activeElement) el = el.shadowRoot.activeElement
  return el
}

function startComment(): void {
  const c = control.value
  if (!c || c.tooLong) return
  returnFocus = deepActive()
  fromControl = returnFocus?.closest('[data-comment-surface="control"]') != null
  draft.value = { anchor: c.anchor, version: c.version, at: { x: c.at.x, y: c.at.y + c.at.height } }
  closeControl()
}

/**
 * Closes the compose box and gives focus back to where it was before Comment
 * was pressed; or, when that was the control, which went with the box, to
 * the text (D3). Only while focus is still in the box and nothing newer is
 * selected in the report: a newer selection, its control and focus are left
 * alone.
 */
function closeDraft(sent = false): void {
  const d = draft.value
  const inBox = deepActive()?.closest('[data-comment-surface="box"]') != null
  draft.value = undefined
  const back = returnFocus
  const toText = fromControl
  returnFocus = null
  fromControl = false
  if (d && toText) {
    if (inBox && !readSelection()) void nextTick(() => backToText(d, sent))
  } else if (back instanceof HTMLElement && back !== document.body && back.isConnected) back.focus({ preventScroll: true })
}

/**
 * Cancelled with the quote still where it was selected: the selection and
 * the control come back, with focus on Comment (a further Escape closes the
 * control, D28). Sent, or with the quote gone from there: a caret at the
 * quote's end, where it is still in the report, so caret browsing goes on
 * from there.
 */
function backToText(d: Draft, sent: boolean): void {
  const shown = root.value
  const selection = document.getSelection()
  const found = shown ? locate(shown, d.anchor) : null
  if (!selection || !found) return
  if (!sent && d.version === props.page.version) {
    selection.setBaseAndExtent(found.startContainer, found.startOffset, found.endContainer, found.endOffset)
    const now = readSelection()
    const at = now && sameAnchor(now.anchor, d.anchor) ? endOf(now.range) : undefined
    if (now && at) {
      spent = undefined
      control.value = { anchor: now.anchor, version: now.version, tooLong: now.tooLong, at }
      void nextTick(() => controlView.value?.focus())
      return
    }
  }
  selection.collapse(found.endContainer, found.endOffset)
}

function sendComment(text: string): void {
  const d = draft.value
  if (!d) return
  const clientId = ulid()
  const item: Omit<OutItem, 'state'> = {
    clientId,
    pageId: props.page.id,
    body: {
      kind: 'comment',
      version: d.version,
      client_id: clientId,
      data: { text },
      anchor: { start: d.anchor.start, end: d.anchor.end, quote: d.anchor.quote },
    },
  }
  sent.value = [...sent.value, { ...item, state: 'sending' }]
  // A refused comment stays in the outbox, failed, until it is dismissed; its copy here goes now,
  // so whatever forgets it later can't bring it back as sending.
  void send(item).then((result) => {
    if (result instanceof ApiError) sent.value = sent.value.filter((s) => s.clientId !== clientId)
  })
  closeDraft(true)
  status.value?.say('Comment sent')
}

/** Text boxes keep their own Escape (the message box clears its chip, say). */
function isTextBox(el: Element | null): boolean {
  return (
    el instanceof HTMLTextAreaElement ||
    el instanceof HTMLInputElement ||
    el instanceof HTMLSelectElement ||
    (el instanceof HTMLElement && el.isContentEditable)
  )
}

/**
 * Escape closes one comment surface per press (D28): the one focus is in;
 * otherwise, unless focus is in another dialog, popover or text box, the
 * first open of the compose box, then the Comment control. (Group 4 adds the
 * hover card, a card's reply box and the pinned card.) An Escape something
 * else has handled is left alone.
 */
function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.defaultPrevented || e.isComposing) return
  const focused = document.activeElement
  const surface = focused?.closest('[data-comment-surface]')?.getAttribute('data-comment-surface')
  if (surface === 'box' && draft.value) closeDraft()
  else if (surface === 'control' && control.value) closeControl()
  else if (surface) return
  else if (focused?.closest('dialog, [popover], [role="dialog"], [role="alertdialog"]') || isTextBox(focused)) return
  else if (draft.value) closeDraft()
  else if (control.value) closeControl()
  else return
  e.preventDefault()
}

let stopFinishing: (() => void) | undefined
let narrowQuery: MediaQueryList | undefined
const onNarrow = () => (narrow.value = narrowQuery?.matches ?? false)

onMounted(() => {
  trackPointer()
  document.addEventListener('selectionchange', onSelection)
  document.addEventListener('keydown', onKeydown)
  const coarse = window.matchMedia('(pointer: coarse)')
  stopFinishing = selectionFinisher(document, onFinish, { coarse: () => coarse.matches })
  narrowQuery = window.matchMedia('(width < 40rem)')
  onNarrow()
  narrowQuery.addEventListener('change', onNarrow)
  window.addEventListener('resize', onResize)
})

onBeforeUnmount(() => {
  document.removeEventListener('selectionchange', onSelection)
  document.removeEventListener('keydown', onKeydown)
  stopFinishing?.()
  narrowQuery?.removeEventListener('change', onNarrow)
  window.removeEventListener('resize', onResize)
  if (pointerFrame !== 0) cancelAnimationFrame(pointerFrame)
  if (typeof Highlight !== 'undefined') {
    CSS.highlights.delete(HIGHLIGHT)
    CSS.highlights.delete(PINNED)
  }
  root.value = undefined
})

watch([threads, () => props.page.version], () => paint())
watch(pinned, paintPinned)
</script>

<template>
  <section class="report" aria-label="Report">
    <ReportBody
      class="report-host"
      :html="page.report_html ?? ''"
      :charts="page.data.format === 'markdown'"
      :state="page.state"
      :interactive="true"
      @filled="filled"
      @recoloured="recoloured"
      @charted="layer?.place()"
      @pointermove="onPointerMove"
      @pointerleave="onPointerLeave"
    />
    <CommentLayer
      ref="layer"
      :root="root"
      :host="host"
      :painted="painted"
      :hovered="hovered"
      :pinned="pinned"
      :unseen="unseen ?? noneUnseen"
      @pin="pin"
    />
    <CommentControl v-if="control" ref="controlView" :at="control.at" :too-long="control.tooLong" :narrow="narrow" @comment="startComment" />
    <CommentBox
      v-if="draft"
      role="form"
      aria-label="Comment on the Report"
      :quote="draft.anchor.quote"
      label="Comment"
      verb="Comment"
      :at="draft.at"
      :sheet="false"
      @send="sendComment"
      @cancel="closeDraft()"
    />
    <CommentStatus ref="status" />
    <ul v-if="pending.length > 0" class="comment-outbox">
      <li v-for="item in pending" :key="item.clientId">
        <blockquote class="answer-quote">{{ itemQuote(item.body.anchor) }}</blockquote>
        <span class="answer-text">{{ itemText(item.body.data) }}</span>
        <span class="muted outbox-state">{{ outboxWord(item.state, item.code) }}</span>
        <button v-if="item.state === 'failed'" type="button" @click="dismiss(item.clientId)">Dismiss</button>
      </li>
    </ul>
  </section>
</template>
