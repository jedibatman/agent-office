<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { type OutItem, forget, send, useOutbox } from '../answer/outbox'
import { ApiError } from '../api'
import { unfoldTouched } from '../code/unfold'
import { outboxWord } from '../answer/status'
import type { PageWithAnswers } from '../types'
import { realMove, trackPointer } from '../ui/pointer'
import CommentLayer from './CommentLayer.vue'
import ReportBody from './ReportBody.vue'
import { type Anchor, QUOTE_LIMIT, anchorOf, locate, quoteFits, rangeOf, readAnchor } from './anchor'
import { type CommentThread, commentThreads } from './comments'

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
const props = defineProps<{
  page: PageWithAnswers
  /** Threads with a reply you haven't seen (the reply pill's notes). */
  unseen?: ReadonlySet<string>
}>()

/** The registered highlight for comments. report.css styles `::highlight(ao-comment)`. */
const HIGHLIGHT = 'ao-comment'
/** The pinned comment, painted over the others: report.css underlines `::highlight(ao-comment-pinned)`. */
const PINNED = 'ao-comment-pinned'
/** M1's limit on comment text, counted as the service counts it: Unicode scalar values. */
const LIMIT = 4_000

/** The shadow root `ReportBody` draws the report in, once it has, and its host. */
const root = shallowRef<ShadowRoot>()
const host = shallowRef<HTMLElement>()
const layer = ref<InstanceType<typeof CommentLayer>>()
const noneUnseen: ReadonlySet<string> = new Set()

/** The anchor of the current selection, when it is inside the report and short enough to quote. */
const selected = ref<Anchor>()
/** The current selection is inside the report but over the quote limit. */
const tooLong = ref(false)
/** The comment being written: what it quotes, on the version it was selected on. */
const draft = ref<{ anchor: Anchor; version: number }>()
const text = ref('')
const box = ref<HTMLTextAreaElement>()

const trimmed = computed(() => text.value.trim())
const count = computed(() => Array.from(trimmed.value).length)
const over = computed(() => count.value > LIMIT)
const canSend = computed(() => count.value > 0 && !over.value)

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

/** `ReportBody` has written the report (again): the old selection is gone, and the comments are drawn anew. */
function filled(body: ShadowRoot): void {
  root.value = body
  host.value = body.host as HTMLElement
  selected.value = undefined
  tooLong.value = false
  paintAndUnfold(body)
}

/**
 * A code view coloured after `filled`, replacing text nodes the highlights
 * and the selection ran over: paint again, and put the selection back from
 * its offsets, which colouring doesn't move (add-code-blocks D14).
 */
function recoloured(body: ShadowRoot): void {
  root.value = body
  const anchor = selected.value
  const range = anchor ? rangeOf(body, anchor.start, anchor.end) : null
  if (range) {
    document.getSelection()?.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset)
  }
  paintAndUnfold(body)
}

/** Reads the selection through `getComposedRanges`, which sees into the shadow root. */
function onSelection(): void {
  const shown = root.value
  const selection = document.getSelection()
  const range = shown && selection ? selection.getComposedRanges({ shadowRoots: [shown] })[0] : undefined
  const anchor = shown && range && !range.collapsed ? anchorOf(shown, range) : null
  if (!anchor || anchor.quote.trim() === '') {
    selected.value = undefined
    tooLong.value = false
    return
  }
  tooLong.value = !quoteFits(anchor.quote)
  selected.value = tooLong.value ? undefined : anchor
}

function startComment(): void {
  if (!selected.value) return
  draft.value = { anchor: selected.value, version: props.page.version }
  void nextTick(() => box.value?.focus())
}

function cancel(): void {
  draft.value = undefined
  text.value = ''
}

function sendComment(): void {
  const d = draft.value
  if (!d || !canSend.value) return
  const clientId = ulid()
  const item: Omit<OutItem, 'state'> = {
    clientId,
    pageId: props.page.id,
    body: {
      kind: 'comment',
      version: d.version,
      client_id: clientId,
      data: { text: trimmed.value },
      anchor: { start: d.anchor.start, end: d.anchor.end, quote: d.anchor.quote },
    },
  }
  sent.value = [...sent.value, { ...item, state: 'sending' }]
  // A refused comment stays in the outbox, failed, until it is dismissed; its copy here goes now,
  // so whatever forgets it later can't bring it back as sending.
  void send(item).then((result) => {
    if (result instanceof ApiError) sent.value = sent.value.filter((s) => s.clientId !== clientId)
  })
  cancel()
}

onMounted(() => {
  trackPointer()
  document.addEventListener('selectionchange', onSelection)
})

onBeforeUnmount(() => {
  document.removeEventListener('selectionchange', onSelection)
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
    <div v-if="selected || tooLong" class="comment-bar">
      <p v-if="tooLong" class="problem">Comments can quote at most {{ QUOTE_LIMIT }} characters.</p>
      <button v-else type="button" class="primary" @mousedown.prevent @click="startComment">Comment</button>
    </div>
    <div v-if="draft" class="comment-form" role="form" aria-label="Comment on the Report">
      <blockquote class="answer-quote">{{ draft.anchor.quote }}</blockquote>
      <textarea ref="box" v-model="text" aria-label="Comment" rows="3" placeholder="What should change here?"></textarea>
      <div class="message-tools">
        <span class="counter" :class="{ over }">{{ count.toLocaleString() }} / {{ LIMIT.toLocaleString() }}</span>
        <span class="comment-actions">
          <button type="button" @click="cancel">Cancel</button>
          <button type="button" class="primary" :disabled="!canSend" @click="sendComment">Send Comment</button>
        </span>
      </div>
      <p v-if="over" class="problem" role="alert">Comments are limited to {{ LIMIT.toLocaleString() }} characters.</p>
    </div>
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
