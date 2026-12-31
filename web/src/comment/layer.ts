// Measuring a comment's text for the comment layer (add-comment-popover D17,
// D18, D7). Rings, markers and the hover test work from the line boxes of a
// comment's range. `Range.getClientRects()` over a whole range is too coarse:
// a range that wholly holds an element (a chart host, a code view's line
// numbers, a paragraph) gives that element's whole box, and one ending at
// offset 0 of the next block adds an empty box there. So each text node the
// anchor walker counts is measured on its own, and its boxes are clipped to
// the box that scrolls it (a code view scrolled sideways).

import { type PartText, textNodes } from './anchor'
import { topInset } from '../top/inset'
import type { Shown } from './rendered'
import type { CommentThread } from './threads'

/**
 * A comment drawn on its words: their range, the text they are in, and where
 * they are shown, which in a file shown Rendered is on other words than the
 * range's (add-rendered-diff D7).
 */
export interface Painted extends Shown {
  thread: CommentThread
  range: Range
  text: PartText
}

/** An item whose comments have no highlight, being on the whole of it or Outdated: one marker stands for them (add-comments-everywhere D18). */
export interface ItemMark {
  /** The item's key, its name, and its element. */
  key: string
  name: string
  element: Element
  /** In the Comments index's order. */
  threads: readonly CommentThread[]
  /** Every one of them is Outdated. */
  outdated: boolean
  /** How many painted comments come before the item on the page. */
  after: number
}

export interface Box {
  left: number
  top: number
  width: number
  height: number
}

/** Where a pinned card was put, to put it there again if it is mounted anew. */
export interface Placement {
  /** Its style. */
  style: Record<string, string>
  /** The page edge it was placed at: its bottom one when held by that. */
  edge: number
  held: boolean
  /** The window's size then, and how far it has been scrolled at that size. */
  width: number
  height: number
  scroll: number
}

/** The least space between a card or the compose box and the window's edge. */
export const MARGIN = 8

/** Where an open card or compose box stood when the page changed under it: its top on the page, its height, and the scroll then. */
export interface Stood {
  top: number
  height: number
  scroll: number
}

/** Where one goes: its top on the page, or against the window's edge it would have gone past. */
export type Carried = { top: number; edge?: undefined } | { edge: 'head' | 'foot' }

/**
 * Where a card or the compose box goes when what it is on has moved `by` on
 * the page (keep-threads-beside-their-words D1, D2): as far as that. One that
 * was in the window and is somewhere else in it now stays whole inside it, so
 * it stops at the edge; one scrolled away, or as much in sight as before, is
 * left where that takes it. The window starts below the pinned top bar
 * (reload-after-update D2).
 */
export function carriedTo(was: Stood, by: number, now: { scroll: number; window: number }): Carried {
  const top = was.top + by
  const away = was.top + was.height <= was.scroll + topInset() || was.top >= was.scroll + now.window
  const still = Math.abs(top - now.scroll - (was.top - was.scroll)) < 1
  if (away || still) return { top }
  if (top < now.scroll + topInset() + MARGIN) return { edge: 'head' }
  if (top + was.height > now.scroll + now.window - MARGIN) return { edge: 'foot' }
  return { top }
}

export interface Lines {
  boxes: Box[]
  /** The last box's end; undefined when it is clipped away or there are no boxes. */
  end?: { x: number; y: number; height: number }
}

/** Below this distance (px), two markers would touch: the later one moves right (D7). */
const MARKER_NEAR = 12

const asBox = (r: { left: number; top: number; width: number; height: number }): Box => ({
  left: r.left,
  top: r.top,
  width: r.width,
  height: r.height,
})

/** The part of `box` inside `to`, or undefined when nothing is. */
export function clipBox(box: Box, to: Box): Box | undefined {
  const left = Math.max(box.left, to.left)
  const top = Math.max(box.top, to.top)
  const right = Math.min(box.left + box.width, to.left + to.width)
  const bottom = Math.min(box.top + box.height, to.top + to.height)
  return right > left && bottom > top ? { left, top, width: right - left, height: bottom - top } : undefined
}

/** How far two boxes overlap vertically. */
function overlap(a: Box, b: Box): number {
  return Math.min(a.top + a.height, b.top + b.height) - Math.max(a.top, b.top)
}

/** Merges rects on one line (vertical overlap over half the smaller height) into one box. */
export function mergeLines(rects: readonly Box[]): Box[] {
  const out: Box[] = []
  for (const r of rects) {
    const i = out.findIndex((b) => overlap(b, r) > Math.min(b.height, r.height) / 2)
    const b = out[i]
    if (!b) {
      out.push({ ...r })
      continue
    }
    const left = Math.min(b.left, r.left)
    const top = Math.min(b.top, r.top)
    out[i] = {
      left,
      top,
      width: Math.max(b.left + b.width, r.left + r.width) - left,
      height: Math.max(b.top + b.height, r.top + r.height) - top,
    }
  }
  return out
}

/** A live range over the same points: a `StaticRange` has no `getClientRects`. */
function liveRange(doc: Document, range: AbstractRange): Range {
  if (range instanceof Range) return range
  const live = doc.createRange()
  live.setStart(range.startContainer, range.startOffset)
  live.setEnd(range.endContainer, range.endOffset)
  return live
}

/** The scrolling ancestor found for each element so far: one cache can serve many comments. */
export type Scrollers = Map<Element, Element | null>

/** The nearest element between `node` and `root` that clips its overflow, if any. */
function scrollerOf(node: Node, root: Node, cache: Scrollers): Element | null {
  const seen: Element[] = []
  let found: Element | null = null
  for (let el = node.parentElement; el && el !== root; el = el.parentElement) {
    const known = cache.get(el)
    if (known !== undefined) {
      found = known
      break
    }
    seen.push(el)
    const style = getComputedStyle(el)
    if (style.overflowX !== 'visible' || style.overflowY !== 'visible') {
      found = el
      break
    }
  }
  for (const el of seen) cache.set(el, found)
  return found
}

/**
 * The index of the first of `nodes` (in document order) whose end is not
 * before the range's start: a binary search, so the nodes before the range
 * are never touched.
 */
function firstAt(nodes: readonly Text[], live: Range): number {
  let lo = 0
  let hi = nodes.length
  while (lo < hi) {
    const mid = (lo + hi) >> 1
    const node = nodes[mid] as Text
    if (live.comparePoint(node, node.length) < 0) lo = mid + 1
    else hi = mid
  }
  return lo
}

/**
 * Per text node of `nodes`, the node's part of the ranges (in document order;
 * a StaticRange made live first), zero-width rects dropped, merged per line,
 * relative to `origin`, each clipped to the node's nearest scrolling ancestor
 * inside `root` (D17). `nodes` is the text the ranges are in, all of
 * `textNodes(root)` unless given, and `scrollers` a scroller cache for that
 * root: a caller measuring many comments passes both, read once.
 * Only the nodes from a range's start to its end are measured or have
 * their ancestors' styles read.
 */
export function lineBoxes(
  root: ShadowRoot | HTMLElement,
  ranges: readonly AbstractRange[],
  origin: DOMRect,
  nodes: readonly Text[] = textNodes(root),
  scrollers: Scrollers = new Map(),
): Lines {
  const doc = root.ownerDocument
  const rects: Box[] = []
  /** The last rect measured, as drawn and after clipping. */
  let last: { raw: Box; kept?: Box } | undefined
  for (const range of ranges) {
    const live = liveRange(doc, range)
    for (let i = firstAt(nodes, live); i < nodes.length; i++) {
      const node = nodes[i] as Text
      // Past the range's end: so is every node after it.
      if (live.comparePoint(node, 0) > 0) break
      const part = doc.createRange()
      part.selectNodeContents(node)
      if (live.compareBoundaryPoints(Range.START_TO_START, part) > 0) part.setStart(live.startContainer, live.startOffset)
      if (live.compareBoundaryPoints(Range.END_TO_END, part) < 0) part.setEnd(live.endContainer, live.endOffset)
      if (part.collapsed) continue
      const scroller = scrollerOf(node, root, scrollers)
      const clip = scroller ? asBox(scroller.getBoundingClientRect()) : undefined
      for (const r of Array.from(part.getClientRects())) {
        if (r.width <= 0 || r.height <= 0) continue
        const raw = asBox(r)
        const kept = clip ? clipBox(raw, clip) : raw
        last = { raw, kept }
        if (kept) rects.push(kept)
      }
    }
  }
  const boxes = mergeLines(rects).map((b) => ({ ...b, left: b.left - origin.left, top: b.top - origin.top }))
  if (!last?.kept) return { boxes }
  const right = last.raw.left + last.raw.width
  // Clipped short of its end: the end is scrolled out of its view.
  if (last.kept.left + last.kept.width < right - 0.5) return { boxes }
  return { boxes, end: { x: right - origin.left, y: last.raw.top - origin.top, height: last.raw.height } }
}

/**
 * The line boxes of a painted comment's words. None once its words in a file
 * shown Rendered are gone, as when the diff is shown again, until it is
 * painted anew.
 */
export function boxesOf(p: Painted, origin: DOMRect, scrollers: Scrollers): Lines {
  if (p.rendered && p.nodes.some((node) => !node.isConnected)) return { boxes: [] }
  return lineBoxes(p.text.root.node, p.ranges, origin, p.nodes, scrollers)
}

/** Every range under the point, in the order given (document order), with `slop` px (default 2). */
export function hitTest(x: number, y: number, ranges: readonly { id: string; boxes: readonly Box[] }[], slop = 2): string[] {
  const under = (b: Box) => x >= b.left - slop && x <= b.left + b.width + slop && y >= b.top - slop && y <= b.top + b.height + slop
  return ranges.filter((r) => r.boxes.some(under)).map((r) => r.id)
}

/**
 * Marker places, set side by side when within 12 px (D7): in the order
 * given (document order), a marker that would sit near one already placed
 * moves right by a marker's width (at least 12 px) until it is clear. None
 * starts past `maxX`, and one whose clear slot to the right would pass it, or
 * its own `limit` (its item's icon), moves left from its place instead, so
 * markers kept inside a layer never stack at its edge.
 */
export function spreadMarkers(
  ends: readonly { id: string; x: number; y: number; limit?: number }[],
  width: number,
  maxX = Number.POSITIVE_INFINITY,
): Map<string, { x: number; y: number }> {
  const near = Math.max(MARKER_NEAR, width)
  const placed: { x: number; y: number }[] = []
  const out = new Map<string, { x: number; y: number }>()
  const clash = (x: number, y: number) => placed.find((p) => Math.abs(p.x - x) < near && Math.abs(p.y - y) < near)
  for (const end of ends) {
    const start = Math.min(end.x, maxX)
    const most = Math.min(maxX, Math.max(start, end.limit ?? maxX))
    let x = start
    for (let hit = clash(x, end.y); hit && x <= most; hit = clash(x, end.y)) x = hit.x + near
    if (x > most) {
      // Each step lands left of the marker it clears, so this ends.
      x = start
      for (let hit = clash(x, end.y); hit; hit = clash(x, end.y)) x = hit.x - near
    }
    const at = { x, y: end.y }
    placed.push(at)
    out.set(end.id, at)
  }
  return out
}

/** Where an item's marker may stand: left of its icon, from `right`. */
export type Spot =
  /** On the item's top edge: `top` is the marker's own. It gives way to the left, as far as `left`. */
  | { right: number; top: number; left: number }
  /** In the room kept beside the icon, whose box this is, in an item with no head: it gives way up or down there. */
  | { right: number; beside: { top: number; bottom: number } }

/** How far two markers may lie over each other and both still be easy to hit. */
const MARKER_LAP = 2

/**
 * An item marker's place: at its spot, clear of the markers already placed
 * (`taken`), which never move for it. With no clear place beside the icons it
 * keeps to the middle: the room is wider than a marker at a line's end, so
 * part of it still shows.
 */
export function placeItemMarker(spot: Spot, width: number, height: number, taken: readonly Box[]): { x: number; y: number } {
  const hits = (x: number, y: number) =>
    taken.find(
      (t) =>
        Math.min(x + width, t.left + t.width) - Math.max(x, t.left) > MARKER_LAP &&
        Math.min(y + height, t.top + t.height) - Math.max(y, t.top) > MARKER_LAP,
    )
  const x = spot.right - width
  if ('beside' in spot) {
    const { top, bottom } = spot.beside
    const middle = (top + bottom - height) / 2
    return { x, y: [middle, bottom - height, top].find((y) => !hits(x, y)) ?? middle }
  }
  let at = x
  // Each step lands left of the marker it clears, so this ends.
  for (let hit = hits(at, spot.top); hit; hit = hits(at, spot.top)) at = hit.left - width
  return { x: at < spot.left ? x : at, y: spot.top }
}
