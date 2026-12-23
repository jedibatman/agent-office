<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { type OutItem, forget, send, useOutbox } from '../answer/outbox'
import { ApiError } from '../api'
import { unfoldTouched } from '../code/unfold'
import { chipQuote, threadDomId } from '../answer/threads'
import type { PageWithAnswers } from '../types'
import { realMove, trackPointer } from '../ui/pointer'
import CommentBox from './CommentBox.vue'
import CommentControl from './CommentControl.vue'
import CommentLayer from './CommentLayer.vue'
import CommentSheet from './CommentSheet.vue'
import CommentStatus from './CommentStatus.vue'
import ThreadCard from './ThreadCard.vue'
import { type Anchor, QUOTE_LIMIT, anchorOf, locate, quoteFits, rangeOf, textNodes, walk } from './anchor'
import { selectionFinisher } from './finish'
import { type Box, type Scrollers, lineBoxes } from './layer'
import type { Drawn, Root } from './roots'
import { type CommentThread, type CommentsShown, commentThreads } from './threads'

// Comments on what you select in a page's roots (add-comments-everywhere
// D15): today a report's body, in the shadow root `ReportBody` draws it in.
// The page mounts this right after the report, so its markers follow the
// report in the tab order, and says each time the report is drawn (`drawn`).
//
// Comments on the version shown are highlighted with the CSS Custom Highlight
// API, which leaves the report's DOM alone. A highlight inside folded code
// would never show, so each fill or recolour opens the folds the comments
// touch (add-code-blocks D15); a later repaint leaves a fold the reader
// closed again alone.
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
//
// A thread shows behind its highlight (D5): resting the pointer on a
// highlight, after a real move, or focusing its marker shows a hover card
// listing every thread there; a single click on the highlight, a card's pin,
// or Enter or Space on the marker pins one card, docked at the column's right
// edge. Nothing the agent does opens, closes or moves a card. A pinned card
// offers Reply once the agent has replied (D21).
//
// A narrow window uses the bottom sheet (D15): under 56 rem a pinned thread
// opens there instead of docking beside the column; under 40 rem no hover
// card shows, a tap on a highlight pins it into the sheet, and Comment opens
// the compose box there too. Nothing here prevents `contextmenu` or
// `selectstart`, so the system's own selection menu works.
//
// The page lists every comment in the Comments index under the report (D8):
// this view hands it the threads, their order in the report and the threads
// a card shows now (`comments`), says when a card has stayed open long
// enough to count as read (`seen`, D22), and opens a thread for the index's
// or the pill's Show (`showThread`).
const props = defineProps<{
  page: PageWithAnswers
  /** What comments can be made in; a report's body once it has been drawn. */
  roots: readonly Root[]
  /** Threads with a reply you haven't seen (the reply pill's notes). */
  unseen?: ReadonlySet<string>
}>()

/**
 * `seen` names a thread whose card has stayed open a moment (D22); `comments`
 * hands the page what the Comments index lists and the pill counts as open,
 * whenever that changes.
 */
const emit = defineEmits<{ seen: [thread: string]; comments: [shown: CommentsShown] }>()

/** The registered highlight for comments. highlight.css styles `::highlight(ao-comment)`. */
const HIGHLIGHT = 'ao-comment'
/** The pinned comment, painted over the others: highlight.css underlines `::highlight(ao-comment-pinned)`. */
const PINNED = 'ao-comment-pinned'
/** The report's shadow root, once its body has been drawn in it, and its host. */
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
/**
 * The comment being written: what it quotes, on the version it was selected
 * on, where its box hangs, and its text so far, kept here so a new window
 * width can move the box into the sheet or out of it without losing a word.
 * Comment pressed again on a newer selection starts a new draft that keeps
 * the text (D3). `key` is new for each press of Comment, and `autofocus`
 * says the box takes focus as it opens: true when Comment opened it, false
 * once a new window width moves it (focus then goes back to whatever had it).
 */
interface Draft {
  anchor: Anchor
  version: number
  at: { x: number; y: number }
  text: string
  key: number
  autofocus: boolean
}
const draft = shallowRef<Draft>()
let drafts = 0
const draftText = computed({
  get: () => draft.value?.text ?? '',
  set: (text: string) => {
    if (draft.value) draft.value = { ...draft.value, text }
  },
})
const composeView = ref<InstanceType<typeof CommentBox>>()
/** What had focus before Comment was pressed: the compose box gives it back when it closes. */
let returnFocus: Element | null = null
/** Whether focus was on the control itself when Comment was pressed (from the keyboard): the control goes, so the box gives focus back to the text instead. */
let fromControl = false
const controlView = ref<InstanceType<typeof CommentControl>>()
/** Under 40 rem: no hover cards, the compose box in the sheet, and the control below the line, clear of the system's selection menu (D15). */
const narrow = ref(false)
/** Under 56 rem: a pinned thread opens in the bottom sheet instead of docking beside the column (D15). */
const medium = ref(false)
const sheetView = ref<InstanceType<typeof CommentSheet>>()

const outbox = useOutbox(() => props.page.id)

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
const byClient = (clientId: string) => threads.value.find((t) => t.clientId === clientId)
const pinnedThread = computed(() => (pinnedClient.value === undefined ? undefined : byClient(pinnedClient.value)))
const pinned = computed(() => pinnedThread.value?.id)
/** The comments under the pointer, in document order. */
const hovered = shallowRef<string[]>([])

/**
 * Draws the comments on the version shown, stored or on their way (older
 * ones are listed only; one the outbox gave up on isn't drawn), and returns
 * their ranges, in document order.
 */
function paint(): Range[] {
  const shown = root.value
  if (!shown || typeof Highlight === 'undefined') return []
  const found: { thread: CommentThread; range: Range }[] = []
  // One walk of the report's text serves every comment.
  const walked = walk(shown)
  for (const thread of threads.value) {
    // Only the comment itself counts: a refused reply-back leaves its stored comment painted.
    if (thread.version !== props.page.version || thread.entries[0]?.state?.kind === 'not_sent') continue
    const range = locate(shown, thread.anchor, walked)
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

/** Hover card timings (D24): rest before it opens, and grace after the pointer has left highlight and card. */
const HOVER_REST_MS = 300
const HOVER_GRACE_MS = 250
/** How far a click's pointer may move between down and up and still pin (D5). */
const CLICK_SLOP = 4
/** How long a card must stay open before its thread counts as seen: past a double-click, so a flash counts for nothing. */
const SEEN_AFTER_MS = 500
/** The cards' element ids, which the markers name (D29). */
const PREVIEW_ID = 'comment-card-preview'
const PINNED_ID = 'comment-card-pinned'

/** Where a card hangs: its highlights' line boxes and the report column, in page coordinates (D19). */
interface CardPlace {
  boxes: Box[]
  column: DOMRect
  /** For a thread with no highlight: the element it docks level with. */
  dockTo?: HTMLElement
}

/** The hover card: its threads by client id, what opened it, and where it hangs. */
const preview = shallowRef<{ clients: string[]; via: 'pointer' | 'focus'; place: CardPlace }>()
/** Where the pinned card hangs. */
const pinnedPlace = shallowRef<CardPlace>()
const previewCard = ref<InstanceType<typeof ThreadCard>>()
const pinnedCard = ref<InstanceType<typeof ThreadCard>>()
/**
 * Each thread's reply box, by the thread's client id: absent while closed,
 * else its text, kept across a move to or from the sheet. A reply with text
 * in it outlives its card: closing the card (a click on its highlight, the
 * first click of a double-click, Comment taking the sheet) keeps it, and it
 * is there again when the thread is next pinned. An empty one closes with
 * its card.
 */
const replies = shallowRef<ReadonlyMap<string, string>>(new Map())
const pinnedReplyText = computed({
  get: () => (pinnedClient.value === undefined ? undefined : replies.value.get(pinnedClient.value)),
  set: (text: string | undefined) => {
    const client = pinnedClient.value
    if (client !== undefined) setReply(client, text)
  },
})

function setReply(client: string, text: string | undefined): void {
  if (replies.value.get(client) === text) return
  const next = new Map(replies.value)
  if (text === undefined) next.delete(client)
  else next.set(client, text)
  replies.value = next
}
/** The hover card's threads; the pinned one adds nothing there (D5). */
const previewThreads = computed(() =>
  (preview.value?.clients ?? []).map(byClient).filter((t): t is CommentThread => t !== undefined && t.id !== pinned.value),
)
const previewIds = computed(() => previewThreads.value.map((t) => t.id))

/** Measures where a card for `ids` hangs now: their highlights' line boxes, or, with none, the thread's row. */
function placeOf(ids: readonly string[]): CardPlace | undefined {
  const shown = root.value
  const box = host.value?.getBoundingClientRect()
  if (!shown || !box) return undefined
  const sx = window.scrollX
  const sy = window.scrollY
  const nodes = textNodes(shown)
  const scrollers: Scrollers = new Map()
  const boxes: Box[] = []
  for (const p of painted.value) {
    if (!ids.includes(p.thread.id)) continue
    for (const b of lineBoxes(shown, p.range, new DOMRect(), nodes, scrollers).boxes) {
      boxes.push({ left: b.left + sx, top: b.top + sy, width: b.width, height: b.height })
    }
  }
  const first = ids[0]
  const row = boxes.length === 0 && first !== undefined ? document.getElementById(threadDomId(first)) : null
  return { boxes, column: new DOMRect(box.left + sx, box.top + sy, box.width, box.height), dockTo: row ?? undefined }
}

let restTimer: ReturnType<typeof setTimeout> | undefined
let graceTimer: ReturnType<typeof setTimeout> | undefined
/** Whether the pointer is on the hover card. */
let onCard = false

function clearRest(): void {
  if (restTimer !== undefined) clearTimeout(restTimer)
  restTimer = undefined
}

function clearGrace(): void {
  if (graceTimer !== undefined) clearTimeout(graceTimer)
  graceTimer = undefined
}

/** Shows the hover card for `ids`, unless it shows them already; never under 40 rem (D15). */
function showPreview(ids: readonly string[], via: 'pointer' | 'focus'): void {
  if (narrow.value) return
  const shown = ids.filter((id) => id !== pinned.value)
  const clients = shown.flatMap((id) => threads.value.find((t) => t.id === id)?.clientId ?? [])
  if (clients.length === 0) return
  clearGrace()
  const now = preview.value
  if (now && now.clients.length === clients.length && now.clients.every((c, i) => c === clients[i])) {
    if (now.via !== via) preview.value = { ...now, via }
    return
  }
  const place = placeOf(shown)
  if (!place) return
  onCard = false
  preview.value = { clients, via, place }
  for (const id of shown) noteSeen(id)
}

/** Threads whose card opened, waiting out `SEEN_AFTER_MS` before `seen`. */
const seeing = new Map<string, ReturnType<typeof setTimeout>>()

/**
 * A card for `id` opened. It counts as seen only if a card still shows the
 * thread a moment later, so a pin a double-click took back, or a hover card a
 * mouse press on a marker flashed up on its way to pinning, says nothing.
 */
function noteSeen(id: string): void {
  if (seeing.has(id)) return
  seeing.set(
    id,
    setTimeout(() => {
      seeing.delete(id)
      if (pinned.value === id || previewIds.value.includes(id)) emit('seen', id)
    }, SEEN_AFTER_MS),
  )
}

function closePreview(): void {
  clearRest()
  clearGrace()
  onCard = false
  preview.value = undefined
}

/** Closes the hover card that has focus, giving focus to its first thread's marker. */
function closePreviewToMarker(): void {
  const id = previewIds.value[0]
  closePreview()
  if (id !== undefined) focusMarkerOf(id)
}

/** The pointer rested on highlights: their card (D18, D24). */
function onRest(): void {
  restTimer = undefined
  if (hovered.value.length > 0) showPreview(hovered.value, 'pointer')
}

/** A card the pointer opened goes once the pointer has been off its highlights and the card for the grace. */
function followPointer(): void {
  const p = preview.value
  if (!p || p.via !== 'pointer') return
  if (onCard || hovered.value.some((id) => previewIds.value.includes(id))) clearGrace()
  else
    graceTimer ??= setTimeout(() => {
      graceTimer = undefined
      closePreview()
    }, HOVER_GRACE_MS)
}
watch(hovered, followPointer)

function onCardEnter(): void {
  onCard = true
  followPointer()
}

function onCardLeave(): void {
  onCard = false
  followPointer()
}

/** Set while the view itself puts focus on a marker (a card closing): that opens no hover card. */
let quietFocus = false

/** A marker took focus: its thread's card shows at once. */
function onMarkerFocus(id: string): void {
  if (!quietFocus) showPreview([id], 'focus')
}

/** A card focus opened goes when focus has left its markers and the card. */
function dropFocusPreview(): void {
  if (preview.value?.via !== 'focus' || previewCard.value?.hasFocus()) return
  const active = document.activeElement
  if (active instanceof HTMLElement && active.matches('.comment-marker') && previewIds.value.includes(active.dataset.thread ?? '')) return
  closePreview()
}

/** Focus has moved on; where to is known once the move is done. */
function onFocusLeaves(): void {
  setTimeout(dropFocusPreview)
}

/** Puts focus on a thread's marker, or its row when the marker is gone, quietly and without scrolling. */
function focusMarkerOf(id: string): void {
  const layerEl = layer.value?.$el as HTMLElement | undefined
  const marker = layerEl?.querySelector<HTMLElement>(`.comment-marker[data-thread="${CSS.escape(id)}"]:not([hidden])`)
  const target = marker ?? document.getElementById(threadDomId(id))
  if (!target) return
  quietFocus = true
  try {
    target.focus({ preventScroll: true })
  } finally {
    quietFocus = false
  }
}

/**
 * Pins a thread's card, closing any other (D5). From the keyboard (or from a
 * hover card that had focus) focus moves into it; `reply` opens its reply box.
 * Under 56 rem it opens in the bottom sheet, which focus always moves into.
 */
function pinThread(id: string, how: { focus: boolean; reply?: boolean }): void {
  // Under 40 rem the compose box holds the sheet: nothing is pinned behind it until it closes.
  if (narrow.value && draft.value) return
  const thread = threads.value.find((t) => t.id === id)
  const place = thread && placeOf([id])
  if (!thread || !place) return
  const fromPreview = previewCard.value?.hasFocus() ?? false
  if (pinnedClient.value !== thread.clientId) dropEmptyReply()
  pinnedClient.value = thread.clientId
  pinnedPlace.value = place
  noteSeen(id)
  if (previewIds.value.length === 0) closePreview()
  if (!how.focus && !how.reply && !fromPreview && !medium.value) return
  void nextTick(() => {
    pinnedCard.value?.focus()
    if (how.reply) pinnedCard.value?.openReply()
  })
}

/** The pinned card is closing or giving way to another: its reply box closes with it if empty. */
function dropEmptyReply(): void {
  const client = pinnedClient.value
  if (client !== undefined && replies.value.get(client)?.trim() === '') setReply(client, undefined)
}

/** Closes the pinned card, and its reply box if empty; focus that was in it, or in its sheet, goes back to its marker (D5). */
function unpin(): void {
  const thread = pinnedThread.value
  if (thread && (pinnedCard.value?.hasFocus() || sheetView.value?.hasFocus())) focusMarkerOf(thread.id)
  dropEmptyReply()
  pinnedClient.value = undefined
  pinnedPlace.value = undefined
}

/** A marker was pressed: pins its thread, or closes its card if it is pinned. */
function onMarkerPin(id: string, keyboard: boolean): void {
  if (pinned.value === id) unpin()
  else pinThread(id, { focus: keyboard })
}

/** Where the pointer last really moved over the report, waiting for the next frame's hover test. */
let pointer: { x: number; y: number } | undefined
let pointerFrame = 0

/**
 * Hovers every highlight under the pointer (D18): only on a real move with
 * no button down, once per frame. Each such move starts the hover card's
 * rest again.
 */
function onPointerMove(e: PointerEvent): void {
  if (e.pointerType === 'touch' || e.buttons !== 0 || !realMove(e)) return
  pointer = { x: e.clientX, y: e.clientY }
  clearRest()
  restTimer = setTimeout(onRest, HOVER_REST_MS)
  if (pointerFrame !== 0) return
  pointerFrame = requestAnimationFrame(() => {
    pointerFrame = 0
    if (!pointer) return
    const ids = layer.value?.hitAt(pointer.x, pointer.y) ?? []
    if (ids.length !== hovered.value.length || ids.some((id, i) => id !== hovered.value[i])) hovered.value = ids
  })
}

/** The pointer left the report; onto a hovered thread's marker it still hovers, so the marker stays lit and takes its click. */
function onPointerLeave(e: PointerEvent): void {
  const to = e.relatedTarget
  const marker = to instanceof Element ? to.closest<HTMLElement>('.comment-marker') : null
  if (marker && hovered.value.includes(marker.dataset.thread ?? '')) return
  pointer = undefined
  clearRest()
  if (hovered.value.length > 0) hovered.value = []
}

/** The pointer left a marker: back onto the report it goes on hovering there; anywhere else, nothing is hovered. */
function onMarkerLeave(e: PointerEvent): void {
  const to = e.relatedTarget
  if (to instanceof Node && host.value?.contains(to)) return
  onPointerLeave(e)
}

/** Where the last pointer went down on the report: a click pins only if it hardly moved. */
let downAt: { x: number; y: number } | undefined
/** What the last single click on a highlight changed, so a double-click it turns out to start can put it back. */
let undoClick: { client: string | undefined; place: CardPlace | undefined; reply: string | undefined } | undefined

function onPointerDown(e: PointerEvent): void {
  downAt = { x: e.clientX, y: e.clientY }
  // A press ends any rest: a browser that sends no move before it opens no card under a drag.
  clearRest()
  // The second press of a double-click: take back what its first click did, before the word's selection paints.
  if (e.detail >= 2) undoSingleClick()
}

/** Puts the pin back as it was before the last single click on a highlight. */
function undoSingleClick(): void {
  if (undoClick) {
    pinnedClient.value = undoClick.client
    pinnedPlace.value = undoClick.place
    if (undoClick.client !== undefined) setReply(undoClick.client, undoClick.reply)
  }
  undoClick = undefined
}

/**
 * A single click on a highlight pins its card, or closes it if pinned (D5):
 * where highlights overlap, the shortest quote's. Not a drag, not a click on
 * a link or button, not one that leaves a selection. The first click of a
 * double-click pinned before the second came, so the second press puts it
 * back (its click, where the press didn't count), and the double-click only
 * selects its word; the card shows for that moment.
 */
function onClick(e: MouseEvent): void {
  if (e.detail > 1) {
    // Where the second press didn't say it was one (its `detail`), its click does.
    undoSingleClick()
    return
  }
  undoClick = undefined
  const from = downAt
  if (e.detail !== 1 || !from || Math.hypot(e.clientX - from.x, e.clientY - from.y) > CLICK_SLOP) return
  if (e.composedPath().some((t) => t instanceof Element && (t.localName === 'a' || t.localName === 'button'))) return
  if (readSelection()) return
  const length = (id: string) => Array.from(threads.value.find((t) => t.id === id)?.anchor.quote ?? '').length
  const shortest = (layer.value?.hitAt(e.clientX, e.clientY) ?? []).reduce<string | undefined>(
    (best, id) => (best === undefined || length(id) < length(best) ? id : best),
    undefined,
  )
  if (shortest === undefined) return
  undoClick = { client: pinnedClient.value, place: pinnedPlace.value, reply: pinnedReplyText.value }
  if (pinned.value === shortest) unpin()
  else pinThread(shortest, { focus: false })
}

/**
 * Show for a thread (the index or the pill, D22): its highlight scrolled to
 * the middle of the window (above the sheet under 56 rem), and its card
 * pinned with focus inside. With no highlight (D25), the card opens beside
 * the thread's index row, which is brought into view first if it isn't.
 */
function showThread(id: string): void {
  const range = painted.value.find((p) => p.thread.id === id)?.range
  if (range) {
    // In the middle of the window, or, where the thread opens in the sheet, which may take the
    // bottom 70% of it, in the middle of the part above.
    const r = range.getBoundingClientRect()
    const middle = window.innerHeight * (medium.value ? 0.15 : 0.5)
    window.scrollTo({ top: window.scrollY + r.top + r.height / 2 - middle, behavior: 'instant' })
  } else {
    const row = document.getElementById(threadDomId(id))
    const r = row?.getBoundingClientRect()
    if (row && r && (r.top < 0 || r.bottom > window.innerHeight)) row.scrollIntoView({ block: 'center', behavior: 'instant' })
  }
  pinThread(id, { focus: true })
}

/** Paints, then opens the folded code the comments touch. Opening changes no text, so the ranges stay valid. */
function paintAndUnfold(body: ShadowRoot): void {
  unfoldTouched(body, paint())
}

/** `ReportBody` has written the report (again): the comments are drawn anew, and the selection read again. */
function filled(): void {
  const report = props.roots.find((r) => r.body)
  if (!(report?.node instanceof ShadowRoot)) return
  root.value = report.node
  host.value = report.host
  onSelection()
  paintAndUnfold(report.node)
}

/**
 * A code view coloured after `filled`, replacing text nodes the highlights
 * and the selection ran over: paint again, and put the selection back from
 * its offsets, which colouring doesn't move (add-code-blocks D14), so the
 * Comment control stays where it is, for the same quote.
 */
function recoloured(): void {
  const body = root.value
  if (!body) return
  const anchor = selected?.anchor
  const range = anchor ? rangeOf(body, anchor.start, anchor.end) : null
  if (range) {
    document.getSelection()?.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset)
  }
  paintAndUnfold(body)
}

/** Set once this view is gone: a drawing it was told of just before is left alone. */
let disposed = false

/**
 * The report was drawn, the first time or again. A new version is drawn in
 * the update that brings it, before this view has that version's `page` (the
 * report comes first on the page), so it waits for the update to finish.
 */
function drawn(how: Drawn): void {
  void nextTick(() => {
    if (disposed) return
    if (how === 'filled') filled()
    else if (how === 'recoloured') recoloured()
    else layer.value?.place()
  })
}

/** The report's pointer events are heard on its host, where they come out of the shadow root. */
watch(host, (el, _, onCleanup) => {
  if (!el) return
  el.addEventListener('pointermove', onPointerMove)
  el.addEventListener('pointerleave', onPointerLeave)
  el.addEventListener('pointerdown', onPointerDown)
  el.addEventListener('click', onClick)
  onCleanup(() => {
    el.removeEventListener('pointermove', onPointerMove)
    el.removeEventListener('pointerleave', onPointerLeave)
    el.removeEventListener('pointerdown', onPointerDown)
    el.removeEventListener('click', onClick)
  })
})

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
  // The cards follow their text, measured again; one whose text isn't shown keeps its place.
  const p = preview.value
  const previewAt = p && placeOf(previewIds.value)
  if (p && previewAt && previewAt.boxes.length > 0) preview.value = { ...p, place: previewAt }
  const t = pinnedThread.value
  const was = pinnedPlace.value
  const pinnedAt = t && was && placeOf([t.id])
  if (was && pinnedAt) pinnedPlace.value = pinnedAt.boxes.length > 0 || pinnedAt.dockTo ? pinnedAt : { ...was, column: pinnedAt.column }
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

/**
 * Opens the compose box for the control's selection. A box already open for
 * an older selection gives way to it, keeping its text when there is any, so
 * selecting again to widen or narrow the quote keeps what you typed (D3).
 */
function startComment(): void {
  const c = control.value
  if (!c || c.tooLong) return
  returnFocus = deepActive()
  fromControl = returnFocus?.closest('[data-comment-surface="control"]') != null
  const kept = draft.value?.text.trim() ? draft.value.text : ''
  const at = { x: c.at.x, y: c.at.y + c.at.height }
  draft.value = { anchor: c.anchor, version: c.version, at, text: kept, key: ++drafts, autofocus: true }
  closeControl()
  // Under 40 rem the box opens in the sheet, in place of a thread pinned there (whose reply, if
  // any, is kept for when it is pinned again).
  if (narrow.value && pinnedThread.value) unpin()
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

/** Hands a comment or a card's reply-back to the outbox, and keeps a copy here until the page lists it (D23). */
function queue(item: Omit<OutItem, 'state'>): void {
  sent.value = [...sent.value, { ...item, state: 'sending' }]
  // A refused one stays in the outbox, failed, until it is dismissed; its copy here goes now,
  // so whatever forgets it later can't bring it back as sending.
  void send(item).then((result) => {
    if (result instanceof ApiError) sent.value = sent.value.filter((s) => s.clientId !== item.clientId)
  })
}

function sendComment(text: string): void {
  const d = draft.value
  if (!d) return
  const clientId = ulid()
  queue({
    clientId,
    pageId: props.page.id,
    body: {
      kind: 'comment',
      version: d.version,
      client_id: clientId,
      data: { text },
      anchor: { start: d.anchor.start, end: d.anchor.end, quote: d.anchor.quote },
    },
  })
  closeDraft(true)
  status.value?.say('Comment sent')
}

/** Reply in the pinned card: a person-made message naming the comment's thread, for the version shown (D21). */
function sendReply(text: string): void {
  const thread = pinnedThread.value
  if (!thread?.hasReply) return
  const clientId = ulid()
  queue({
    clientId,
    pageId: props.page.id,
    body: { kind: 'message', version: props.page.version, client_id: clientId, data: { text, thread: thread.id } },
  })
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
 * Closes the first open of the hover card, the compose box, the pinned
 * card's reply box, the pinned card, then the Comment control (D28): a
 * passing preview first, then what you were writing, then reading. Says
 * whether one closed.
 */
function closeFirst(): boolean {
  if (previewThreads.value.length > 0) closePreview()
  else if (draft.value) closeDraft()
  else if (pinnedCard.value?.closeReply()) return true
  else if (pinnedThread.value) unpin()
  else if (control.value) closeControl()
  else return false
  return true
}

/**
 * Escape closes one comment surface per press (D28): the one focus is in
 * (the boxes close themselves); otherwise, unless focus is in another
 * dialog, popover or text box, the first open one (`closeFirst`). An Escape
 * something else has handled is left alone.
 */
function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.defaultPrevented || e.isComposing) return
  const focused = document.activeElement
  const surface = focused?.closest('[data-comment-surface]')?.getAttribute('data-comment-surface')
  if (surface === 'box' && draft.value) closeDraft()
  else if (surface === 'control' && control.value) closeControl()
  else if (surface === 'card' && previewCard.value?.hasFocus()) closePreviewToMarker()
  else if (surface === 'card' && pinnedCard.value?.hasFocus()) unpin()
  else if (surface) return
  else if (focused?.closest('dialog, [popover], [role="dialog"], [role="alertdialog"]') || isTextBox(focused)) return
  else if (!closeFirst()) return
  e.preventDefault()
}

let stopFinishing: (() => void) | undefined
let narrowQuery: MediaQueryList | undefined
let mediumQuery: MediaQueryList | undefined
/**
 * The window crossed 56 or 40 rem (a resize or a zoom): the compose box and
 * the pinned card move between their places and the sheet, keeping their
 * text (`draft`, `replies`), and whatever had focus in them has it again
 * in the new surface, caret and all.
 */
function onWidth(): void {
  const had = focusedControl()
  // A box moved to its new surface doesn't take focus as it mounts: `refocus` gives it back to
  // whatever had it.
  if (draft.value?.autofocus) draft.value = { ...draft.value, autofocus: false }
  narrow.value = narrowQuery?.matches ?? false
  medium.value = mediumQuery?.matches ?? false
  // A hover card the window has narrowed past goes.
  if (narrow.value && preview.value) closePreview()
  void refocus(had)
}

/** What had focus, as a control of the comment surfaces when it was one of theirs. */
type Focused =
  | { what: 'box' | 'reply'; start: number; end: number }
  | { what: 'card'; reply: boolean }
  | { what: 'other'; el: HTMLElement }

function focusedControl(): Focused | undefined {
  const active = deepActive()
  if (!(active instanceof HTMLElement) || active === document.body) return undefined
  const inPinned = !!pinnedCard.value?.hasFocus() || (sheetHolds.value === 'thread' && !!sheetView.value?.hasFocus())
  if (active instanceof HTMLTextAreaElement && (inPinned || active.closest('[data-comment-surface="box"]'))) {
    return { what: inPinned ? 'reply' : 'box', start: active.selectionStart, end: active.selectionEnd }
  }
  if (inPinned) return { what: 'card', reply: active.matches('.thread-card-reply') }
  return { what: 'other', el: active }
}

/**
 * Gives focus back after the surfaces have moved: past the new surfaces'
 * own first focus (a box focuses its text box once mounted), so a box that
 * moved doesn't keep focus that was elsewhere.
 */
async function refocus(had: Focused | undefined): Promise<void> {
  if (!had) return
  await nextTick()
  await nextTick()
  const card = pinnedCard.value?.$el as HTMLElement | undefined
  let target: HTMLElement | null | undefined
  let caret: { start: number; end: number } | undefined
  if (had.what === 'other') target = had.el.isConnected ? had.el : undefined
  else if (had.what === 'card') target = had.reply ? card?.querySelector<HTMLElement>('.thread-card-reply') : card
  else {
    target = had.what === 'box' ? composeView.value?.textarea() : card?.querySelector('textarea')
    caret = { start: had.start, end: had.end }
  }
  if (!target) return
  if (deepActive() !== target) {
    quietFocus = true
    try {
      target.focus({ preventScroll: true })
    } finally {
      quietFocus = false
    }
  }
  if (caret && target instanceof HTMLTextAreaElement) target.setSelectionRange(caret.start, caret.end)
}

onMounted(() => {
  trackPointer()
  document.addEventListener('selectionchange', onSelection)
  document.addEventListener('keydown', onKeydown)
  const coarse = window.matchMedia('(pointer: coarse)')
  stopFinishing = selectionFinisher(document, onFinish, { coarse: () => coarse.matches })
  narrowQuery = window.matchMedia('(width < 40rem)')
  mediumQuery = window.matchMedia('(width < 56rem)')
  onWidth()
  narrowQuery.addEventListener('change', onWidth)
  mediumQuery.addEventListener('change', onWidth)
  window.addEventListener('resize', onResize)
})

onBeforeUnmount(() => {
  disposed = true
  document.removeEventListener('selectionchange', onSelection)
  document.removeEventListener('keydown', onKeydown)
  stopFinishing?.()
  narrowQuery?.removeEventListener('change', onWidth)
  mediumQuery?.removeEventListener('change', onWidth)
  window.removeEventListener('resize', onResize)
  if (pointerFrame !== 0) cancelAnimationFrame(pointerFrame)
  clearRest()
  clearGrace()
  for (const timer of seeing.values()) clearTimeout(timer)
  if (typeof Highlight !== 'undefined') {
    CSS.highlights.delete(HIGHLIGHT)
    CSS.highlights.delete(PINNED)
  }
  root.value = undefined
})

watch([threads, () => props.page.version], () => paint())
watch(pinned, paintPinned)

/** The painted threads by their place in the report, for the index's order. */
const located = computed<ReadonlyMap<string, number>>(() => new Map(painted.value.map((p, i) => [p.thread.id, i])))
/** What the bottom sheet holds (D15): the compose box under 40 rem, else the pinned thread under 56 rem. */
const sheetHolds = computed<'box' | 'thread' | undefined>(() => {
  if (draft.value && narrow.value) return 'box'
  if (pinnedThread.value && pinnedPlace.value && medium.value) return 'thread'
  return undefined
})
/** Whether the pinned thread shows, docked or in the sheet: the compose box takes the sheet first. */
const pinnedShown = computed(() => !!pinnedThread.value && !!pinnedPlace.value && !(draft.value && narrow.value))

/** The sheet was closed (its button or Escape): what it holds closes, as Cancel or the card's close would. */
function closeSheet(): void {
  if (sheetHolds.value === 'box') closeDraft()
  else if (sheetHolds.value === 'thread') unpin()
}

/** The threads a card shows now: a reply there is in view (D22). */
const openThreads = computed<ReadonlySet<string>>(() => {
  const open = new Set(previewIds.value)
  if (pinned.value !== undefined && pinnedShown.value) open.add(pinned.value)
  return open
})
/** The report has been drawn, so `located` says what is found in it (D25). */
const ready = computed(() => root.value !== undefined)
watch(
  [threads, located, openThreads, ready],
  ([t, l, o, r]) => emit('comments', { threads: t, located: l, open: o, ready: r }),
  { immediate: true },
)

defineExpose({ showThread, drawn })
</script>

<template>
  <!--
    The Comment control and the compose box come right after the report in the tab order, so the
    first Tab from a selection reaches Comment ahead of the markers (WCAG 2.4.3). They are
    top-layer popovers placed in page coordinates, so this order changes nothing on screen.
  -->
  <CommentControl v-if="control" ref="controlView" :at="control.at" :too-long="control.tooLong" :narrow="narrow" @comment="startComment" />
  <CommentBox
    v-if="draft && !narrow"
    ref="composeView"
    :key="draft.key"
    v-model="draftText"
    role="form"
    aria-label="Comment on the Report"
    :quote="draft.anchor.quote"
    label="Comment"
    verb="Comment"
    :at="draft.at"
    :sheet="false"
    :autofocus="draft.autofocus"
    @send="sendComment"
    @cancel="closeDraft()"
  />
  <CommentLayer
    ref="layer"
    :root="root"
    :host="host"
    :painted="painted"
    :hovered="hovered"
    :pinned="pinned"
    :unseen="unseen ?? noneUnseen"
    :previewing="previewIds"
    :preview-card="previewThreads.length > 0 ? PREVIEW_ID : undefined"
    :pinned-card="pinnedShown ? PINNED_ID : undefined"
    @pin="onMarkerPin"
    @focus-marker="onMarkerFocus"
    @blur-marker="onFocusLeaves"
    @leave-marker="onMarkerLeave"
  />
  <ThreadCard
    v-if="preview && previewThreads.length > 0"
    :id="PREVIEW_ID"
    ref="previewCard"
    :key="preview.clients.join(' ')"
    :threads="previewThreads"
    :pinned="false"
    :anchor-boxes="preview.place.boxes"
    :column="preview.place.column"
    :sheet="false"
    @pin="(id: string, reply: boolean) => pinThread(id, { focus: false, reply })"
    @enter="onCardEnter"
    @leave="onCardLeave"
    @focusout="onFocusLeaves"
    @dismiss="dismiss"
  />
  <ThreadCard
    v-if="pinnedThread && pinnedPlace && !medium"
    :id="PINNED_ID"
    ref="pinnedCard"
    :key="pinnedThread.clientId"
    :threads="[pinnedThread]"
    :pinned="true"
    :anchor-boxes="pinnedPlace.boxes"
    :dock-to="pinnedPlace.dockTo"
    :column="pinnedPlace.column"
    :sheet="false"
    v-model:reply="pinnedReplyText"
    @close="unpin"
    @reply="sendReply"
    @dismiss="dismiss"
  />
  <!-- The bottom sheet: the compose box under 40 rem, or the pinned thread under 56 rem (D15). -->
  <CommentSheet
    v-if="sheetHolds"
    :id="sheetHolds === 'thread' ? PINNED_ID : undefined"
    ref="sheetView"
    :key="sheetHolds === 'thread' ? `thread:${pinnedThread?.clientId}` : 'box'"
    :label="sheetHolds === 'thread' && pinnedThread ? `Thread: ${chipQuote(pinnedThread.anchor.quote)}` : 'Comment on the Report'"
    :data-comment-surface="sheetHolds === 'thread' ? 'card' : 'box'"
    @close="closeSheet"
  >
    <CommentBox
      v-if="sheetHolds === 'box' && draft"
      ref="composeView"
      :key="draft.key"
      v-model="draftText"
      role="form"
      aria-label="Comment on the Report"
      :quote="draft.anchor.quote"
      label="Comment"
      verb="Comment"
      :sheet="true"
      :autofocus="draft.autofocus"
      @send="sendComment"
      @cancel="closeDraft()"
    />
    <ThreadCard
      v-else-if="sheetHolds === 'thread' && pinnedThread && pinnedPlace"
      ref="pinnedCard"
      :key="pinnedThread.clientId"
      :threads="[pinnedThread]"
      :pinned="true"
      :anchor-boxes="pinnedPlace.boxes"
      :column="pinnedPlace.column"
      :sheet="true"
      v-model:reply="pinnedReplyText"
      @close="unpin"
      @reply="sendReply"
      @dismiss="dismiss"
    />
  </CommentSheet>
  <CommentStatus ref="status" />
</template>
