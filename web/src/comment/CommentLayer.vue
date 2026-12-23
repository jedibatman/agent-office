<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, shallowRef, watch } from 'vue'
import { chipQuote } from '../answer/threads'
import Icon from '../icons/Icon.vue'
import ItemMarker from './ItemMarker.vue'
import { type Box, type ItemMark, type Lines, type Painted, type Scrollers, type Spot, hitTest, lineBoxes, placeItemMarker, spreadMarkers } from './layer'
import type { Root } from './roots'
import { TOOLS } from './roving'
import { type CommentThread, stateWord } from './threads'

// The comment layer (add-comment-popover D7, D17; add-comments-everywhere
// D15): a box laid over the page's article from a zero-height anchor after
// the form or the report, never in a report's shadow root, so the report's
// DOM and text are untouched. It draws a ring around each line box of the
// hovered and pinned comments, and a marker at the end of every painted
// comment: a clock while it awaits the agent, a dot for an unseen reply, or
// (idle) nothing until it is focused or its highlight has the pointer. The
// markers are the highlights' keyboard handles, in page order, after the
// form's or the report's own content in the tab order. A marker is named by its quote
// and state, adding "new reply" for a reply you haven't seen, says whether
// its thread is pinned (`aria-expanded`), names the card showing its thread
// (`aria-controls`), and is described by the hover card while that shows it
// (D29).
//
// An item whose comments have no highlight has one marker for them all
// (`ItemMarker.vue`; add-comments-everywhere D18), left of its icons: on its
// top edge, or, in an item with no head, in the room kept beside them. app.css
// says which, next to where it puts the icons. It gives way to the highlights'
// markers, comes before those of the item's words in the tab order, and isn't
// drawn while the item isn't.
//
// It places again when the comments are painted again, and, once per
// animation frame, when a report is charted (the view calls `place`), when
// the article or a report changes size, when a fold opens or a view's control
// is clicked, when a view inside scrolls, and when fonts load, the first time
// or later. It never scrolls or moves focus.

const props = defineProps<{
  /** The page's article, once drawn: the layer covers it. */
  frameHost: HTMLElement | undefined
  /** What comments can be made in: the article, and a report's body. */
  roots: readonly Root[]
  /** The comments painted on the version shown, in page order. */
  painted: readonly Painted[]
  /** The items with a marker of their own, in page order. */
  marks: readonly ItemMark[]
  /** The threads under the pointer, in page order. */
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
  /** A marker took focus: the threads it stands for. */
  focusMarker: [ids: string[]]
  blurMarker: []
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
/** An item marker's width once it shows a number; app.css draws it so. */
const COUNTED = 30

/**
 * The article's edges, from the anchor the layer is placed from. Left and
 * right are both held, not a width, so the layer narrows with the article at
 * once: a width measured before would widen a page made narrow.
 */
const frame = shallowRef<{ left: number; right: number; top: number; height: number }>()
/** Each root's box, relative to the article: a comment's marker stays inside its own root's. */
const bounds = shallowRef<ReadonlyMap<Root, Box>>(new Map())
const anchor = shallowRef<HTMLElement>()
/**
 * Each painted thread's line boxes, relative to the article, by client id: a
 * comment keeps its boxes, and so its marker's place, when the stored comment
 * replaces the sent one.
 */
const lines = shallowRef<ReadonlyMap<string, Lines>>(new Map())

/** Where the icons of each painted comment's item start, by client id, for a marker on their line: none is pushed onto them. */
const limits = shallowRef<ReadonlyMap<string, number>>(new Map())
/** Where each item's marker may stand, relative to the article, by the item's key; none for an item that isn't drawn. */
const spots = shallowRef<ReadonlyMap<string, Spot>>(new Map())

const px = (n: number) => `${n}px`

function sameLines(a: ReadonlyMap<string, Lines>, b: ReadonlyMap<string, Lines>): boolean {
  if (a.size !== b.size) return false
  for (const [id, l] of a) {
    const o = b.get(id)
    if (!o || JSON.stringify(o) !== JSON.stringify(l)) return false
  }
  return true
}

/** The icons of the item an element is in, or is. */
const toolsBox = (el: Element | null | undefined) => el?.closest('[data-ao-item]')?.querySelector(TOOLS)?.getBoundingClientRect()

/** Where the markers of the drawn items may stand, from their icons and app.css's `--comment-marker-top`. */
function measureSpots(origin: DOMRect): Map<string, Spot> {
  const out = new Map<string, Spot>()
  for (const { key, element } of props.marks) {
    const item = element.getBoundingClientRect()
    if (element.getClientRects().length === 0) continue
    const tools = toolsBox(element)
    const right = (tools?.left ?? item.right) - origin.left
    const top = Number.parseFloat(getComputedStyle(element).getPropertyValue('--comment-marker-top'))
    out.set(
      key,
      Number.isNaN(top) && tools
        ? { right, beside: { top: tools.top - origin.top, bottom: tools.bottom - origin.top } }
        : { right, top: item.top - origin.top + (Number.isNaN(top) ? 0 : top), left: item.left - origin.left },
    )
  }
  return out
}

/** Measures every painted comment, and every item with a marker, now. */
function measure(): void {
  const host = props.frameHost
  if (!host || !anchor.value) {
    frame.value = undefined
    lines.value = new Map()
    spots.value = new Map()
    return
  }
  const origin = host.getBoundingClientRect()
  const from = anchor.value.getBoundingClientRect()
  const box = { left: origin.left - from.left, right: from.right - origin.right, top: origin.top - from.top, height: origin.height }
  if (JSON.stringify(box) !== JSON.stringify(frame.value)) frame.value = box
  bounds.value = new Map(
    props.roots.map((root) => {
      const r = root.host.getBoundingClientRect()
      return [root, { left: r.left - origin.left, top: r.top - origin.top, width: r.width, height: r.height }] as const
    }),
  )
  // One scroller cache serves every comment: no element is in two roots.
  const scrollers: Scrollers = new Map()
  const next = new Map(
    props.painted.map((p) => [p.thread.clientId, lineBoxes(p.text.root.node, p.range, origin, p.text.nodes, scrollers)] as const),
  )
  if (!sameLines(next, lines.value)) lines.value = next
  limits.value = new Map(
    props.painted.flatMap((p) => {
      const end = next.get(p.thread.clientId)?.end
      const tools = end && p.text.key !== undefined ? toolsBox(p.text.nodes[0]?.parentElement) : undefined
      const onLine = end && tools && end.y - RAISE + MARKER > tools.top - origin.top && end.y - RAISE < tools.bottom - origin.top
      return onLine ? [[p.thread.clientId, tools.left - origin.left - MARKER] as const] : []
    }),
  )
  spots.value = measureSpots(origin)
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
 * The painted threads under a point in client coordinates, in page order.
 * It tests the line boxes last placed, which are placed again on every
 * change that moves the text in the article (see above); the article's own
 * box is read now, so a scrolled page is allowed for.
 */
function hitAt(clientX: number, clientY: number): string[] {
  const origin = props.frameHost?.getBoundingClientRect()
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

/** What a marker shows for its threads: a reply you haven't seen, else one that awaits the agent. */
const markOf = (threads: readonly CommentThread[]): Mark =>
  threads.some((t) => props.unseen.has(t.id)) ? 'unseen' : threads.some((t) => t.awaiting) ? 'awaiting' : 'idle'

const previewed = (id: string) => props.previewCard !== undefined && (props.previewing?.includes(id) ?? false)

const markers = computed(() => {
  const none: Box = { left: 0, top: 0, width: 0, height: 0 }
  const boxOf = (p: Painted) => bounds.value.get(p.text.root) ?? none
  // Spread inside each root, so the clamp below never puts two markers on one place.
  const at = new Map<string, { x: number; y: number }>()
  for (const root of props.roots) {
    const box = bounds.value.get(root) ?? none
    const ends = props.painted.flatMap((p) => {
      const end = p.text.root === root ? lines.value.get(p.thread.clientId)?.end : undefined
      return end ? [{ id: p.thread.id, x: end.x, y: end.y, limit: limits.value.get(p.thread.clientId) }] : []
    })
    for (const [id, place] of spreadMarkers(ends, MARKER, box.left + box.width - MARKER)) at.set(id, place)
  }
  return props.painted.map((p) => {
    const { thread } = p
    const box = boxOf(p)
    const end = at.get(thread.id)
    const mark = markOf([thread])
    return {
      thread,
      mark,
      // Kept whole inside its root, and so inside the layer, which clips: a marker cut off at the
      // right edge or above the first line would still take focus.
      at: end && {
        x: Math.max(box.left, Math.min(end.x, box.left + box.width - MARKER)),
        y: Math.max(box.top, end.y - RAISE),
      },
      lit: props.hovered.includes(thread.id) || props.pinned === thread.id,
      // A reply you haven't seen is said in words too, not only drawn as the dot (D29).
      name: `Comment: ${chipQuote(thread.anchor.quote)}, ${stateWord(thread.state)}${mark === 'unseen' ? ', new reply' : ''}`,
      expanded: props.pinned === thread.id,
      controls: props.pinned === thread.id ? props.pinnedCard : previewed(thread.id) ? props.previewCard : undefined,
      describedBy: previewed(thread.id) ? props.previewCard : undefined,
    }
  })
})

/** Each item's marker, placed clear of the highlights' and of those before it. */
const itemMarkers = computed(() => {
  const taken = markers.value.flatMap(({ at }) => (at ? [{ left: at.x, top: at.y, width: MARKER, height: MARKER }] : []))
  const across = frame.value ? (props.frameHost?.clientWidth ?? 0) : 0
  return props.marks.map((of) => {
    const spot = spots.value.get(of.key)
    const width = of.threads.length > 1 ? COUNTED : MARKER
    const free = spot && placeItemMarker(spot, width, MARKER, taken)
    // Whole inside the layer, which clips.
    const at = free && { x: Math.max(0, Math.min(free.x, across - width)), y: Math.max(0, free.y) }
    if (at) taken.push({ left: at.x, top: at.y, width, height: MARKER })
    const open = of.threads.find((t) => t.id === props.pinned)
    const shown = of.threads.some((t) => previewed(t.id))
    return {
      of,
      at,
      width,
      mark: markOf(of.threads),
      expanded: open !== undefined,
      controls: open ? props.pinnedCard : shown ? props.previewCard : undefined,
      describedBy: shown ? props.previewCard : undefined,
      /** What a press pins, or closes if it is open. */
      press: (open ?? of.threads[0])?.id,
    }
  })
})

/** Every marker in the order of the page: an item's before those on its words. */
const drawn = computed(() => {
  const items = itemMarkers.value.map((item) => ({ item, words: undefined }))
  const upTo = (i: number) => items.filter(({ item }) => item.of.after === i)
  return [...markers.value.flatMap((words, i) => [...upTo(i), { item: undefined, words }]), ...upTo(markers.value.length)]
})

/** The box of the item marker that stands for a thread, measured now, in client coordinates; undefined where none is drawn. */
function itemMarkerBox(id: string): DOMRect | undefined {
  const origin = props.frameHost?.getBoundingClientRect()
  if (!origin || !props.marks.some((m) => m.threads.some((t) => t.id === id))) return undefined
  measure()
  const found = itemMarkers.value.find((m) => m.of.threads.some((t) => t.id === id))
  return found?.at && new DOMRect(found.at.x + origin.left, found.at.y + origin.top, found.width, MARKER)
}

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

/** Places again when a root's layout changes under the layer. */
function onRootEvent(e: Event): void {
  const target = e.composedPath()[0]
  // The comment surface's own cards open and scroll in the article too, and move no text.
  if (target instanceof Element && target.closest('.comment-surface')) return
  if (e.type !== 'click') return place()
  if (target instanceof Element && target.closest('[data-ao-ui]')) place()
}

const ROOT_EVENTS = ['ao-unfold', 'toggle', 'scroll', 'click'] as const
let resizes: ResizeObserver | undefined
let listening: readonly Root[] = []

/** Hears each root's own events and size, and no longer those of a root that has gone. */
function listen(roots: readonly Root[]): void {
  for (const root of listening) {
    if (roots.includes(root)) continue
    for (const type of ROOT_EVENTS) root.node.removeEventListener(type, onRootEvent, true)
    resizes?.unobserve(root.host)
  }
  for (const root of roots) {
    if (listening.includes(root)) continue
    for (const type of ROOT_EVENTS) root.node.addEventListener(type, onRootEvent, true)
    resizes?.observe(root.host)
  }
  listening = roots
}

let disposed = false
onMounted(() => {
  resizes = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(() => place())
  listen(props.roots)
  // Mounted with the first comment: placed before it is drawn, as any later one is.
  measure()
  void document.fonts?.ready.then(() => {
    if (!disposed) place()
  })
  // A font that loads later (a weight first used after the page drew) rewraps the text too.
  document.fonts?.addEventListener('loadingdone', place)
})

watch(
  () => props.roots,
  (roots) => {
    listen(roots)
    place()
  },
)
// New comments are measured at once, before they are drawn, so a marker never shows a frame without its place.
watch([() => props.painted, () => props.marks], measure)

onBeforeUnmount(() => {
  disposed = true
  document.fonts?.removeEventListener('loadingdone', place)
  if (frameId !== 0) cancelAnimationFrame(frameId)
  resizes?.disconnect()
  listen([])
})

defineExpose({ place, hitAt, itemMarkerBox })
</script>

<template>
  <div ref="anchor" class="comment-anchor">
    <div
      v-if="frame"
      class="comment-layer"
      :style="{ left: px(frame.left), right: px(frame.right), top: px(frame.top), height: px(frame.height) }"
    >
      <div
        v-for="ring in rings"
        :key="ring.key"
        class="comment-ring"
        aria-hidden="true"
        :data-thread="ring.id"
        :style="{ left: px(ring.box.left), top: px(ring.box.top), width: px(ring.box.width), height: px(ring.box.height) }"
      ></div>
      <template v-for="{ item, words: m } in drawn" :key="item ? `item:${item.of.key}` : m?.thread.clientId">
        <ItemMarker
          v-if="item"
          :of="item.of"
          :mark="item.mark"
          :at="item.at"
          :aria-expanded="item.expanded ? 'true' : 'false'"
          :aria-controls="item.controls"
          :aria-describedby="item.describedBy"
          @focus="emit('focusMarker', item.of.threads.map((t) => t.id))"
          @blur="emit('blurMarker')"
          @keydown="onMarkerKey"
          @pointerdown="onMarkerPress"
          @click="item.press && onMarkerClick(item.press, $event)"
        />
        <!-- Keyed by client id: a comment's marker stays the same element when the stored comment replaces the sent one. -->
        <button
          v-else-if="m"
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
          @focus="emit('focusMarker', [m.thread.id])"
          @blur="emit('blurMarker')"
          @keydown="onMarkerKey"
          @pointerdown="onMarkerPress"
          @pointerleave="emit('leaveMarker', $event)"
          @click="onMarkerClick(m.thread.id, $event)"
        >
          <span v-if="m.mark === 'unseen'" class="comment-dot"></span>
          <Icon v-else-if="m.mark === 'awaiting'" name="awaiting-reply" />
          <Icon v-else name="comment-idle" />
        </button>
      </template>
    </div>
  </div>
</template>
