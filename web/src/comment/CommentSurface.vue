<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { type OutItem, forget, send, useOutbox } from '../answer/outbox'
import { ApiError } from '../api'
import { UNFOLD_EVENT, unfoldTouched } from '../code/unfold'
import { chipQuote, threadDomId } from '../answer/threads'
import { onTopInset, topInset } from '../top/inset'
import type { PageWithAnswers } from '../types'
import { realMove, trackPointer } from '../ui/pointer'
import CommentBox from './CommentBox.vue'
import CommentControl from './CommentControl.vue'
import CommentLayer from './CommentLayer.vue'
import CommentSheet from './CommentSheet.vue'
import CommentStatus from './CommentStatus.vue'
import ThreadCard from './ThreadCard.vue'
import ToolsTip from './ToolsTip.vue'
import { type Anchor, type PartText, QUOTE_LIMIT, type WordsAnchor, itemNow, locate, placeOfThread, quoteFits, rangeOf, readTexts, selectionAnchor, textNodes } from './anchor'
import { selectionFinisher } from './finish'
import { type Item, itemKey, itemsOf } from './items'
import { type Box, type ItemMark, type Painted, type Placement, type Scrollers, boxesOf, lineBoxes, mergeLines } from './layer'
import { newRead, pickedIn, renderedOf, shownRanges } from './rendered'
import type { Drawn, Root } from './roots'
import { TOOLS, keepStop, makeStop, rove } from './roving'
import { type CommentThread, type CommentsShown, type Sits, commentThreads, indexOrder, takesReply } from './threads'

// Comments on what you select in a page's roots (add-comments-everywhere
// D15): the page's article, whose components mark the text that takes
// comments (`context.ts`), and a report's body, in the shadow root
// `ReportBody` draws it in. The page mounts this right after the form or the
// report, so its markers follow them in the tab order, and says each time the
// report is drawn (`drawn`).
//
// Comments that sit on the version shown, whichever version they were made
// on (D4), are highlighted with the CSS Custom Highlight API, which leaves
// the page's DOM alone. Any change to the page paints them again, once per
// frame (D20). A highlight inside folded code would never show, so a comment
// newly placed there opens the fold, as each fill or recolour of a report
// does (add-code-blocks D15); a later repaint leaves a fold the reader closed
// again alone.
//
// Comments still in the outbox are painted too, from when they are sent,
// except one the outbox has given up on (add-comment-popover D23). The
// comment layer over the article draws rings and markers; the pointer over
// the page hovers every highlight under it (D18), and a marker pins its
// comment, underlined through a second highlight (D7, D20). Comments with no
// words to highlight, on a whole item or Outdated on it, share one marker on
// that item, whose card steps through them (add-comments-everywhere D18).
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
// edge. Send pins the new comment's own card, which stays through all that
// follows until it is closed as any other (rewriting-state-and-sent-threads
// D1). Nothing the agent does opens or closes a card, and one moves only with
// what it is on, when the page changes under it (keep-threads-beside-their-words
// D1). A pinned card offers Reply once a comment of yours is stored
// (add-comments-everywhere D13).
//
// A comment also starts from an item's own icon, on the
// item as a whole (add-comments-everywhere D3). There can be hundreds, so
// this view hears them all on the article: their presses, their arrow keys
// (`roving.ts`), and their one tooltip. The box opens under the icon and gives
// focus back to it however it closes.
//
// A narrow window uses the bottom sheet (D15): under 56 rem a pinned thread
// opens there instead of docking beside the column; under 40 rem no hover
// card shows, a tap on a highlight pins it into the sheet, and Comment opens
// the compose box there too. Nothing here prevents `contextmenu` or
// `selectstart`, so the system's own selection menu works.
//
// The page lists every comment in the Comments index under the page (D8):
// this view hands it the threads, their order on the page and the threads
// a card shows now (`comments`), says when you reply to an Ask (`asked`),
// and opens a thread for the index's or the pill's Show (`showThread`).
const props = defineProps<{
  page: PageWithAnswers
  /** Reads what comments can be made in: the article, and a report's body once it has been drawn. */
  roots: () => readonly Root[]
  /** Threads with a reply you haven't seen (the reply pill's notes). */
  unseen?: ReadonlySet<string>
}>()

/**
 * `comments` hands the page what the Comments index lists and the pill counts as open,
 * whenever that changes; `asked`: you sent a reply in an Ask's
 * thread; `box`: whether a compose box holds the bottom sheet, so that no
 * thread can open (add-comments-everywhere D22); `dismissed`: a refused
 * comment was let go in its own card, which went with it, and focus too.
 */
const emit = defineEmits<{ comments: [shown: CommentsShown]; asked: []; box: [inSheet: boolean]; dismissed: [] }>()

/** The registered highlight for comments. highlight.css styles `::highlight(ao-comment)`. */
const HIGHLIGHT = 'ao-comment'
/** The pinned comment, painted over the others: highlight.css underlines `::highlight(ao-comment-pinned)`. */
const PINNED = 'ao-comment-pinned'
const roots = computed(() => props.roots())
/** The page's article, and a report's body once it has been drawn. */
const articleRoot = computed(() => roots.value.find((r) => !r.body))
const reportRoot = computed(() => roots.value.find((r) => r.body))
/** The page's items: what a comment can be on. */
const items = computed(() => itemsOf(props.page))
/** This surface's own elements: what changes in them changes no text. */
const own = ref<HTMLElement>()
const inSurface = (node: EventTarget | null) => node instanceof Node && !!own.value?.contains(node)
const layer = ref<InstanceType<typeof CommentLayer>>()
const status = ref<InstanceType<typeof CommentStatus>>()
const noneUnseen: ReadonlySet<string> = new Set()

/** What a selection quotes, on the version it was made on, and whether that is over the limit. */
interface Picked {
  anchor: WordsAnchor
  version: number
  tooLong: boolean
}

/** The current selection, recorded on `selectionchange` and with the control offered for it; undefined when there is none to comment on. */
let selected: Picked | undefined
/** The Comment control: what it offers to quote, and the end of the selection's last line box in page coordinates. */
const control = shallowRef<Picked & { at: { x: number; y: number; height: number } }>()
/** The selection the control was offered for, as the browser gave it. */
let offeredFor: AbstractRange | undefined
/**
 * A selection whose control was closed (Escape) or used (Comment): finishing
 * it again, as releasing that very key does, offers nothing until the
 * selection changes.
 */
let spent: Anchor | undefined
/** What a comment is started on: words, or a whole item, on a version. */
interface Target {
  anchor: Anchor
  version: number
  /** Where the box hangs from, in page coordinates. */
  at: { x: number; y: number }
  /** What was selected, which in a file shown Rendered isn't always all that the quote covers. */
  picked?: AbstractRange
}
/**
 * The comment being written: what it quotes, on the version it was started
 * on, where its box hangs, and its text so far, kept here so a new window
 * width can move the box into the sheet or out of it without losing a word.
 * Comment pressed again on a newer selection starts a new draft that keeps
 * the text (D3). `key` is new for each press of Comment, and `autofocus`
 * says the box takes focus as it opens: true when Comment opened it, false
 * once a new window width moves it (focus then goes back to whatever had it).
 */
interface Draft extends Target {
  /** What the box is named: "Comment on" and what the words are in. */
  name: string
  /** The item's icon that opened it, and gets focus back. */
  opener?: HTMLElement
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

/** Dismiss in a card. For a refused comment itself the whole thread goes, and its card (rewriting-state-and-sent-threads D7). */
function dismiss(clientId: string): void {
  forget(clientId)
  sent.value = sent.value.filter((s) => s.clientId !== clientId)
  if (pinnedClient.value !== clientId) return
  unpin(false)
  // Once the card has gone, and the focus in it.
  void nextTick(() => emit('dismissed'))
}

/** Every comment thread on the page, stored or on its way. */
const threads = computed(() => commentThreads(props.page.answers, props.page.replies, inFlight.value))
/**
 * Whether there is a comment to place. Most pages have none, and then their
 * items aren't listed, their texts aren't read, their changes aren't watched
 * and no layer is drawn; a selection reads what it needs when it is made.
 */
const any = computed(() => threads.value.length > 0)
/** The comments painted on the version shown, in page order. */
const painted = shallowRef<Painted[]>([])
/** The threads as last painted, so the index never lists one before its place is known. */
const listed = shallowRef<CommentThread[]>(threads.value)
/** The items whose comments have no highlight, in page order, each with one marker for them. */
const marks = shallowRef<ItemMark[]>([])
/** Where every comment sits on the version shown, those with a place first, in page order, for the index. */
const places = shallowRef<ReadonlyMap<string, Sits>>(new Map())
/** The page has been painted once, its report's body too, so `places` says what is found on it (D25). */
const ready = ref(false)
/** The pinned comment, by client id: it keeps its pin when the stored comment replaces the sent one. */
const pinnedClient = ref<string>()
const byClient = (clientId: string) => threads.value.find((t) => t.clientId === clientId)
const pinnedThread = computed(() => (pinnedClient.value === undefined ? undefined : byClient(pinnedClient.value)))
const pinned = computed(() => pinnedThread.value?.id)
/** The comments under the pointer, in page order. */
const hovered = shallowRef<string[]>([])

/** Page order: a report's body where its host stands in the article, then by range within a root (D20). */
function inPageOrder(a: Range, b: Range): number {
  const report = reportRoot.value
  const inReport = (r: Range) => !!report?.node.contains(r.startContainer)
  if (!report || inReport(a) === inReport(b)) {
    return a.compareBoundaryPoints(Range.START_TO_START, b) || a.compareBoundaryPoints(Range.END_TO_END, b)
  }
  // Ranges in different roots can't be compared: the one in the article is, with the report's host.
  const before = (r: Range) => (r.startContainer.compareDocumentPosition(report.host) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0
  return inReport(a) ? (before(b) ? 1 : -1) : before(a) ? -1 : 1
}

/** Just before an element, to compare with a range in it. */
function startOf(element: Element): Range {
  const at = document.createRange()
  at.setStartBefore(element)
  return at
}

/** The items of `on`, each element with its threads, as the layer marks them. */
function marksOf(on: ReadonlyMap<Element, CommentThread[]>, sits: ReadonlyMap<string, Sits>, words: readonly Painted[]): ItemMark[] {
  const order = new Map([...sits.keys()].map((id, i) => [id, i]))
  return [...on]
    .map(([element, on]) => ({ element, on, at: startOf(element) }))
    .sort((a, b) => inPageOrder(a.at, b.at))
    .map(({ element, on, at }) => {
      const key = element.getAttribute('data-ao-item') ?? ''
      const lost = (t: CommentThread) => sits.get(t.id) === 'outdated'
      const whole = new Map(on.filter((t) => !lost(t)).map((t) => [t.id, order.get(t.id) ?? 0]))
      return {
        key,
        name: items.value.find((i) => i.key === key)?.name ?? '',
        element,
        threads: indexOrder(on, props.page.version, whole),
        outdated: on.every(lost),
        after: words.filter((p) => inPageOrder(p.range, at) < 0).length,
      }
    })
}

const sameEntries = (a: Iterable<unknown>, b: Iterable<unknown>) => JSON.stringify([...a]) === JSON.stringify([...b])

/**
 * Finds every comment's place on the version shown and draws those on words,
 * and marks the items of those on a whole item or Outdated on it, stored or
 * on their way (one the outbox gave up on isn't drawn). Returns those on
 * words in page order.
 */
function paint(): Painted[] {
  listed.value = threads.value
  if (!articleRoot.value || typeof Highlight === 'undefined') return []
  // What is painted now is the page as it stands: changes to it until now need no repaint.
  changes?.takeRecords()
  cancelRepaint()
  const texts = readTexts(roots.value)
  const placed: { thread: CommentThread; at: Range; text?: PartText; sits: Sits }[] = []
  const nowhere: [string, Sits][] = []
  const onItems = new Map<Element, CommentThread[]>()
  for (const thread of threads.value) {
    // Only the comment itself counts: a refused reply-back leaves its stored comment painted.
    if (thread.entries[0]?.state?.kind === 'not_sent') continue
    const place = placeOfThread(thread, items.value, texts, props.page.version)
    const item = place.kind === 'outdated' || (place.kind === 'placed' && !place.range) ? place.element : undefined
    if (item) onItems.set(item, [...(onItems.get(item) ?? []), thread])
    if (place.kind !== 'placed') {
      nowhere.push([thread.id, place.kind])
      continue
    }
    const within = place.range ? place.text.nodes[0]?.parentElement : place.element
    const sits = within?.closest('.block-group-body[hidden]') ? 'folded' : 'placed'
    placed.push(place.range ? { thread, at: place.range, text: place.text, sits } : { thread, at: startOf(place.element), sits })
  }
  placed.sort((a, b) => inPageOrder(a.at, b.at))
  const now = new Map([...placed.map((p): [string, Sits] => [p.thread.id, p.sits]), ...nowhere])
  if (!sameEntries(now, places.value)) places.value = now
  ready.value = props.page.page_type !== 'report' || reportRoot.value !== undefined
  const read = newRead()
  const found = placed.flatMap(({ thread, at, text }) => (text ? [{ thread, range: at, text, ...shownRanges(at, text.nodes, read) }] : []))
  keepMarkerFocus()
  marks.value = marksOf(onItems, now, found)
  const old = painted.value
  // The same text as painted (a state changed, or the stored comment replaced the sent one): the
  // highlight is left as it is, so nothing is drawn again.
  const same = found.length === old.length && found.every((p, i) => sameRange(p.range, old[i]?.range) && sameRanges(p.ranges, old[i]?.ranges))
  painted.value = same ? found.map((p, i) => ({ ...p, range: old[i]?.range ?? p.range, ranges: old[i]?.ranges ?? p.ranges })) : found
  if (!same) {
    const ranges = painted.value.flatMap((p) => p.ranges)
    if (ranges.length > 0) CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges))
    else CSS.highlights.delete(HIGHLIGHT)
  }
  paintPinned()
  return painted.value
}

function sameRange(a: AbstractRange | undefined, b: AbstractRange | undefined): boolean {
  return (
    a !== undefined &&
    b !== undefined &&
    a.startContainer === b.startContainer &&
    a.startOffset === b.startOffset &&
    a.endContainer === b.endContainer &&
    a.endOffset === b.endOffset
  )
}

const sameRanges = (a: readonly Range[], b: readonly Range[] | undefined) =>
  a.length === b?.length && a.every((range, i) => sameRange(range, b[i]))

/** The threads an element stands for, if it is a marker. */
const markerThreads = (el: Element | null): string[] =>
  el instanceof HTMLElement && el.matches('.comment-marker, .item-marker') ? (el.dataset.threads ?? el.dataset.thread ?? '').split(' ') : []

/**
 * Called before the markers change. If one with focus goes, as when its words
 * do, its thread's new marker or its row takes focus, which would otherwise
 * fall to the page.
 */
function keepMarkerFocus(): void {
  const [id] = markerThreads(document.activeElement)
  if (id === undefined) return
  void nextTick(() => {
    if (document.activeElement === document.body) focusMarkerOf(id)
  })
}

/** The ranges `ao-comment-pinned` holds now. */
let pinnedRanges: readonly Range[] = []

/** Underlines the pinned comment's words, over the others. */
function paintPinned(): void {
  if (typeof Highlight === 'undefined') return
  const ranges = painted.value.find((p) => p.thread.id === pinned.value)?.ranges ?? []
  if (ranges.length === pinnedRanges.length && ranges.every((r, i) => r === pinnedRanges[i])) return
  pinnedRanges = ranges
  if (ranges.length === 0) {
    CSS.highlights.delete(PINNED)
    return
  }
  const highlight = new Highlight(...ranges)
  highlight.priority = 1
  CSS.highlights.set(PINNED, highlight)
}

/** Hover card timings (D24): rest before it opens, and grace after the pointer has left highlight and card. */
const HOVER_REST_MS = 300
const HOVER_GRACE_MS = 250
/** How far a click's pointer may move between down and up and still pin (D5). */
const CLICK_SLOP = 4
/** The cards' element ids, which the markers name (D29). */
const PREVIEW_ID = 'comment-card-preview'
const PINNED_ID = 'comment-card-pinned'

/** Where a card hangs: its highlights' line boxes and its column (the article, or the report), in page coordinates (D19). */
interface CardPlace {
  boxes: Box[]
  column: DOMRect
  /** For a thread with no highlight: the element it docks level with. */
  dockTo?: HTMLElement
  /** For the thread Send opened (rewriting-state-and-sent-threads D6). */
  sent?: SentFrom
  /** The box of `sent`'s icon. */
  icon?: Box
  /** Where its card was, for a double-click that brings it back (rewriting-state-and-sent-threads D6). */
  placed?: Placement
}

/** Where a comment was sent from: where its compose box hung, and so its thread with no highlight, and the item's icon that opened the box and has focus again. */
interface SentFrom {
  at: { x: number; y: number }
  icon?: OnIcon
}

/** The hover card: its threads by client id, what opened it, and where it hangs. */
const preview = shallowRef<{ clients: string[]; via: 'pointer' | 'focus'; place: CardPlace }>()
/** Where the pinned card hangs. */
const pinnedPlace = shallowRef<CardPlace>()
/** The thread the pinned card was opened for, by client id. Stepping to another keeps the card, and focus in it. */
const cardFor = ref<string>()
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

/** Measures where a card for `ids` hangs now: their highlights' line boxes, or, with none, their item's marker, or the thread's row. */
function placeOf(ids: readonly string[]): CardPlace | undefined {
  const first = ids[0]
  // A comment on a report's body keeps to the report's own column.
  const onItem = threads.value.find((t) => t.id === first)?.anchor.item !== undefined
  const box = ((onItem ? undefined : reportRoot.value) ?? articleRoot.value)?.host.getBoundingClientRect()
  if (!box) return undefined
  const sx = window.scrollX
  const sy = window.scrollY
  const scrollers: Scrollers = new Map()
  const boxes: Box[] = []
  for (const p of painted.value) {
    if (!ids.includes(p.thread.id)) continue
    for (const b of boxesOf(p, new DOMRect(), scrollers).boxes) {
      boxes.push({ left: b.left + sx, top: b.top + sy, width: b.width, height: b.height })
    }
  }
  const marker = boxes.length === 0 && first !== undefined ? layer.value?.itemMarkerBox(first) : undefined
  if (marker) boxes.push({ left: marker.left + sx, top: marker.top + sy, width: marker.width, height: marker.height })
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

/** A marker took focus: its threads' card shows at once. */
function onMarkerFocus(ids: readonly string[]): void {
  if (!quietFocus) showPreview(ids, 'focus')
}

/** A card focus opened goes when focus has left its markers and the card. */
function dropFocusPreview(): void {
  if (preview.value?.via !== 'focus' || previewCard.value?.hasFocus()) return
  if (markerThreads(document.activeElement).some((id) => previewIds.value.includes(id))) return
  closePreview()
}

/** Focus has moved on; where to is known once the move is done. */
function onFocusLeaves(): void {
  setTimeout(dropFocusPreview)
}

/** Puts focus on a thread's marker, or its row when the marker is gone, quietly and without scrolling. */
function focusMarkerOf(id: string): void {
  const layerEl = layer.value?.$el as HTMLElement | undefined
  const marker = layerEl?.querySelector<HTMLElement>(
    `.comment-marker[data-thread="${CSS.escape(id)}"]:not([hidden]), .item-marker[data-threads~="${CSS.escape(id)}"]:not([hidden])`,
  )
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
 * `step` shows it in the card that is open, leaving focus on its Previous or Next.
 * `sent` says it is the comment just sent: docked, its card takes no focus.
 */
function pinThread(id: string, how: { focus: boolean; reply?: boolean; step?: boolean; sent?: SentFrom }): void {
  // Under 40 rem the compose box holds the sheet: nothing is pinned behind it until it closes.
  if (narrow.value && draft.value) return
  const thread = threads.value.find((t) => t.id === id)
  const place = thread && placeOf([id])
  if (!thread || !place) return
  const fromPreview = previewCard.value?.hasFocus() ?? false
  if (pinnedClient.value !== thread.clientId) dropEmptyReply()
  pinnedClient.value = thread.clientId
  // Stepping leaves a card that Send placed where it is: the threads it steps through share a marker.
  if (!how.step || !pinnedPlace.value?.sent) pinnedPlace.value = { ...place, sent: how.sent, icon: iconBox(how.sent) }
  // Nothing left in the hover card, or only what the pinned one steps to.
  if (previewIds.value.every((p) => siblings.value.includes(p))) closePreview()
  if (how.step) return
  cardFor.value = thread.clientId
  if (!medium.value && (how.sent || !(how.focus || how.reply || fromPreview))) return
  void nextTick(() => {
    pinnedCard.value?.focus()
    if (how.reply) pinnedCard.value?.openReply()
  })
}

/** The comment just sent, by client id, until its thread opens. */
let opening: { client: string; from: SentFrom } | undefined

/** Opens the thread of the comment just sent (rewriting-state-and-sent-threads D6). */
function openSent(): void {
  const thread = opening && byClient(opening.client)
  if (opening && thread) pinThread(thread.id, { focus: false, sent: opening.from })
  opening = undefined
}

/** The threads of the item marker the pinned one is on, itself among them; itself alone when it is on none. */
const siblings = computed(() => {
  const id = pinned.value
  const on = marks.value.find((m) => m.threads.some((t) => t.id === id))
  return on ? on.threads.map((t) => t.id) : id === undefined ? [] : [id]
})
const step = computed(() => ({ at: siblings.value.indexOf(pinned.value ?? '') + 1, of: siblings.value.length }))

/** Previous or Next in the pinned card. */
function stepThread(by: -1 | 1): void {
  const id = siblings.value[step.value.at - 1 + by]
  if (id !== undefined) pinThread(id, { focus: false, step: true })
}

/** The pinned card is closing or giving way to another: its reply box closes with it if empty. */
function dropEmptyReply(): void {
  const client = pinnedClient.value
  if (client !== undefined && replies.value.get(client)?.trim() === '') setReply(client, undefined)
}

/** Closes the pinned card, and its reply box if empty; focus that was in it, or in its sheet, goes back to its marker (D5) unless `focusBack` is false. */
function unpin(focusBack = true): void {
  const thread = pinnedThread.value
  if (focusBack && thread && (pinnedCard.value?.hasFocus() || sheetView.value?.hasFocus())) focusMarkerOf(thread.id)
  dropEmptyReply()
  pinnedClient.value = undefined
  pinnedPlace.value = undefined
}

/** A marker was pressed: pins its thread, or closes its card if it is pinned. */
function onMarkerPin(id: string, keyboard: boolean): void {
  if (pinned.value === id) unpin()
  else pinThread(id, { focus: keyboard })
}

/** Where the pointer last really moved over the page, waiting for the next frame's hover test. */
let pointer: { x: number; y: number } | undefined
let pointerFrame = 0

/**
 * Hovers every highlight under the pointer (D18): only on a real move with
 * no button down, once per frame. Each such move starts the hover card's
 * rest again.
 */
function onPointerMove(e: PointerEvent): void {
  // A release the page never heard of (it went to a menu or another window).
  if (pressed && e.buttons === 0) onRelease()
  if (inSurface(e.target)) return
  // The icons lie over the text: with the pointer on them, nothing under them is hovered.
  if (toolsOf(e.target)) return leaveText(e.target)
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

/** The pointer left the page's text for `to`; onto a hovered thread's marker it still hovers, so the marker stays lit and takes its click. */
function leaveText(to: EventTarget | null): void {
  const marker = to instanceof Element ? to.closest<HTMLElement>('.comment-marker') : null
  if (marker && hovered.value.includes(marker.dataset.thread ?? '')) return
  pointer = undefined
  clearRest()
  if (hovered.value.length > 0) hovered.value = []
}

/** The pointer came onto a card or a marker, which lie over the text. */
function onPointerOver(e: PointerEvent): void {
  if (inSurface(e.target)) leaveText(e.target)
}

function onPointerLeave(e: PointerEvent): void {
  leaveText(e.relatedTarget)
}

/** The pointer left a marker: back onto the page's text it goes on hovering there; anywhere else, nothing is hovered. */
function onMarkerLeave(e: PointerEvent): void {
  const to = e.relatedTarget
  if (to instanceof Node && articleRoot.value?.host.contains(to) && !inSurface(to)) return
  leaveText(to)
}

/** Where the last pointer went down on the page's text: a click pins only if it hardly moved. */
let downAt: { x: number; y: number } | undefined
/** What the last single click on a highlight changed, so a double-click it turns out to start can put it back. */
let undoClick: { client: string | undefined; place: CardPlace | undefined; reply: string | undefined } | undefined

function onPointerDown(e: PointerEvent): void {
  if (inSurface(e.target)) return
  pressed = e.button === 0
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
    cardFor.value = undoClick.client
    pinnedPlace.value = undoClick.place
    if (undoClick.client !== undefined) setReply(undoClick.client, undoClick.reply)
  }
  undoClick = undefined
}

/** The item icons (their margin too) `target` is in, if any. */
const toolsOf = (target: EventTarget | null) => (target instanceof Element ? target.closest(TOOLS) : null)
/** The item icon `target` is, or is in. */
const iconOf = (target: EventTarget | null) =>
  target instanceof Element ? target.closest<HTMLButtonElement>(`${TOOLS} button`) : null

/** What a click does something else on: a highlight under it leaves it alone. */
const CONTROLS = 'a, button, input, textarea, select'
/** What each click was on when it was first asked about: closing a surface can move the page before its next listener. */
const clickHits = new WeakMap<MouseEvent, string[]>()
/** The highlights a click in the page's text is on: none where a link or a control lies over them. */
function highlightsUnder(e: MouseEvent): string[] {
  const known = clickHits.get(e)
  if (known) return known
  const onControl = e.composedPath().some((t) => t instanceof Element && t.matches(CONTROLS))
  const ids = onControl ? [] : (layer.value?.hitAt(e.clientX, e.clientY) ?? [])
  clickHits.set(e, ids)
  return ids
}
const moved = (e: MouseEvent, from: { x: number; y: number }) => Math.hypot(e.clientX - from.x, e.clientY - from.y) > CLICK_SLOP

/**
 * A single click on a highlight pins its card, or closes it if pinned (D5):
 * where highlights overlap, the shortest quote's. Not a drag, not a click on
 * a link or a control, not one that leaves a selection. The first click of a
 * double-click pinned before the second came, so the second press puts it
 * back (its click, where the press didn't count), and the double-click only
 * selects its word; the card shows for that moment.
 *
 * Heard before anything on the page hears it: a click on a highlight in the
 * article, each one of a double-click, goes no further, so the option or the
 * label it is in never picks (add-comments-everywhere D19).
 */
function onClick(e: MouseEvent): void {
  if (inSurface(e.target)) return
  if (toolsOf(e.target)) {
    const icon = iconOf(e.target)
    if (icon) startOnItem(icon)
    return
  }
  const under = highlightsUnder(e)
  if (under.length > 0 && !(e.target instanceof Node && reportRoot.value?.host.contains(e.target))) {
    e.preventDefault()
    e.stopPropagation()
  }
  if (e.detail > 1) {
    // Where the second press didn't say it was one (its `detail`), its click does.
    undoSingleClick()
    return
  }
  undoClick = undefined
  const from = downAt
  if (e.detail !== 1 || !from || moved(e, from)) return
  if (under.length === 0 || readSelection()) return
  const length = (id: string) => Array.from(threads.value.find((t) => t.id === id)?.anchor.quote ?? '').length
  const shortest = under.reduce<string | undefined>(
    (best, id) => (best === undefined || length(id) < length(best) ? id : best),
    undefined,
  )
  if (shortest === undefined) return
  const place = pinnedPlace.value && { ...pinnedPlace.value, placed: pinnedCard.value?.placement() }
  undoClick = { client: pinnedClient.value, place, reply: pinnedReplyText.value }
  if (pinned.value === shortest) unpin()
  else pinThread(shortest, { focus: false })
}

/** What lies over the page and isn't part of it. The pinned top bar is a popover only to be drawn over the others: it counts as the page (reload-after-update D2). */
const OVERLAYS = 'dialog, [popover]:not(.pinned-top), [role="dialog"], [role="alertdialog"]'
/** Where a click leaves what is open. */
const OVER_PAGE = `${OVERLAYS}, .reply-pill`
const isOutside = (target: EventTarget | null) => target instanceof Element && !inSurface(target) && !target.closest(OVER_PAGE)
/** Where the last press began, anywhere in the window, if that was outside. */
let pressedOutside: { x: number; y: number } | undefined

function onPress(e: PointerEvent): void {
  pressedOutside = isOutside(e.target) ? { x: e.clientX, y: e.clientY } : undefined
}

/**
 * Whether a click is `onClick`'s, on a highlight, whatever it does there: pins
 * the thread, closes it, or, over a selection or late in a double- or
 * triple-click, leaves things as they are.
 */
const onHighlight = (e: MouseEvent) =>
  e.target instanceof Node &&
  !!articleRoot.value?.host.contains(e.target) &&
  !toolsOf(e.target) &&
  highlightsUnder(e).length > 0

/**
 * A click outside closes the pinned card, and a compose box that is still
 * blank (simplify-comment-threads D6, D7). Not a drag, so words can be
 * selected beside an open thread, nor a click with Shift, which selects too,
 * nor one the keyboard makes (its `detail` is 0), nor the second of a
 * double-click, whose first may have pressed Send. Heard before anything else
 * hears the click, so it closes what was open before and never what the click
 * itself opens. The click goes on to do what it does on the page, and focus
 * stays where it put it.
 */
function onClickOutside(e: MouseEvent): void {
  const from = pressedOutside
  pressedOutside = undefined
  if (!from || e.detail !== 1 || e.shiftKey || moved(e, from) || !isOutside(e.target)) return
  // Asked before anything closes: without the sheet the page can be shorter, and scroll.
  const highlight = onHighlight(e)
  if (draft.value?.text.trim() === '') dropDraft()
  if (pinnedThread.value && !highlight) unpin(false)
}

/**
 * Show for a thread (the index or the pill, D22): its highlight scrolled to
 * the middle of the window (above the sheet under 56 rem), and into sight in a
 * table or code that scrolls sideways, or its item's
 * marker, and its card pinned with focus inside. With neither (D25), the card
 * opens beside the thread's index row, which is brought into view first if it
 * isn't. The page has opened the folded groups around its item; code closed
 * over its words, by hand or as a collapsed file, opens here first, and a file
 * shown Rendered that has none of them goes back to the diff (add-rendered-diff
 * D7). Says whether its card is open now: none is pinned behind a compose box in
 * the sheet.
 */
async function showThread(id: string): Promise<boolean> {
  const drawnNow = () => painted.value.filter((p) => p.thread.id === id)
  if (leaveRendered(drawnNow())) {
    await nextTick()
    if (disposed) return false
    repaint()
  }
  if (unfoldFor(drawnNow())) {
    await nextTick()
    if (disposed) return false
  }
  const range = drawnNow()[0]?.ranges[0]
  if (range) scrollAcross(range)
  const r = range ? range.getBoundingClientRect() : layer.value?.itemMarkerBox(id)
  if (r) {
    // In the middle of the window below the top bar, or, where the thread opens in the sheet, which
    // may take the bottom 70% of it, in the part above.
    const middle = topInset() + (window.innerHeight - topInset()) * (medium.value ? 0.15 : 0.5)
    window.scrollTo({ top: window.scrollY + r.top + r.height / 2 - middle, behavior: 'instant' })
  } else {
    const row = document.getElementById(threadDomId(id))
    const r = row?.getBoundingClientRect()
    if (row && r && (r.top < topInset() || r.bottom > window.innerHeight)) row.scrollIntoView({ block: 'center', behavior: 'instant' })
  }
  pinThread(id, { focus: true })
  return pinned.value === id && pinnedShown.value
}

/**
 * Scrolls the boxes a range is in, such as a wide table or a long line of
 * code, sideways until it shows: to the middle, or from its start when it is
 * wider than the box. One that shows already is left alone.
 */
function scrollAcross(range: Range): void {
  for (let el = range.startContainer.parentElement; el; el = el.parentElement) {
    if (el.scrollWidth <= el.clientWidth || !/auto|scroll/.test(getComputedStyle(el).overflowX)) continue
    // The words' first line whole: each coloured piece of code has a box of its own.
    const boxes = [...range.getClientRects()].filter((box) => box.width > 0)
    const words = mergeLines(boxes.map(({ left, top, width, height }) => ({ left, top, width, height })))[0]
    if (!words) return
    const left = el.getBoundingClientRect().left + el.clientLeft
    if (words.left >= left && words.left + words.width <= left + el.clientWidth) continue
    el.scrollLeft += words.left - left - Math.max(0, (el.clientWidth - words.width) / 2)
  }
}

/** Shows the diff again for comments whose words Rendered doesn't show. Says whether there were any. */
function leaveRendered(shown: readonly Painted[]): boolean {
  const files = new Set(
    shown.filter((p) => p.rendered && p.ranges.length === 0).map((p) => p.range.startContainer.parentElement?.closest('.diff-raw')),
  )
  for (const rows of files) rows?.dispatchEvent(new Event(UNFOLD_EVENT))
  return files.size > 0
}

/**
 * Opens the folded code that comments are in, each root's with its own
 * comments: ranges in different roots can't be compared. Opening changes no
 * text, so the ranges stay valid. Says whether any of it was closed.
 */
function unfoldFor(shown: readonly Painted[]): boolean {
  const closed = roots.value.map((root) =>
    unfoldTouched(
      root.node,
      shown.filter((p) => p.text.root === root).flatMap((p) => (p.rendered ? [p.range, ...p.ranges] : p.ranges)),
    ),
  )
  return closed.includes(true)
}

/** The comments painted on the version in `placedOn` so far, by client id: a repaint opens no fold for them (D20). */
let placedBefore = new Set<string>()
let placedOn: number | undefined
/** How the words of each were last drawn, by client id: a file shown another way draws its code anew, so their folds open (add-rendered-diff D7). */
let drawnAs = new Map<string, DrawnAs>()
type DrawnAs = 'rows' | 'unified' | 'split'

/** How a comment's words are drawn; undefined when its file is shown Rendered without them. */
function drawnAsOf(p: Painted): DrawnAs | undefined {
  if (!p.rendered) return 'rows'
  const at = p.ranges[0]?.startContainer.parentElement
  if (!at) return undefined
  return at.closest('.rendered-split') ? 'split' : 'unified'
}

/** The changes to the page's roots that ask for a repaint. */
let changes: MutationObserver | undefined
/** The repaint asked for, waiting for the next frame. */
let repaintFrame = 0
/** A pointer is down on the page's text, maybe selecting: nothing is painted until it is up (D20). */
let pressed = false
/** Something asked for a repaint while a pointer was down. */
let waiting = false
/** The report was filled or recoloured since the last paint, which opens every fold its comments touch (add-code-blocks D15). */
let refilled = false

function cancelRepaint(): void {
  if (repaintFrame !== 0) cancelAnimationFrame(repaintFrame)
  repaintFrame = 0
}

/** Paints now, and opens the folds that comments newly placed are in. */
function repaint(): void {
  // Nothing to place, and nothing placed before that has to go.
  if (!any.value && listed.value.length === 0) return
  if (pressed) {
    waiting = true
    return
  }
  if (placedOn !== props.page.version) placedBefore = new Set()
  placedOn = props.page.version
  const shown = paint()
  const drawn = new Map(shown.flatMap((p): [string, DrawnAs][] => {
    const as = drawnAsOf(p)
    return as ? [[p.thread.clientId, as]] : []
  }))
  const switched = (id: string) => drawn.has(id) && drawnAs.has(id) && drawn.get(id) !== drawnAs.get(id)
  unfoldFor(shown.filter((p) => (refilled && p.text.root.body) || !placedBefore.has(p.thread.clientId) || switched(p.thread.clientId)))
  drawnAs = drawn
  refilled = false
  for (const p of shown) placedBefore.add(p.thread.clientId)
  // Drawn, so what it hangs from can be measured: a page's first comment has only now its layer.
  if (opening) void nextTick(openSent)
}

/** The page changed: paint in the next frame, once for every change until then. */
function askRepaint(): void {
  if (repaintFrame !== 0) return
  repaintFrame = requestAnimationFrame(() => {
    repaintFrame = 0
    repaint()
  })
}

/** The pointer is up, or its gesture has become something else: what waited for that is painted. */
function onRelease(): void {
  pressed = false
  if (!waiting) return
  waiting = false
  askRepaint()
}

/** Watches the roots for changes, leaving out the surface's own, which would repaint for ever. */
function watchChanges(roots: readonly Root[]): void {
  changes?.disconnect()
  if (typeof MutationObserver === 'undefined') return
  changes = new MutationObserver((records) => {
    if (records.some((r) => !inSurface(r.target))) askRepaint()
  })
  for (const { node } of roots) {
    changes.observe(node, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['hidden'] })
  }
}

/** `ReportBody` has written the report (again): the comments are drawn anew, and the selection read again. */
function filled(): void {
  refilled = true
  onSelection()
  repaint()
}

/**
 * A code view coloured after `filled`, replacing text nodes the highlights
 * and the selection ran over: paint again, and put the selection back from
 * its offsets, which colouring doesn't move (add-code-blocks D14), so the
 * Comment control stays where it is, for the same quote.
 */
function recoloured(): void {
  const report = reportRoot.value
  if (!report) return
  const anchor = selected?.anchor
  const range = anchor && !anchor.item ? rangeOf(report.node, anchor.start, anchor.end) : null
  if (range) select(shownRanges(range, textNodes(report.node)).ranges)
  refilled = true
  repaint()
}

/** Selects words where they are shown, from the first of them to the last. */
function select(ranges: readonly Range[]): void {
  const [first, last] = [ranges[0], ranges[ranges.length - 1]]
  if (first && last) document.getSelection()?.setBaseAndExtent(first.startContainer, first.startOffset, last.endContainer, last.endOffset)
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
    onPageMoved()
  })
}

/** The page's pointer events are heard on the article, where a report's come out of its shadow root. */
watch(
  () => articleRoot.value?.host,
  (el, _, onCleanup) => {
    if (!el) return
    el.addEventListener('pointermove', onPointerMove)
    el.addEventListener('pointerover', onPointerOver)
    el.addEventListener('pointerleave', onPointerLeave)
    el.addEventListener('pointerdown', onPointerDown)
    el.addEventListener('click', onClick, true)
    el.addEventListener('focusin', onIconFocus)
    el.addEventListener('focusout', onIconBlur)
    onCleanup(() => {
      el.removeEventListener('pointermove', onPointerMove)
      el.removeEventListener('pointerover', onPointerOver)
      el.removeEventListener('pointerleave', onPointerLeave)
      el.removeEventListener('pointerdown', onPointerDown)
      el.removeEventListener('click', onClick, true)
      el.removeEventListener('focusin', onIconFocus)
      el.removeEventListener('focusout', onIconBlur)
    })
  },
  { immediate: true },
)

const sameAnchor = (a: Anchor | undefined, b: Anchor | undefined) =>
  a !== undefined &&
  b !== undefined &&
  a.start === b.start &&
  a.end === b.end &&
  a.quote === b.quote &&
  a.part === b.part &&
  (a.item && itemKey(a.item)) === (b.item && itemKey(b.item))

/** What the browser says is selected, through `getComposedRanges`, which sees into a report's shadow root. */
function selectedRange(): AbstractRange | undefined {
  const shadowRoots = roots.value.flatMap((r) => (r.node instanceof ShadowRoot ? [r.node] : []))
  return document.getSelection()?.getComposedRanges({ shadowRoots })[0]
}

/** The selection, if a comment can be made on it. */
function readSelection(): (Picked & { range: Range; text: PartText }) | undefined {
  const range = selectedRange()
  const read = range && !range.collapsed ? selectionAnchor(readTexts(roots.value), items.value, range) : null
  if (!read) return undefined
  const { anchor, text } = read
  return { anchor, version: props.page.version, tooLong: !quoteFits(anchor.quote), range: read.range, text }
}

/** Where words are on the page now, whichever version they were selected on: the nearest to where they were. */
function find(anchor: Anchor): { range: Range; text: PartText } | undefined {
  const texts = readTexts(roots.value)
  const text = anchor.item ? texts.part(itemKey(anchor.item), anchor.part ?? '') : texts.body()
  const range = text && locate(text.root.node, anchor, text)
  return text && range ? { range, text } : undefined
}

/**
 * Whether the control is up for this very selection, and the page still says
 * what it quotes there. A fold opening inside the selection shows more text,
 * but nobody selected that; text that changes in place can leave the ends as they were.
 */
function stillOffered(): boolean {
  const c = control.value
  if (!c || !sameRange(offeredFor, selectedRange())) return false
  const { anchor } = c
  const texts = readTexts(roots.value)
  const text = anchor.item ? texts.part(itemKey(anchor.item), anchor.part ?? '') : texts.body()
  return text?.text.slice(anchor.start, anchor.end) === anchor.quote
}

/** Whether the control was closed or used for this selection: the same words, or the same ends with more text showing between them. */
const isSpent = (anchor: Anchor | undefined) =>
  spent !== undefined && (sameAnchor(spent, anchor) || sameRange(offeredFor, selectedRange()))

/** Records the selection; a changed one takes the Comment control away (it is offered again once finished). */
function onSelection(): void {
  if (stillOffered()) return
  const now = readSelection()
  selected = now && { anchor: now.anchor, version: now.version, tooLong: now.tooLong }
  if (!isSpent(selected?.anchor)) spent = undefined
  if (control.value && !sameAnchor(control.value.anchor, selected?.anchor)) control.value = undefined
}

/** Whether what was selected in a file shown Rendered is still there to be selected again. */
function isDrawnYet(picked: AbstractRange | undefined): picked is AbstractRange {
  if (!picked || !(renderedOf(picked.startContainer) || renderedOf(picked.endContainer))) return false
  const holds = (node: Node, offset: number) => node.isConnected && offset <= (node instanceof CharacterData ? node.length : node.childNodes.length)
  return holds(picked.startContainer, picked.startOffset) && holds(picked.endContainer, picked.endOffset)
}

/** The end of the last line box of a range, where it is shown, in page coordinates; of the words `picked` for it, where those are. */
function endOf({ range, text }: { range: Range; text: PartText }, picked?: AbstractRange): { x: number; y: number; height: number } | undefined {
  const words = isDrawnYet(picked) ? pickedIn(picked) : undefined
  const { ranges, nodes } = words ? { ranges: [words.range], nodes: words.nodes } : shownRanges(range, text.nodes)
  const lines = lineBoxes(text.root.node, ranges, new DOMRect(), nodes)
  const last = lines.boxes[lines.boxes.length - 1]
  const end = lines.end ?? (last && { x: last.left + last.width, y: last.top, height: last.height })
  return end && { x: end.x + window.scrollX, y: end.y + window.scrollY, height: end.height }
}

/**
 * Shows the control for a selection, and records the selection with it: the
 * pointer can go up before the browser says the selection changed, and while
 * the control is up for it, `onSelection` leaves it alone.
 */
function offer({ anchor, version, tooLong }: Picked, at: { x: number; y: number; height: number }): void {
  selected = { anchor, version, tooLong }
  control.value = { ...selected, at }
  offeredFor = selectedRange()
  spent = undefined
}

/** A selection was finished (D2): offer the Comment control at its end, or take it away if there's nothing to comment on. */
function onFinish(): void {
  if (stillOffered()) return
  const now = readSelection()
  if (!now) {
    control.value = undefined
    return
  }
  if (isSpent(now.anchor) || sameAnchor(control.value?.anchor, now.anchor)) return
  const at = endOf(now, selectedRange())
  if (!at) return
  offer(now, at)
  status.value?.say(now.tooLong ? `Comments can quote at most ${QUOTE_LIMIT} characters.` : 'Comment available')
}

/** The window changed size and the text may have wrapped anew: the control and the compose box move with it. */
function onResize(): void {
  remeasureControl()
  const d = draft.value
  if (d) {
    const words = !d.opener && d.version === props.page.version ? find(d.anchor) : undefined
    const end = words && endOf(words, d.picked)
    const now = d.opener ? under(d.opener) : end && { x: end.x, y: end.y + end.height }
    if (now) draft.value = { ...d, at: now }
  }
  // The cards follow their text, measured again; one whose text isn't shown keeps its place.
  remeasurePreview()
  const t = pinnedThread.value
  const was = pinnedPlace.value
  const pinnedAt = t && was && placeOf([t.id])
  if (was && pinnedAt) {
    const { sent } = was
    // The one Send opened never goes to its index row, which may be off screen.
    const moved = pinnedAt.boxes.length > 0 || (pinnedAt.dockTo && !sent)
    pinnedPlace.value = { ...(moved ? pinnedAt : { ...was, column: pinnedAt.column }), sent, icon: iconBox(sent), placed: undefined }
  }
  ride()
}

/** Moves the Comment control to its selection's end, where that is now; with `moved`, only if it has moved. */
function remeasureControl(moved = false): void {
  const c = control.value
  const now: { anchor?: Anchor; range: Range; text: PartText } | undefined = c && (stillOffered() ? find(c.anchor) : readSelection())
  // Its words are gone, as when their file is shown another way, or Rendered has none for them.
  if (c && (!now || shownRanges(now.range, now.text.nodes).ranges.length === 0)) {
    control.value = undefined
    return
  }
  const at = now && (!now.anchor || sameAnchor(now.anchor, c?.anchor)) ? endOf(now, selectedRange()) : undefined
  if (!c || !at || (moved && Math.hypot(at.x - c.at.x, at.y - c.at.y) < 1)) return
  control.value = { ...c, at }
}

/** Moves the hover card to its highlights, where they are now; with `moved`, only if they have moved. */
function remeasurePreview(moved = false): void {
  const p = preview.value
  const place = p && placeOf(previewIds.value)
  const [was, now] = [p?.place.boxes[0]?.top, place?.boxes[0]?.top]
  if (!p || !place || now === undefined || (moved && was !== undefined && Math.abs(now - was) < 1)) return
  preview.value = { ...p, place }
}

/**
 * Where on the page the things a card or the compose box is on start, the
 * closest first: its words, its item, the index row its card is docked to,
 * and the article or the report; undefined for one that isn't drawn.
 */
type Tops = readonly (number | undefined)[]

function topsOf(anchor: Anchor, words: Range | undefined, row?: Element | null): Tops {
  const item = anchor.item && articleRoot.value?.node.querySelector(`[data-ao-item="${CSS.escape(itemKey(anchor.item))}"]`)
  const root = (anchor.item ? undefined : reportRoot.value) ?? articleRoot.value
  return [words, item, row, root?.host].map((at) => {
    const box = at?.getBoundingClientRect()
    return box && box.height > 0 ? box.top + window.scrollY : undefined
  })
}

/** How far down the page things have moved, by the closest of them that is drawn both times. */
function movedBy(was: Tops, now: Tops): number {
  const i = was.findIndex((top, i) => top !== undefined && now[i] !== undefined)
  return (now[i] ?? 0) - (was[i] ?? 0)
}

/** What the open card, and the open compose box, were on when last placed or carried (keep-threads-beside-their-words D1). */
let cardOn: { client: string; tops: Tops } | undefined
let boxOn: { key: number; tops: Tops } | undefined
/** How far the page was scrolled before anything in it changed. */
let scrolled = 0
/** The page is changing: where the card and the box stood before, and how far what they are on has moved since. */
let change: { scroll: number; card?: { from: Placement; by: number }; box?: { y: number; by: number } } | undefined
let settling = 0

const cardTops = (t: CommentThread) =>
  topsOf(
    t.anchor,
    painted.value.find((p) => p.thread.id === t.id)?.ranges[0],
    pinnedPlace.value?.dockTo ? document.getElementById(threadDomId(t.id)) : undefined,
  )
const boxTops = (d: Draft) => {
  const found = find(d.anchor)
  return topsOf(d.anchor, found && shownRanges(found.range, found.text.nodes).ranges[0])
}

/** Notes what the open card and box are on, once they are placed. */
function ride(): void {
  const t = pinnedThread.value
  const d = draft.value
  cardOn = t && !medium.value ? { client: t.clientId, tops: cardTops(t) } : undefined
  boxOn = d && !narrow.value ? { key: d.key, tops: boxTops(d) } : undefined
  change = undefined
  scrolled = window.scrollY
}

/** Moves the open card and box as far as what they are on has moved, keeping what was in the window in it (D1, D2). */
function carry(): void {
  const t = pinnedThread.value
  const card = pinnedCard.value
  const from = change?.card?.from ?? card?.placement()
  if (change && t && card && from && cardOn?.client === t.clientId) {
    const tops = cardTops(t)
    const by = (change.card?.by ?? 0) + movedBy(cardOn.tops, tops)
    change.card = { from, by }
    cardOn = { client: t.clientId, tops }
    card.carry(from, by, change.scroll, placeOf([t.id])?.boxes ?? [], iconBox(pinnedPlace.value?.sent))
  }
  const d = draft.value
  if (change && d && boxOn?.key === d.key) {
    const tops = boxTops(d)
    const { y } = change.box ?? d.at
    const by = (change.box?.by ?? 0) + movedBy(boxOn.tops, tops)
    change.box = { y, by }
    boxOn = { key: d.key, tops }
    const to = composeView.value?.carried(y, by, change.scroll)
    if (to !== undefined && Math.abs(to - d.at.y) >= 0.5) draft.value = { ...d, at: { x: d.at.x, y: to } }
  }
}

/** The page got too short for how far it was scrolled, and the browser scrolled it back to its end. */
const cutShort = (was: number) =>
  window.scrollY < was - 1 && window.scrollY >= document.documentElement.scrollHeight - window.innerHeight - 1

/**
 * The page changed. Where that moved nothing the card and the box are on, and
 * didn't cut the page short, there is nothing to do: any other scroll is
 * yours. Otherwise the browser may yet move the scroll for it, so they are
 * carried again in the next two frames, and on while the page is still being
 * cut short: where it stood, the card or the box held the page open, and each
 * time it moves the page can shrink by about a window more.
 */
function onPageMoved(): void {
  if (!cardOn && !boxOn && !preview.value && !control.value) return
  // Measured first, which lays the page out as it is now: only then has a page cut short scrolled.
  const t = pinnedThread.value
  const d = draft.value
  const moved = (cardOn && t ? movedBy(cardOn.tops, cardTops(t)) : 0) || (boxOn && d ? movedBy(boxOn.tops, boxTops(d)) : 0)
  remeasurePreview(true)
  remeasureControl(true)
  if (!change && !moved && !cutShort(scrolled)) return
  change ??= { scroll: scrolled }
  carry()
  cancelAnimationFrame(settling)
  settle(1, window.scrollY)
}

/** The most frames to go on for, should the page never come to rest. */
const LONGEST_SETTLE = 60

function settle(frame: number, was: number): void {
  settling = requestAnimationFrame(() => {
    const more = frame < 2 || (frame < LONGEST_SETTLE && cutShort(was))
    const now = window.scrollY
    carry()
    if (more) {
      settle(frame + 1, now)
      return
    }
    change = undefined
    scrolled = now
  })
}

/** Notes how far you have scrolled, but not how far the browser does as the page changes. */
function onScrolled(): void {
  if (!change) scrolled = window.scrollY
}

/** The article changed size: a picture came, a fold opened, a font loaded. */
let sizes: ResizeObserver | undefined
/** What is pinned at the window's top grew or shrank, and the page moved for it: `scrolled` is still from before (reload-after-update D2). */
let stopInset: (() => void) | undefined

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
 * Opens the compose box to comment on `target`: in the
 * control's place, or under `opener`, an item's icon. A box already open
 * gives way to it, keeping its text when there is any, so selecting again to
 * widen or narrow the quote keeps what you typed (D3).
 */
function start(target: Target, opener?: HTMLElement): void {
  returnFocus = deepActive()
  fromControl = !opener && returnFocus?.closest('[data-comment-surface="control"]') != null
  const text = draft.value?.text.trim() ? draft.value.text : ''
  const { item } = target.anchor
  const on = item ? chipQuote(items.value.find((i) => i.key === itemKey(item))?.name ?? '') : 'the Report'
  draft.value = { ...target, name: `Comment on ${on}`, opener, text, key: ++drafts, autofocus: true }
  closeControl()
  // Under 40 rem the box opens in the sheet, in place of a thread pinned there (whose reply, if
  // any, is kept for when it is pinned again).
  if (narrow.value && pinnedThread.value) unpin()
}

/** Comment was pressed in the control: on its selection. */
function startOnSelection(): void {
  const c = control.value
  if (!c || c.tooLong) return
  start({ anchor: c.anchor, version: c.version, at: { x: c.at.x, y: c.at.y + c.at.height }, picked: offeredFor })
}

/** An item's icon was pressed: on the item as a whole, quoting its name. */
function startOnItem(icon: HTMLButtonElement): void {
  const key = icon.closest('[data-ao-item]')?.getAttribute('data-ao-item')
  const found = items.value.find((i) => i.key === key)
  const at = under(icon)
  if (!found || !at) return
  const target = { anchor: { item: found.item, quote: found.name }, version: props.page.version, at }
  start(target, icon)
}

/** Just under an icon, in page coordinates; undefined where it isn't drawn (its group is folded). */
function under(icon: HTMLElement): { x: number; y: number } | undefined {
  const box = icon.getBoundingClientRect()
  return box.width > 0 ? { x: box.left + window.scrollX, y: box.bottom + window.scrollY } : undefined
}

/** An item's icon, and what it was on when it was pressed or took focus: a new version can draw another item in the same elements. */
interface OnIcon {
  icon: HTMLElement
  item: Item
  name: string
}

/** The key of the item an icon is on now. */
const keyAt = (icon: HTMLElement) => icon.closest('[data-ao-item]')?.getAttribute('data-ao-item') ?? undefined

/**
 * Where focus that was on an icon belongs on the page as it is now: that icon while it is still its
 * item's, or the item's same icon where a new version moved it or drew it anew. With the item gone or
 * not drawn, its question's; with that gone too, the page's heading.
 */
function iconNow({ icon, item, name }: OnIcon): HTMLElement | undefined {
  const now = itemNow(item, name, items.value)
  const icons = (key: string) =>
    articleRoot.value?.node.querySelector<HTMLElement>(`[data-ao-item="${CSS.escape(key)}"] ${TOOLS} button`)
  const heads: Item[] = item.kind === 'option' ? [{ kind: 'question', id: item.of }, { kind: 'input', id: item.of }] : []
  const places = [
    now && keyAt(icon) === now.key ? icon : undefined,
    ...[...(now ? [now.item] : []), ...heads].map((i) => icons(itemKey(i))),
    articleRoot.value?.node.querySelector<HTMLElement>('.page-head h1'),
  ]
  return places.find((el) => el?.isConnected && el.getClientRects().length > 0) ?? undefined
}

/** The box, in page coordinates, of the icon a comment was sent from, or of the one that has its focus now. */
function iconBox(sent: SentFrom | undefined): Box | undefined {
  const r = sent?.icon && iconOf(iconNow(sent.icon) ?? null)?.getBoundingClientRect()
  return r && { left: r.left + window.scrollX, top: r.top + window.scrollY, width: r.width, height: r.height }
}

/** The icon with focus, if one has it. */
let resting: OnIcon | undefined

/** Notes the item of the icon with focus, as it is now. */
function rest(icon: HTMLElement): void {
  const info = items.value.find((i) => i.key === keyAt(icon))
  resting = info && { icon, item: info.item, name: info.name }
}

/**
 * Focus left an icon. Only once the page has been drawn is it known whether
 * it was you who moved it, or a new version that took the icon away.
 */
function onIconBlur(e: FocusEvent): void {
  if (!iconOf(e.target)) return
  if (e.relatedTarget) resting = undefined
  else
    setTimeout(() => {
      if (resting && document.activeElement !== resting.icon) resting = undefined
    })
}

/**
 * The page was drawn anew under focus on an icon. Focus that fell to the
 * page, or is now on another item's icon, goes to its own item's, wherever
 * that is (`iconNow`), without scrolling. An item changed where it stands
 * keeps focus.
 */
function keepIconFocus(): void {
  const was = resting
  if (!was) return
  const fell = document.activeElement === document.body
  if (!fell && document.activeElement !== was.icon) return
  if (fell || itemNow(was.item, was.name, items.value)) {
    const to = iconNow(was)
    if (to !== document.activeElement) to?.focus({ preventScroll: true })
  }
  const now = iconOf(document.activeElement)
  if (now) rest(now)
  else resting = undefined
}
watch(() => props.page, keepIconFocus, { flush: 'post' })

/** The pressed icon stays in sight while its box is open, wherever the pointer goes. */
watch(
  () => draft.value?.opener?.closest(TOOLS),
  (tools, before) => {
    before?.removeAttribute('data-held')
    tools?.setAttribute('data-held', '')
  },
)

/** The elements whose Tab stop the arrows have moved, for a new version that takes the option holding it away. */
const roved = new Set<Element>()
watch(
  () => props.page.data,
  () => {
    for (const head of roved) {
      if (head.isConnected) keepStop(head)
      else roved.delete(head)
    }
  },
  { flush: 'post' },
)

/** An icon took focus, by an arrow or a press: it is the Tab stop its question shares (D21). */
function onIconFocus(e: FocusEvent): void {
  const icon = iconOf(e.target)
  if (!icon) return
  rest(icon)
  const head = makeStop(icon)
  if (head) roved.add(head)
}

/** Takes the compose box away, leaving focus alone. */
function dropDraft(): void {
  draft.value = undefined
  returnFocus = null
  fromControl = false
}

/**
 * Closes the compose box, `sent`, `cancelled` by its own Cancel or its sheet's
 * Close, or by Escape, and gives focus back: to the item's icon that opened it,
 * always; else to where it was before Comment was pressed; or, when that was
 * the control, which went with the box, to the text (D3). Unsent, the words
 * are selected again too, however Comment was pressed. The text and the words
 * are left alone unless focus is still in the box (a browser may not focus
 * Cancel as it is clicked) and nothing newer is selected: a newer selection,
 * its control and focus stay as they are.
 */
function closeDraft(how?: 'sent' | 'cancelled'): void {
  const d = draft.value
  const inBox = how === 'cancelled' || deepActive()?.closest('[data-comment-surface="box"]') != null
  const back = returnFocus
  const toText = fromControl
  // Read before focus moves, which clears it in WebKit.
  const newer = readSelection() !== undefined
  dropDraft()
  const icon = d?.opener && d.anchor.item && iconNow({ icon: d.opener, item: d.anchor.item, name: d.anchor.quote })
  if (icon) {
    icon.focus({ preventScroll: true })
    return
  }
  if (!toText && back instanceof HTMLElement && back !== document.body && back.isConnected) back.focus({ preventScroll: true })
  // A text box needs the selection for its own caret.
  if (!d || d.opener || !inBox || newer || (!toText && isTextBox(back))) return
  if (toText || how !== 'sent') void nextTick(() => backToText(d, how === 'sent', toText))
}

/**
 * Cancelled with the quote still where it was selected: the selection and
 * the control come back, with focus on Comment if it was pressed from there (a
 * further Escape closes the control, D28). Otherwise, for one pressed from
 * there, a caret at the quote's end, where it is still on the page, so caret
 * browsing goes on from there.
 */
function backToText(d: Draft, sent: boolean, toText: boolean): void {
  const selection = document.getSelection()
  const found = find(d.anchor)
  const shown = found && shownRanges(found.range, found.text.nodes).ranges
  const last = shown?.[shown.length - 1]
  if (!selection || !shown || !last) return
  if (!sent && d.version === props.page.version) {
    const { picked } = d
    if (isDrawnYet(picked)) selection.setBaseAndExtent(picked.startContainer, picked.startOffset, picked.endContainer, picked.endOffset)
    if (!sameAnchor(readSelection()?.anchor, d.anchor)) select(shown)
    const now = readSelection()
    const at = now && sameAnchor(now.anchor, d.anchor) ? endOf(now, selectedRange()) : undefined
    if (now && at) {
      offer(now, at)
      if (toText) void nextTick(() => controlView.value?.focus())
      return
    }
  }
  if (toText) selection.collapse(last.endContainer, last.endOffset)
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

/**
 * Send in the compose box: the comment goes, and its thread opens where the
 * box was written from (rewriting-state-and-sent-threads D1, D6). Docked, it
 * waits to be drawn. In the sheet it hangs from nothing, so it takes the
 * box's place there at once, and focus last, after the text has its caret.
 */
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
      anchor: d.anchor,
    },
  })
  closeDraft('sent')
  // A double-click on Send is no longer one on the highlight clicked before it.
  undoClick = undefined
  const icon = d.opener && d.anchor.item && { icon: d.opener, item: d.anchor.item, name: d.anchor.quote }
  opening = { client: clientId, from: { at: d.at, icon } }
  if (medium.value) openSent()
  status.value?.say('Comment sent')
}

/** Reply in the pinned card: a person-made message naming the comment's thread, for the version shown (D21). */
function sendReply(text: string): void {
  const thread = pinnedThread.value
  if (!thread || !takesReply(thread)) return
  const clientId = ulid()
  queue({
    clientId,
    pageId: props.page.id,
    body: { kind: 'message', version: props.page.version, client_id: clientId, data: { text, thread: thread.id } },
  })
  status.value?.say('Comment sent')
  if (thread.ask) emit('asked')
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
 * Tab, while the Comment control shows and focus is in no control or box,
 * goes to it first (add-comments-everywhere D21): the form the words are in
 * comes before it in the page. Says whether it did.
 */
function tabToControl(e: KeyboardEvent): boolean {
  if (e.key !== 'Tab' || !control.value || control.value.tooLong) return false
  if (deepActive()?.closest(`${CONTROLS}, [data-comment-surface], ${OVERLAYS}`)) return false
  controlView.value?.focus()
  return true
}

/** The arrows, Home and End in the item icons (add-comments-everywhere D21). Says whether the key was theirs. */
function moveInIcons(e: KeyboardEvent): boolean {
  const icon = iconOf(e.target)
  const to = icon && rove(icon, e.key)
  to?.focus()
  return !!to
}

/**
 * Escape closes one comment surface per press (D28): the one focus is in
 * (the boxes close themselves); otherwise, unless focus is in another
 * dialog, popover or text box, the first open one (`closeFirst`). An Escape
 * something else has handled is left alone.
 */
function onKeydown(e: KeyboardEvent): void {
  // A key held down to send or close goes on in the item's icon, the card's Reply or the comment's
  // marker, which has focus again: it isn't a new press (rewriting-state-and-sent-threads D7).
  const opener =
    e.target instanceof Element && (iconOf(e.target) || e.target.closest('.thread-card-reply, .comment-marker, .item-marker'))
  if (e.repeat && (e.key === 'Enter' || e.key === ' ') && opener) {
    e.preventDefault()
    return
  }
  const plain = !e.defaultPrevented && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey
  if (plain && (tabToControl(e) || moveInIcons(e))) {
    e.preventDefault()
    return
  }
  if (e.key !== 'Escape' || e.defaultPrevented || e.isComposing) return
  const focused = document.activeElement
  const surface = focused?.closest('[data-comment-surface]')?.getAttribute('data-comment-surface')
  if (surface === 'box' && draft.value) closeDraft()
  else if (surface === 'control' && control.value) closeControl()
  else if (surface === 'card' && previewCard.value?.hasFocus()) closePreviewToMarker()
  else if (surface === 'card' && pinnedCard.value?.hasFocus()) unpin()
  else if (surface) return
  else if (focused?.closest(OVERLAYS) || isTextBox(focused)) return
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
  // Captured, so a control that stops the event still lets the waiting repaint go.
  document.addEventListener('pointerdown', onPress, true)
  document.addEventListener('click', onClickOutside, true)
  document.addEventListener('pointerup', onRelease, true)
  document.addEventListener('pointercancel', onRelease, true)
  // Absent under a DOM that lays nothing out: the window counts as wide there.
  const media = (query: string) => (typeof window.matchMedia === 'function' ? window.matchMedia(query) : undefined)
  const coarse = media('(pointer: coarse)')
  stopFinishing = selectionFinisher(document, onFinish, { coarse: () => coarse?.matches ?? false })
  narrowQuery = media('(width < 40rem)')
  mediumQuery = media('(width < 56rem)')
  onWidth()
  narrowQuery?.addEventListener('change', onWidth)
  mediumQuery?.addEventListener('change', onWidth)
  window.addEventListener('resize', onResize)
  window.addEventListener('scroll', onScrolled, { passive: true })
  scrolled = window.scrollY
  sizes = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(onPageMoved)
  if (sizes && articleRoot.value) sizes.observe(articleRoot.value.host)
  stopInset = onTopInset(onPageMoved)
})

onBeforeUnmount(() => {
  disposed = true
  document.removeEventListener('selectionchange', onSelection)
  document.removeEventListener('keydown', onKeydown)
  document.removeEventListener('pointerdown', onPress, true)
  document.removeEventListener('click', onClickOutside, true)
  document.removeEventListener('pointerup', onRelease, true)
  document.removeEventListener('pointercancel', onRelease, true)
  changes?.disconnect()
  cancelRepaint()
  stopFinishing?.()
  narrowQuery?.removeEventListener('change', onWidth)
  mediumQuery?.removeEventListener('change', onWidth)
  window.removeEventListener('resize', onResize)
  window.removeEventListener('scroll', onScrolled)
  sizes?.disconnect()
  stopInset?.()
  cancelAnimationFrame(settling)
  if (pointerFrame !== 0) cancelAnimationFrame(pointerFrame)
  clearRest()
  clearGrace()
  if (typeof Highlight !== 'undefined') {
    CSS.highlights.delete(HIGHLIGHT)
    CSS.highlights.delete(PINNED)
  }
})

// After the update that brings a change, so the page is drawn with it.
const NO_ROOTS: readonly Root[] = []
watch(
  [() => (any.value ? roots.value : NO_ROOTS), threads, () => (any.value ? items.value : undefined), () => props.page.version] as const,
  ([now], [before]) => {
    if (now !== before) watchChanges(now)
    repaint()
  },
  { flush: 'post', immediate: true },
)
watch(pinned, paintPinned)
// After the repaint, so the words' new places are known. The two that open a surface come after it is drawn.
watch(() => props.page, onPageMoved, { flush: 'post' })
// Getters, so that only a real change counts: a shallow ref among the sources would run it on every one.
watch([() => pinnedPlace.value, () => pinnedClient.value, () => draft.value?.key, () => medium.value, () => narrow.value], ride, { flush: 'post' })
watch(
  () => articleRoot.value?.host,
  (el, before) => {
    if (before) sizes?.unobserve(before)
    if (el) sizes?.observe(el)
  },
)

/** What the bottom sheet holds (D15): the compose box under 40 rem, else the pinned thread under 56 rem. */
const sheetHolds = computed<'box' | 'thread' | undefined>(() => {
  if (draft.value && narrow.value) return 'box'
  if (pinnedThread.value && pinnedPlace.value && medium.value) return 'thread'
  return undefined
})
watch(
  () => sheetHolds.value === 'box',
  (inSheet) => emit('box', inSheet),
)
/** What the sheet is drawn anew for: another thread, but not the one Send opened, which takes the compose box's place. */
const sheetKey = computed(() => (sheetHolds.value === 'thread' && !pinnedPlace.value?.sent ? `thread:${cardFor.value}` : 'box'))
/** What takes the place of something else in the same sheet starts at its top. */
watch(
  [sheetHolds, cardFor],
  () => {
    const el = sheetView.value?.$el as HTMLElement | undefined
    if (el) el.scrollTop = 0
  },
  { flush: 'post' },
)
/** Whether the pinned thread shows, docked or in the sheet: the compose box takes the sheet first. */
const pinnedShown = computed(() => !!pinnedThread.value && !!pinnedPlace.value && !(draft.value && narrow.value))

/** The sheet was closed (its button or Escape): what it holds closes, as Cancel or the card's close would. */
function closeSheet(): void {
  if (sheetHolds.value === 'box') closeDraft('cancelled')
  else if (sheetHolds.value === 'thread') unpin()
}

/** The threads a card shows now: the page looks at what can be read there (D22). */
const openThreads = computed<ReadonlySet<string>>(() => {
  const open = new Set(previewIds.value)
  if (pinned.value !== undefined && pinnedShown.value) open.add(pinned.value)
  return open
})
/** The page has been handed comments. Before that it has none, and hears nothing, since each time draws it again. */
let handed = false
watch(
  [listed, places, openThreads, ready],
  ([t, p, o, r]) => {
    if (t.length === 0 && !handed) return
    handed = true
    emit('comments', { threads: t, places: p, open: o, ready: r })
  },
  { immediate: true },
)

defineExpose({ showThread, drawn, start })
</script>

<template>
  <div ref="own" class="comment-surface">
    <!--
      The Comment control and the compose box come right after the form or the report in the tab order, so the
      first Tab from a selection reaches Comment ahead of the markers (WCAG 2.4.3). They are
      top-layer popovers placed in page coordinates, so this order changes nothing on screen.
    -->
    <CommentControl v-if="control" ref="controlView" :at="control.at" :too-long="control.tooLong" :narrow="narrow" @start="startOnSelection" />
    <CommentBox
      v-if="draft && !narrow"
      ref="composeView"
      :key="draft.key"
      v-model="draftText"
      role="form"
      :aria-label="draft.name"
      :quote="draft.anchor.quote"
      label="Comment"
      :at="draft.at"
      :sheet="false"
      :autofocus="draft.autofocus"
      @send="sendComment"
      @cancel="closeDraft('cancelled')"
    />
    <CommentLayer
      v-if="painted.length > 0 || marks.length > 0"
      ref="layer"
      :frame-host="articleRoot?.host"
      :roots="roots"
      :painted="painted"
      :marks="marks"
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
      :shown="page.version"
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
      :key="cardFor"
      :threads="[pinnedThread]"
      :shown="page.version"
      :step="step"
      :pinned="true"
      :anchor-boxes="pinnedPlace.boxes"
      :dock-to="pinnedPlace.dockTo"
      :sent-from="pinnedPlace.sent?.at"
      :icon="pinnedPlace.icon"
      :placed="pinnedPlace.placed"
      :column="pinnedPlace.column"
      :sheet="false"
      v-model:reply="pinnedReplyText"
      @close="unpin()"
      @step="stepThread"
      @reply="sendReply"
      @dismiss="dismiss"
    />
    <ToolsTip :host="articleRoot?.host" />
    <!-- The bottom sheet: the compose box under 40 rem, or the pinned thread under 56 rem (D15). -->
    <CommentSheet
      v-if="sheetHolds"
      :id="sheetHolds === 'thread' ? PINNED_ID : undefined"
      ref="sheetView"
      :key="sheetKey"
      :label="sheetHolds === 'thread' && pinnedThread ? `Thread: ${chipQuote(pinnedThread.anchor.quote)}` : (draft?.name ?? '')"
      :data-comment-surface="sheetHolds === 'thread' ? 'card' : 'box'"
      @close="closeSheet"
    >
      <CommentBox
        v-if="sheetHolds === 'box' && draft"
        ref="composeView"
        :key="draft.key"
        v-model="draftText"
        role="form"
        :aria-label="draft.name"
        :quote="draft.anchor.quote"
        label="Comment"
        :sheet="true"
        :autofocus="draft.autofocus"
        @send="sendComment"
        @cancel="closeDraft('cancelled')"
      />
      <ThreadCard
        v-else-if="sheetHolds === 'thread' && pinnedThread && pinnedPlace"
        ref="pinnedCard"
        :key="cardFor"
        :threads="[pinnedThread]"
        :shown="page.version"
        :step="step"
        :pinned="true"
        :anchor-boxes="pinnedPlace.boxes"
        :column="pinnedPlace.column"
        :sheet="true"
        v-model:reply="pinnedReplyText"
        @close="unpin()"
        @step="stepThread"
        @reply="sendReply"
        @dismiss="dismiss"
      />
    </CommentSheet>
    <!-- Outside the page, beside the reply pill's own status, so it never reads as something the page says. -->
    <Teleport to="body"><CommentStatus ref="status" /></Teleport>
  </div>
</template>
