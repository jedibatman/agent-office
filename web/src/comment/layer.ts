// Measuring a comment's text for the comment layer (add-comment-popover D17,
// D18, D7). Rings, markers and the hover test work from the line boxes of a
// comment's range. `Range.getClientRects()` over a whole range is too coarse:
// a range that wholly holds an element (a chart host, a code view's line
// numbers, a paragraph) gives that element's whole box, and one ending at
// offset 0 of the next block adds an empty box there. So each text node the
// anchor walker counts is measured on its own, and its boxes are clipped to
// the box that scrolls it (a code view scrolled sideways).

import { type PartText, textNodes } from './anchor'
import type { CommentThread } from './threads'

/** A comment drawn on its words: their range, and the text they are in. */
export interface Painted {
  thread: CommentThread
  range: Range
  text: PartText
}

export interface Box {
  left: number
  top: number
  width: number
  height: number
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
 * Per text node of `nodes`, the node's part of the range (a
 * StaticRange made live first), zero-width rects dropped, merged per line,
 * relative to `origin`, each clipped to the node's nearest scrolling ancestor
 * inside `root` (D17). `nodes` is the text the range is in, all of
 * `textNodes(root)` unless given, and `scrollers` a scroller cache for that
 * root: a caller measuring many comments passes both, read once.
 * Only the nodes from the range's start to its end are measured or have
 * their ancestors' styles read.
 */
export function lineBoxes(
  root: ShadowRoot | HTMLElement,
  range: AbstractRange,
  origin: DOMRect,
  nodes: readonly Text[] = textNodes(root),
  scrollers: Scrollers = new Map(),
): Lines {
  const doc = root.ownerDocument
  const live = liveRange(doc, range)
  const rects: Box[] = []
  /** The last rect measured, as drawn and after clipping. */
  let last: { raw: Box; kept?: Box } | undefined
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
  const boxes = mergeLines(rects).map((b) => ({ ...b, left: b.left - origin.left, top: b.top - origin.top }))
  if (!last?.kept) return { boxes }
  const right = last.raw.left + last.raw.width
  // Clipped short of its end: the end is scrolled out of its view.
  if (last.kept.left + last.kept.width < right - 0.5) return { boxes }
  return { boxes, end: { x: right - origin.left, y: last.raw.top - origin.top, height: last.raw.height } }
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
 * starts past `maxX`, and one whose clear slot to the right would pass it
 * moves left from its place instead, so markers kept inside a layer never
 * stack at its edge.
 */
export function spreadMarkers(
  ends: readonly { id: string; x: number; y: number }[],
  width: number,
  maxX = Number.POSITIVE_INFINITY,
): Map<string, { x: number; y: number }> {
  const near = Math.max(MARKER_NEAR, width)
  const placed: { x: number; y: number }[] = []
  const out = new Map<string, { x: number; y: number }>()
  const clash = (x: number, y: number) => placed.find((p) => Math.abs(p.x - x) < near && Math.abs(p.y - y) < near)
  for (const end of ends) {
    const start = Math.min(end.x, maxX)
    let x = start
    for (let hit = clash(x, end.y); hit && x <= maxX; hit = clash(x, end.y)) x = hit.x + near
    if (x > maxX) {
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
