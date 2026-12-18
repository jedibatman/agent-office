<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, shallowRef, watch } from 'vue'
import { chipQuote } from '../answer/threads'
import Icon from '../icons/Icon.vue'
import { textNodes } from './anchor'
import { type CommentThread, stateWord } from './comments'
import { type Box, type Lines, type Scrollers, hitTest, lineBoxes, spreadMarkers } from './layer'

// The comment layer (add-comment-popover D7, D17): a box laid over the
// report's host from a zero-height anchor just after it, beside its shadow
// root, never in it, so the report's DOM
// and text are untouched. It draws a ring around each line box of the
// hovered and pinned comments, and a marker at the end of every painted
// comment: a clock while it awaits the agent, a dot for an unseen reply, or
// (idle) nothing until it is focused or its highlight has the pointer. The
// markers are the highlights' keyboard handles, in document order, after
// the report's own content in the tab order. A marker is named by its quote
// and state, adding "new reply" for a reply you haven't seen, says whether
// its thread is pinned (`aria-expanded`), names the card showing its thread
// (`aria-controls`), and is described by the hover card while that shows it
// (D29).
//
// It places again, once per animation frame, when the report is filled,
// recoloured or charted (the view calls `place`), when the host changes
// size, when a fold opens or a view's control is clicked, when a view
// inside scrolls, and when fonts load, the first time or later. It never
// scrolls or moves focus.

const props = defineProps<{
  root: ShadowRoot | undefined
  host: HTMLElement | undefined
  /** The comments painted on the version shown, in document order, with their ranges. */
  painted: readonly { thread: CommentThread; range: Range }[]
  /** The threads under the pointer, in document order. */
  hovered: readonly string[]
  pinned?: string
  /** Threads with a reply you haven't seen. */
  unseen: ReadonlySet<string>
  /** The threads the hover card shows, and its element's id. */
  previewing?: readonly string[]
  previewCard?: string
  /** The pinned card's element id, while it is open. */
  pinnedCard?: string
}>()

/** `pin` says whether the marker was pressed from the keyboard (Enter or Space), which moves focus into the card. */
const emit = defineEmits<{
  focusMarker: [id: string]
  blurMarker: [id: string]
  pin: [id: string, keyboard: boolean]
  /** The pointer left a marker; the view decides whether its highlight is still hovered. */
  leaveMarker: [e: PointerEvent]
}>()

/** A marker's box, in px: a 12 px icon inside. */
const MARKER = 16
/**
 * How far a marker's top sits above its line box's top, like a footnote
 * mark: far enough that its box ends above the middle of a line of body text
 * (an 18 px line box), so a press on the middle of the next character goes
 * to the text even while the marker shows.
 */
const RAISE = 8

/** The host's box, relative to the anchor the layer is placed from. */
const frame = shallowRef<Box>()
const anchor = shallowRef<HTMLElement>()
/**
 * Each painted thread's line boxes, relative to the host, by client id: a
 * comment keeps its boxes, and so its marker's place, when the stored comment
 * replaces the sent one.
 */
const lines = shallowRef<ReadonlyMap<string, Lines>>(new Map())

const px = (n: number) => `${n}px`

function sameLines(a: ReadonlyMap<string, Lines>, b: ReadonlyMap<string, Lines>): boolean {
  if (a.size !== b.size) return false
  for (const [id, l] of a) {
    const o = b.get(id)
    if (!o || JSON.stringify(o) !== JSON.stringify(l)) return false
  }
  return true
}

/** Measures every painted comment now. */
function measure(): void {
  const { host, root } = props
  if (!host || !root || !anchor.value) {
    frame.value = undefined
    lines.value = new Map()
    return
  }
  const origin = host.getBoundingClientRect()
  const from = anchor.value.getBoundingClientRect()
  const box = { left: origin.left - from.left, top: origin.top - from.top, width: origin.width, height: origin.height }
  if (JSON.stringify(box) !== JSON.stringify(frame.value)) frame.value = box
  // One walk of the report's text and one scroller cache serve every comment.
  const nodes = textNodes(root)
  const scrollers: Scrollers = new Map()
  const next = new Map(props.painted.map((p) => [p.thread.clientId, lineBoxes(root, p.range, origin, nodes, scrollers)] as const))
  if (!sameLines(next, lines.value)) lines.value = next
}

let frameId = 0

/** Places the layer in the next animation frame; calls before then are one. */
function place(): void {
  if (frameId !== 0) return
  frameId = requestAnimationFrame(() => {
    frameId = 0
    measure()
  })
}

/**
 * The painted threads under a point in client coordinates, in document
 * order. It tests the line boxes last placed, which are placed again on
 * every change that moves the text in the host (see above); the host's own
 * box is read now, so a scrolled page is allowed for.
 */
function hitAt(clientX: number, clientY: number): string[] {
  const origin = props.host?.getBoundingClientRect()
  if (!origin) return []
  const ranges = props.painted.map((p) => ({ id: p.thread.id, boxes: lines.value.get(p.thread.clientId)?.boxes ?? [] }))
  return hitTest(clientX - origin.left, clientY - origin.top, ranges)
}

const rings = computed(() => {
  const ids = new Set(props.hovered)
  if (props.pinned !== undefined) ids.add(props.pinned)
  return props.painted
    .filter((p) => ids.has(p.thread.id))
    .flatMap(({ thread }) =>
      (lines.value.get(thread.clientId)?.boxes ?? []).map((box, i) => ({ key: `${thread.clientId}:${i}`, id: thread.id, box })),
    )
})

type Mark = 'awaiting' | 'unseen' | 'idle'

const previewed = (id: string) => props.previewCard !== undefined && (props.previewing?.includes(id) ?? false)

const markers = computed(() => {
  const ends: { id: string; x: number; y: number }[] = []
  for (const { thread } of props.painted) {
    const end = lines.value.get(thread.clientId)?.end
    if (end) ends.push({ id: thread.id, x: end.x, y: end.y })
  }
  const width = frame.value?.width ?? 0
  // Spread inside the layer, so the clamp below never puts two markers on one place.
  const at = spreadMarkers(ends, MARKER, width - MARKER)
  return props.painted.map(({ thread }) => {
    const end = at.get(thread.id)
    const mark: Mark = props.unseen.has(thread.id) ? 'unseen' : thread.awaiting ? 'awaiting' : 'idle'
    return {
      thread,
      mark,
      // Kept whole inside the layer, which clips: a marker cut off at the right edge or above the
      // first line would still take focus.
      at: end && { x: Math.max(0, Math.min(end.x, width - MARKER)), y: Math.max(0, end.y - RAISE) },
      lit: props.hovered.includes(thread.id) || props.pinned === thread.id,
      // A reply you haven't seen is said in words too, not only drawn as the dot (D29).
      name: `Comment: ${chipQuote(thread.anchor.quote)}, ${stateWord(thread.state)}${mark === 'unseen' ? ', new reply' : ''}`,
      expanded: props.pinned === thread.id,
      controls: props.pinned === thread.id ? props.pinnedCard : previewed(thread.id) ? props.previewCard : undefined,
      describedBy: previewed(thread.id) ? props.previewCard : undefined,
    }
  })
})

/**
 * Whether the marker's next click comes from Enter or Space on it: a screen
 * reader's click can carry `detail` 1, so the key is caught itself, and
 * `detail` 0 (a key press the browser turned into a click) still counts.
 * A pointer press clears it.
 */
let keyed = false

function onMarkerKey(e: KeyboardEvent): void {
  if (e.key === 'Enter' || e.key === ' ') keyed = true
}

function onMarkerPress(): void {
  keyed = false
}

function onMarkerClick(id: string, e: MouseEvent): void {
  const keyboard = keyed || e.detail === 0
  keyed = false
  emit('pin', id, keyboard)
}

/** Places again when the report's layout changes under the layer. */
function onRootEvent(e: Event): void {
  if (e.type !== 'click') return place()
  const target = e.composedPath()[0]
  if (target instanceof Element && target.closest('[data-ao-ui]')) place()
}

const ROOT_EVENTS = ['ao-unfold', 'toggle', 'scroll', 'click'] as const
let resizes: ResizeObserver | undefined
let listening: ShadowRoot | undefined

function listen(root: ShadowRoot | undefined): void {
  if (listening === root) return
  for (const type of ROOT_EVENTS) listening?.removeEventListener(type, onRootEvent, true)
  listening = root
  for (const type of ROOT_EVENTS) root?.addEventListener(type, onRootEvent, true)
}

let disposed = false
onMounted(() => {
  resizes = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(() => place())
  if (props.host) resizes?.observe(props.host)
  listen(props.root)
  void document.fonts?.ready.then(() => {
    if (!disposed) place()
  })
  // A font that loads later (a weight first used after the report drew) rewraps the text too.
  document.fonts?.addEventListener('loadingdone', place)
})

watch(
  () => props.host,
  (host, old) => {
    if (old) resizes?.unobserve(old)
    if (host) resizes?.observe(host)
    place()
  },
)
watch(() => props.root, listen)
// New comments are measured at once, before they are drawn, so a marker never shows a frame without its place.
watch(() => props.painted, measure)

onBeforeUnmount(() => {
  disposed = true
  document.fonts?.removeEventListener('loadingdone', place)
  if (frameId !== 0) cancelAnimationFrame(frameId)
  resizes?.disconnect()
  listen(undefined)
})

defineExpose({ place, hitAt })
</script>

<template>
  <div ref="anchor" class="comment-anchor">
    <div
      v-if="frame"
      class="comment-layer"
      :style="{ left: px(frame.left), top: px(frame.top), width: px(frame.width), height: px(frame.height) }"
    >
      <div
        v-for="ring in rings"
        :key="ring.key"
        class="comment-ring"
        aria-hidden="true"
        :data-thread="ring.id"
        :style="{ left: px(ring.box.left), top: px(ring.box.top), width: px(ring.box.width), height: px(ring.box.height) }"
      ></div>
      <!-- Keyed by client id: a comment's marker stays the same element when the stored comment replaces the sent one. -->
      <button
        v-for="m in markers"
        :key="m.thread.clientId"
        type="button"
        class="comment-marker"
        :class="{ lit: m.lit }"
        :data-thread="m.thread.id"
        :data-mark="m.mark"
        :aria-label="m.name"
        :aria-expanded="m.expanded ? 'true' : 'false'"
        :aria-controls="m.controls"
        :aria-describedby="m.describedBy"
        :hidden="!m.at"
        :style="m.at ? { left: px(m.at.x), top: px(m.at.y) } : undefined"
        @focus="emit('focusMarker', m.thread.id)"
        @blur="emit('blurMarker', m.thread.id)"
        @keydown="onMarkerKey"
        @pointerdown="onMarkerPress"
        @pointerleave="emit('leaveMarker', $event)"
        @click="onMarkerClick(m.thread.id, $event)"
      >
        <span v-if="m.mark === 'unseen'" class="comment-dot"></span>
        <Icon v-else-if="m.mark === 'awaiting'" name="awaiting-reply" />
        <Icon v-else name="comment-idle" />
      </button>
    </div>
  </div>
</template>
