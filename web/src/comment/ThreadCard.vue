<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { chipQuote } from '../answer/threads'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import { shortTime } from '../text/format'
import { Markdown } from '../text/Markdown'
import { topInset } from '../top/inset'
import CardQuote from './CardQuote.vue'
import CommentBox from './CommentBox.vue'
import { type CommentEntry, type CommentThread, stateWord, takesReply } from './threads'
import { type Box, MARGIN, type Placement, carriedTo } from './layer'

// A comment thread behind its highlight (add-comment-popover D5, D19, D21,
// D29), in the top layer (`popover="manual"`: we decide when it closes) and
// placed in page coordinates, so it scrolls with its text. Each thread shows
// "On" and its quote on one line (`CardQuote`: pressed, a cut one shows
// whole), your comment (saying "Made on version N"
// when that isn't the one shown), the agent's replies (marked
// Agent, drawn as Markdown, each carrying `data-reply-id` for the reply
// pill) and your reply-backs with their state, in the order made. An entry
// still in the outbox has no time yet, so it shows its state instead.
//
// As a hover preview it has no role, lists every thread under the pointer,
// each with its own pin, and hangs below the highlight's last line, or above
// its first when there is more room there, never over it. The window's top is
// the pinned top bar's lower edge here (reload-after-update D2). Pinned, it holds
// one thread, is a labelled non-modal dialog, and docks at the report
// column's right edge, level with the highlight's first line, or below the
// highlight if it would cover it (or level with `dockTo`, a thread with no
// highlight). One that Send opened (`sentFrom`) stays whole inside the window
// as its reply comes: too low down, it is held by its bottom edge, and above
// the window, by its top at the window's; and with
// no highlight it opens where the compose box was
// (rewriting-state-and-sent-threads D6). It is placed when it opens and when its boxes are measured
// again (a resize). When the page changes under it, it moves with what it is on (`carry`,
// keep-threads-beside-their-words D1). Nothing else the agent does moves it: a reply grows
// it away from its highlight (down, or up for a card above it) and moves
// nothing else.
//
// In the bottom sheet (`sheet`, D15) it is drawn in the sheet's flow: the
// sheet is the dialog, named as the pinned card would be, and holds the close
// button.
//
// Pinned from an item's marker that stands for several threads (`step`), the
// quote's line also says which one this is, with Previous and Next, which show
// another in the same card (add-comments-everywhere D18). They can come while
// the card is open, when the agent makes another thread Outdated, so that line
// is as tall without them and the quote, cut to one line, gives them the room:
// nothing under it moves. They stay for as long as the card is open, and are
// never `disabled`, so what the agent does can't take focus from them.
//
// Reply shows once a comment of yours is stored, beside its state until the
// agent has replied; an agent's comment has the state alone, since the
// service refuses a reply-back to it (add-comments-everywhere D13), and is
// marked Agent, as its replies are. An Ask's
// comment carries the Ask tag. Reply opens a reply box in the card (the compose box, drawn in the flow);
// Send and Cancel close it and give focus back to Reply.

const props = defineProps<{
  threads: CommentThread[]
  pinned: boolean
  /** The highlights' line boxes, in page coordinates. */
  anchorBoxes: readonly Box[]
  /** Docked level with this instead, when the thread has no highlight (D25). */
  dockTo?: HTMLElement
  /** Send opened it: where its compose box hung from, in page coordinates. */
  sentFrom?: { x: number; y: number }
  /** The item's icon it was sent from, which has focus again: such a card leaves it uncovered. */
  icon?: Box
  /** Where it was a moment ago, when a double-click brings it back: it goes there again. */
  placed?: Placement
  /** The report column's box, in page coordinates. */
  column: DOMRect
  sheet: boolean
  /** The version shown: a comment made on another says which. */
  shown?: number
  /** Which of its item's threads a pinned one is, from 1, and of how many. */
  step?: { at: number; of: number }
}>()

const emit = defineEmits<{
  /** Pin `id`; `reply` when Reply was pressed in a preview, so the pinned card opens its reply box. */
  pin: [id: string, reply: boolean]
  close: []
  reply: [text: string]
  /** A reply-back the outbox gave up on is let go. */
  dismiss: [clientId: string]
  /** Previous (-1) or Next (1) was pressed. */
  step: [by: -1 | 1]
  enter: []
  leave: []
}>()

/** Space between the highlight and the card, and the column's edge and a docked card (`md`). */
const GAP = 4
const INSET = 12
/** The greatest height of a card, as a share of the window's (`.thread-card`'s `max-height`). */
const TALLEST = 0.6
/** Room for the quote's line and a line or two under it: a sent card isn't squeezed into less beside its words. */
const LEAST = 96

const el = ref<HTMLElement>()
/** Its place, written through the CSSOM by Vue's style binding (the CSP allows that). */
const place = ref<Record<string, string>>({})
/** Where a pinned card was last placed. */
let last: Placement | undefined
/**
 * The pinned card's reply: undefined while its box is closed, else what is
 * written so far. A model (`v-model:reply`), so the view keeps it when a new
 * window width moves the card between its dock and the sheet.
 */
const reply = defineModel<string | undefined>('reply')
const replying = computed(() => reply.value !== undefined)
/**
 * Whether Reply opened the reply box in this card, so it takes focus as it
 * opens. A box the card mounts with (a kept reply, or a card moved to or
 * from the sheet) leaves focus where it is.
 */
const replyFocus = ref(false)
const replyText = computed({
  get: () => reply.value ?? '',
  set: (text: string) => (reply.value = text),
})

/** Whether Previous and Next show: from the first time there is another thread to go to. */
const steps = ref(false)
watch(
  () => (props.step?.of ?? 1) > 1,
  (more) => {
    if (more) steps.value = true
  },
  { immediate: true },
)
/** Another thread in the same card starts at its top, and a reply kept for it takes no focus. */
watch(
  () => props.threads[0]?.clientId,
  () => {
    replyFocus.value = false
    ;(props.sheet ? el.value?.closest('.comment-sheet') : el.value)?.scrollTo({ top: 0 })
  },
)
function onStep(by: -1 | 1): void {
  const to = (props.step?.at ?? 1) + by
  if (to >= 1 && to <= (props.step?.of ?? 1)) emit('step', by)
}

const finite = (e: CommentEntry) => Number.isFinite(e.madeMs)
/** Your entries show their state where it says something: a reply-back always, and anything not stored yet. */
const showsState = (e: CommentEntry) => e.state !== undefined && (e.kind === 'reply_back' || !finite(e))

/** A card's style at `edge`, the page's top or, `held`, bottom edge of it. */
const styleAt = (left: string, edge: number, held: boolean, most?: string): Record<string, string> => ({
  left,
  ...(held ? heldAt(edge) : { top: `${edge}px` }),
  ...(most ? { maxHeight: most } : {}),
})
/**
 * A card held by its bottom edge grows upward. The top layer's containing block is the initial
 * one, the window's size at the top of the page.
 */
const heldAt = (edge: number) => ({ top: 'auto', bottom: `${document.documentElement.clientHeight - edge}px` })

/** Puts the pinned card at `edge`, and notes it. */
function put(left: string, edge: number, held = false, most?: string): void {
  place.value = styleAt(left, edge, held, most)
  last = { style: place.value, edge, held, width: window.innerWidth, height: window.innerHeight, scroll: window.scrollY }
}

/** What the card covers none of: its words or marker, and the icon focus went back to. */
const keepClear = (boxes: readonly Box[], icon: Box | undefined) => (icon ? [...boxes, icon] : boxes)
/** Whether the card, `width` wide at `left`, would cover some of `boxes` between `start` and `end`. */
const covers = (boxes: readonly Box[], left: number, width: number, start: number, end: number) =>
  boxes.some((b) => b.left + b.width > left && b.left < left + width && b.top < end && b.top + b.height > start)

/**
 * Puts the pinned card against an edge of the window, or, where it could come to cover what shows
 * of `clear`, on the side of that with more room, no taller than that
 * (rewriting-state-and-sent-threads D6).
 */
function fitAt(side: 'head' | 'foot', left: number, width: number, clear: readonly Box[]): void {
  const sy = window.scrollY
  const vh = window.innerHeight
  const tallest = vh * TALLEST
  const [head, foot] = [sy + topInset() + MARGIN, sy + vh - MARGIN]
  const start = side === 'head' ? head : foot - tallest
  const shown = clear.filter((b) => b.top < sy + vh && b.top + b.height > sy + topInset())
  const first = Math.min(...shown.map((b) => b.top)) - GAP
  const end = Math.max(...shown.map((b) => b.top + b.height)) + GAP
  const room = Math.max(first - head, foot - end)
  if (!covers(shown, left, width, start, start + tallest) || room < LEAST) {
    if (side === 'head') put(`${left}px`, head)
    else put(`${left}px`, foot, true)
    return
  }
  const above = first - head >= foot - end
  put(`${left}px`, above ? first : end, above, `${Math.min(tallest, room)}px`)
}

function position(): void {
  const node = el.value
  if (!node || props.sheet) return
  const width = node.offsetWidth
  const height = node.offsetHeight
  const sx = window.scrollX
  const sy = window.scrollY
  const vw = document.documentElement.clientWidth
  const vh = window.innerHeight
  const clampLeft = (x: number) => Math.max(sx + MARGIN, Math.min(x, sx + vw - MARGIN - width))
  const boxes = props.anchorBoxes
  const top = boxes.length > 0 ? Math.min(...boxes.map((b) => b.top)) : undefined
  const bottom = boxes.length > 0 ? Math.max(...boxes.map((b) => b.top + b.height)) : undefined
  const firstLine = boxes.find((b) => b.top === top)
  const lastLine = [...boxes].reverse().find((b) => b.top + b.height === bottom)

  if (props.pinned) {
    const from = boxes.length === 0 ? props.sentFrom : undefined
    const left = clampLeft(from ? from.x : props.column.right - INSET - width)
    const clear = keepClear(boxes, props.icon)
    let at = props.dockTo ? props.dockTo.getBoundingClientRect().top + sy : (top ?? props.column.top)
    // Scrolled away before the window changed, a sent card isn't brought back (rewriting-state-and-sent-threads
    // D6): it is placed as any pinned card is, and without its words it stays where it was.
    const was = last && (last.held ? last.edge - height : last.edge)
    const away = last !== undefined && was !== undefined && (was + height <= last.scroll + topInset() || was >= last.scroll + last.height)
    if (from) at = away && was !== undefined ? was : from.y + GAP
    const head = sy + topInset() + MARGIN
    // As it opens, one whose words start behind the top bar, or above the window, starts below the bar.
    if (!last && !props.sentFrom && at < head && bottom !== undefined && bottom > sy + topInset()) at = head
    const tallest = vh * TALLEST
    // A sent card is kept off its words at the greatest height its reply can give it.
    if (covers(clear, left, width, at, at + (props.sentFrom ? tallest : height))) at = Math.max(...clear.map((b) => b.top + b.height)) + GAP
    if (!props.sentFrom || away || (at >= head && sy + vh - at >= tallest)) put(`${left}px`, at)
    // Out of the window, or too low for its reply (rewriting-state-and-sent-threads D6).
    else fitAt(at < head ? 'head' : 'foot', left, width, clear)
    return
  }
  if (!firstLine || !lastLine || top === undefined || bottom === undefined) return
  const below = sy + vh - MARGIN - (bottom + GAP)
  const above = top - GAP - (sy + topInset() + MARGIN)
  if (height <= below || below >= above) {
    place.value = { left: `${clampLeft(lastLine.left)}px`, top: `${bottom + GAP}px` }
    return
  }
  // Above, held by its bottom edge, so a reply that lands while it shows grows it upward, away
  // from the highlight, as far as the top bar.
  place.value = { left: `${clampLeft(firstLine.left)}px`, ...heldAt(top - GAP), maxHeight: `${Math.min(above, vh * TALLEST)}px` }
}

/**
 * What the pinned card is on moved `by` on the page since the card was at `from`, with the page
 * scrolled to `scroll`: it moves as far, and stays in the window if it was in it
 * (keep-threads-beside-their-words D1, D2). `boxes` and `icon` are what it covers none of, now.
 */
function carry(from: Placement, by: number, scroll: number, boxes: readonly Box[], icon: Box | undefined): void {
  const node = el.value
  if (!node || props.sheet) return
  const height = node.offsetHeight
  const top = from.held ? from.edge - height : from.edge
  const to = carriedTo({ top, height, scroll }, by, { scroll: window.scrollY, window: window.innerHeight })
  if (to.edge) fitAt(to.edge, node.getBoundingClientRect().left + window.scrollX, node.offsetWidth, keepClear(boxes, icon))
  else put(from.style.left ?? '', from.edge + by, from.held, from.style.maxHeight)
}

/**
 * Text that wraps anew in another window size makes the browser move the scroll, which it may tell of
 * before or after the resize: only a scroll at the size the card was placed in is the person's.
 */
function onScroll(): void {
  if (last && window.innerWidth === last.width && window.innerHeight === last.height) last.scroll = window.scrollY
}

onMounted(() => {
  if (!props.sheet) el.value?.showPopover()
  if (props.placed && !props.sheet) {
    last = { ...props.placed }
    place.value = last.style
    onScroll()
  } else position()
  window.addEventListener('scroll', onScroll, { passive: true })
})
onBeforeUnmount(() => window.removeEventListener('scroll', onScroll))
watch(() => [props.anchorBoxes, props.column, props.dockTo, props.icon], position, { flush: 'post' })

/** Gives focus to Reply, after the reply box has gone. */
function focusReply(): void {
  void nextTick(() => el.value?.querySelector<HTMLElement>('.thread-card-reply')?.focus({ preventScroll: true }))
}

function onReply(thread: CommentThread): void {
  if (!props.pinned) return emit('pin', thread.id, true)
  replyFocus.value = true
  reply.value ??= ''
  showReplyBox()
}

/**
 * Scrolls the card or the sheet, never the page, to the reply box that just opened, as far as shows its
 * text box under the quote's line: a sent card beside its words can be low, and a thread longer than its
 * sheet (rewriting-state-and-sent-threads D6).
 */
function showReplyBox(): void {
  void nextTick(() => {
    const card = el.value
    const box = card?.querySelector('.comment-box')?.getBoundingClientRect()
    const text = card?.querySelector('.comment-box textarea')?.getBoundingClientRect()
    const head = card?.querySelector('.thread-card-head')?.getBoundingClientRect()
    const scroller = props.sheet ? card?.closest('.comment-sheet') : card
    if (!scroller || !box || !text || !head) return
    const most = text.top - head.bottom
    scroller.scrollTop += Math.min(most, Math.max(0, box.bottom - scroller.getBoundingClientRect().bottom))
  })
}

function sendReply(text: string): void {
  emit('reply', text)
  reply.value = undefined
  focusReply()
}

function cancelReply(): void {
  reply.value = undefined
  focusReply()
}

/** Lets a refused reply-back go; focus, which was on its Dismiss, stays in the card. */
function dismiss(clientId: string): void {
  emit('dismiss', clientId)
  focus()
}

/** Opens the reply box, or focuses it if open (Reply pressed in a preview that then pinned). */
function openReply(): void {
  const thread = props.threads[0]
  if (!props.pinned || !thread || !takesReply(thread)) return
  replyFocus.value = true
  // A kept reply is open already: focus goes into it.
  if (replying.value) void nextTick(() => el.value?.querySelector('textarea')?.focus({ preventScroll: true }))
  reply.value ??= ''
  showReplyBox()
}

/** Where it is placed now. */
const placement = () => last

/** Closes the reply box, if it is open, leaving focus alone; says whether it was. */
function closeReply(): boolean {
  if (!replying.value) return false
  reply.value = undefined
  return true
}

/** Puts focus in the card, without scrolling. */
function focus(): void {
  el.value?.focus({ preventScroll: true })
}

/** Whether focus is in the card. */
function hasFocus(): boolean {
  return !!el.value && el.value.contains(document.activeElement)
}

defineExpose({ openReply, closeReply, placement, carry, focus, hasFocus })
</script>

<template>
  <div
    ref="el"
    class="thread-card"
    :class="{ pinned, 'in-sheet': sheet }"
    :popover="sheet ? undefined : 'manual'"
    data-comment-surface="card"
    :data-card="pinned ? 'pinned' : 'preview'"
    :role="pinned && !sheet ? 'dialog' : undefined"
    :aria-label="pinned && !sheet && threads[0] ? `Thread: ${chipQuote(threads[0].anchor.quote)}` : undefined"
    :tabindex="pinned ? -1 : undefined"
    :style="sheet ? undefined : place"
    @pointerenter="emit('enter')"
    @pointerleave="emit('leave')"
  >
    <!-- A pinned card keeps its one section as it steps, and so focus on Previous or Next. -->
    <section v-for="t in threads" :key="pinned ? 'pinned' : t.clientId" class="thread-card-thread">
      <div class="thread-card-head">
        <!-- Another thread stepped to starts with its quote cut. -->
        <CardQuote :key="t.clientId" :quote="t.anchor.quote" />
        <div v-if="steps && step" class="thread-card-steps">
          <span class="muted" aria-live="polite">{{ step.at }} of {{ step.of }}</span>
          <Tip text="Previous">
            <button type="button" class="icon-button previous" aria-label="Previous" :aria-disabled="step.at <= 1 ? 'true' : undefined" @click="onStep(-1)">
              <Icon name="expand" />
            </button>
          </Tip>
          <Tip text="Next">
            <button type="button" class="icon-button" aria-label="Next" :aria-disabled="step.at >= step.of ? 'true' : undefined" @click="onStep(1)">
              <Icon name="expand" />
            </button>
          </Tip>
        </div>
        <!-- In the bottom sheet, the sheet is the dialog and holds the close button. -->
        <Tip v-if="!sheet" :text="pinned ? 'Close thread' : 'Pin thread'">
          <button
            type="button"
            class="icon-button thread-card-pin"
            :aria-label="pinned ? 'Close thread' : 'Pin thread'"
            @click="pinned ? emit('close') : emit('pin', t.id, false)"
          >
            <Icon :name="pinned ? 'dismiss' : 'pin'" />
          </button>
        </Tip>
      </div>
      <ul class="thread-card-entries">
        <template v-for="e in t.entries" :key="e.id">
          <li v-if="e.kind === 'reply'" class="thread-card-entry thread-card-agent" :data-reply-id="e.id">
            <span class="tag thread-agent">Agent</span>
            <time class="muted">{{ shortTime(e.madeMs) }}</time>
            <Markdown class="thread-reply-text" :text="e.text" />
          </li>
          <li v-else class="thread-card-entry">
            <span v-if="t.byPerson" class="thread-card-who">You</span>
            <span v-else class="tag thread-agent">Agent</span>
            <span v-if="e.kind === 'comment' && t.ask" class="tag ask">Ask</span>
            <time v-if="finite(e)" class="muted" :title="shortTime(e.madeMs)">{{ shortTime(e.madeMs) }}</time>
            <!-- On the line that is there already, where the time gives it room: a new version arriving grows no open card. -->
            <span v-if="e.kind === 'comment' && shown !== undefined && t.version !== shown" class="muted thread-card-made">
              Made on version {{ t.version }}
            </span>
            <span v-if="showsState(e) && e.state" class="muted thread-card-state">{{ stateWord(e.state) }}</span>
            <button
              v-if="e.state?.kind === 'not_sent'"
              type="button"
              class="thread-card-dismiss"
              @click="e.state.kind === 'not_sent' && dismiss(e.state.clientId)"
            >
              Dismiss
            </button>
            <p class="thread-card-text">{{ e.text }}</p>
          </li>
        </template>
      </ul>
      <div class="thread-card-foot">
        <!-- A comment not stored yet already says its state on its own line. -->
        <span v-if="!t.hasReply && !(pinned && replying) && !t.entries.some(showsState)" class="muted thread-card-state">{{ stateWord(t.state) }}</span>
        <template v-if="takesReply(t)">
          <CommentBox
            v-if="pinned && replying"
            :key="t.clientId"
            v-model="replyText"
            quote=""
            label="Reply"
            :sheet="true"
            :autofocus="replyFocus"
            @send="sendReply"
            @cancel="cancelReply"
          />
          <button v-else type="button" class="thread-card-reply" @click="onReply(t)">Reply</button>
        </template>
      </div>
    </section>
  </div>
</template>
