import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { pinForTest } from '../top/pinForTest'
import { type Box, carriedTo, clipBox, hitTest, lineBoxes, mergeLines, placeItemMarker, spreadMarkers } from './layer'

// jsdom lays nothing out, so `Range.getClientRects` is stubbed: each text
// node sits on one line at a place the test gives, 8 px per character and
// 20 px tall, and a part of it gives the rect of its characters. A collapsed
// part gives a zero-width rect, as Chromium does for a range ending at
// offset 0 of a node. Each test also records which text nodes were measured.

const CHAR = 8
const LINE = 20
const ORIGIN = { left: 100, top: 50 } as DOMRect

/** Where each text node's first character sits, in client coordinates. */
let places: Map<Node, { left: number; top: number }>
/** The text nodes measured, in order. */
let measured: Node[]
let saved: PropertyDescriptor | undefined

beforeEach(() => {
  places = new Map()
  measured = []
  saved = Object.getOwnPropertyDescriptor(Range.prototype, 'getClientRects')
  Object.defineProperty(Range.prototype, 'getClientRects', {
    configurable: true,
    value(this: Range) {
      const node = this.startContainer
      if (node !== this.endContainer || node.nodeType !== Node.TEXT_NODE) throw new Error('measured more than one text node')
      measured.push(node)
      const at = places.get(node)
      if (!at) return []
      const left = at.left + this.startOffset * CHAR
      // White space between blocks draws nothing: a zero-width rect, as Chromium gives.
      const width = (node as Text).data.trim() === '' ? 0 : (this.endOffset - this.startOffset) * CHAR
      return [{ left, top: at.top, width, height: LINE, right: left + width, bottom: at.top + LINE }]
    },
  })
})

afterEach(() => {
  if (saved) Object.defineProperty(Range.prototype, 'getClientRects', saved)
  else delete (Range.prototype as { getClientRects?: unknown }).getClientRects
  document.body.replaceChildren()
})

function el(tag: string, attrs: Record<string, string>, ...children: (Node | string)[]): HTMLElement {
  const e = document.createElement(tag)
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v)
  e.append(...children)
  return e
}

function shadow(...children: Node[]): ShadowRoot {
  const host = document.createElement('div')
  document.body.append(host)
  const root = host.attachShadow({ mode: 'open' })
  root.append(...children)
  return root
}

/** Places a node's text at `left`, `top` (client coordinates) and returns it. */
function at(node: Node | null | undefined, left: number, top: number): Text {
  if (!node || node.nodeType !== Node.TEXT_NODE) throw new Error('not a text node')
  places.set(node, { left, top })
  return node as Text
}

function range(startNode: Node, startOffset: number, endNode: Node, endOffset: number): Range {
  const r = document.createRange()
  r.setStart(startNode, startOffset)
  r.setEnd(endNode, endOffset)
  return r
}

const box = (left: number, top: number, width: number, height = LINE): Box => ({ left, top, width, height })

describe('comment layer', () => {
  it('merge_lines_joins_rects_on_one_line', () => {
    // Rects of one line, split by inline elements, are one box; a rect half a line lower is another.
    expect(mergeLines([box(0, 0, 32), box(32, 1, 24, 18), box(56, 0, 48), box(0, 24, 40)])).toEqual([box(0, 0, 104), box(0, 24, 40)])
    expect(mergeLines([])).toEqual([])

    // "One " "two" " three" on one line, then "Next line." below, relative to the origin.
    const em = el('em', {}, 'two')
    const p1 = el('p', {}, 'One ', em, ' three')
    const p2 = el('p', {}, 'Next line.')
    const root = shadow(p1, p2)
    at(p1.firstChild, 120, 60)
    at(em.firstChild, 152, 60)
    at(p1.lastChild, 176, 60)
    at(p2.firstChild, 120, 84)
    const lines = lineBoxes(root, [range(p1.firstChild!, 1, p2.firstChild!, 4)], ORIGIN)
    expect(lines.boxes).toEqual([box(28, 10, 3 * CHAR + 3 * CHAR + 6 * CHAR), box(20, 34, 4 * CHAR)])
    expect(lines.end).toEqual({ x: 20 + 4 * CHAR, y: 34, height: LINE })
    expect(measured).toEqual([p1.firstChild, em.firstChild, p1.lastChild, p2.firstChild])
  })

  it('line_boxes_skip_a_chart_host', () => {
    const tick = el('span', {}, '0.5')
    const cell = el('td', {}, '42')
    const chart = el('div', { 'data-ao-chart': '' }, el('svg', {}, tick), el('table', {}, el('tr', {}, cell)))
    const before = el('p', {}, 'Before chart.')
    const after = el('p', {}, 'After chart.')
    const root = shadow(before, chart, after)
    at(before.firstChild, 124, 60)
    at(tick.firstChild, 124, 90)
    at(cell.firstChild, 124, 300)
    at(after.firstChild, 124, 400)
    const lines = lineBoxes(root, [range(before.firstChild!, 0, after.firstChild!, 5)], ORIGIN)
    // Only the paragraphs are measured: no box from the chart's text, and none the size of its host.
    expect(measured).toEqual([before.firstChild, after.firstChild])
    expect(lines.boxes).toEqual([box(24, 10, 13 * CHAR), box(24, 350, 5 * CHAR)])
    expect(lines.boxes.some((b) => b.height > LINE)).toBe(false)
  })

  it('line_boxes_skip_code_view_parts', () => {
    const title = el('span', { 'data-ao-ui': '' }, 'cache.ts')
    const copy = el('button', { 'data-ao-ui': '' }, 'Copy')
    const number = el('span', { 'data-ao-ui': '' }, '1')
    const code = el('span', {}, 'const a = 1')
    const view = el('div', {}, el('div', { 'data-ao-ui': '' }, title, copy), el('pre', {}, number, code))
    const intro = el('p', {}, 'Intro.')
    const root = shadow(intro, view)
    at(intro.firstChild, 124, 60)
    at(title.firstChild, 124, 90)
    at(copy.firstChild, 400, 90)
    at(number.firstChild, 124, 120)
    at(code.firstChild, 150, 120)
    const lines = lineBoxes(root, [range(intro.firstChild!, 0, code.firstChild!, 5)], ORIGIN)
    expect(measured).toEqual([intro.firstChild, code.firstChild])
    expect(lines.boxes).toEqual([box(24, 10, 6 * CHAR), box(50, 70, 5 * CHAR)])
  })

  it('line_boxes_drop_an_empty_tail', () => {
    const p1 = el('p', {}, 'First paragraph.')
    const gap = document.createTextNode('\n')
    const p2 = el('p', {}, 'Second.')
    const root = shadow(p1, gap, p2)
    at(p1.firstChild, 124, 60)
    at(gap, 252, 60)
    at(p2.firstChild, 124, 90)
    // Ending at offset 0 of the next paragraph, as a triple-click selection does: the white space
    // between them is measured and its zero-width rect dropped; the empty tail isn't a box.
    const lines = lineBoxes(root, [range(p1.firstChild!, 6, p2.firstChild!, 0)], ORIGIN)
    expect(measured).toContain(gap)
    expect(lines.boxes).toEqual([box(24 + 6 * CHAR, 10, 10 * CHAR)])
    expect(lines.end).toEqual({ x: 24 + 16 * CHAR, y: 10, height: LINE })
    // A collapsed range has no boxes and no end.
    expect(lineBoxes(root, [range(p2.firstChild!, 3, p2.firstChild!, 3)], ORIGIN)).toEqual({ boxes: [] })
  })

  it('line_boxes_take_a_static_range', () => {
    const p = el('p', {}, 'Some words here.')
    const root = shadow(p)
    at(p.firstChild, 124, 60)
    const live = lineBoxes(root, [range(p.firstChild!, 5, p.firstChild!, 10)], ORIGIN)
    const still = lineBoxes(
      root,
      [new StaticRange({ startContainer: p.firstChild!, startOffset: 5, endContainer: p.firstChild!, endOffset: 10 })],
      ORIGIN,
    )
    expect(still).toEqual(live)
    expect(still.boxes).toEqual([box(24 + 5 * CHAR, 10, 5 * CHAR)])
  })

  it('line_boxes_join_ranges_on_a_line_and_end_at_the_last', () => {
    const p = el('p', {}, 'Some words here.')
    const root = shadow(p)
    at(p.firstChild, 124, 60)
    const lines = lineBoxes(root, [range(p.firstChild!, 0, p.firstChild!, 4), range(p.firstChild!, 11, p.firstChild!, 15)], ORIGIN)
    expect(lines).toEqual(lineBoxes(root, [range(p.firstChild!, 0, p.firstChild!, 15)], ORIGIN))
    expect(lineBoxes(root, [], ORIGIN)).toEqual({ boxes: [] })
  })

  it('line_boxes_clip_to_a_scrolling_code_view', () => {
    // A 100 px view at (100, 50), scrolled sideways: its long line starts 50 px left of it.
    const line = el('span', {}, 'a'.repeat(40))
    const pre = el('pre', { style: 'overflow-x: auto' }, line)
    const root = shadow(el('div', {}, pre))
    pre.getBoundingClientRect = () => ({ left: 100, top: 50, width: 100, height: 40, right: 200, bottom: 90 }) as DOMRect
    at(line.firstChild, 50, 60)
    // The comment covers the end of the line, scrolled out to the right: clipped, and its end is hidden.
    const scrolledAway = lineBoxes(root, [range(line.firstChild!, 10, line.firstChild!, 40)], ORIGIN)
    expect(scrolledAway.boxes).toEqual([box(30, 10, 70)])
    expect(scrolledAway.end).toBeUndefined()
    // A comment wholly inside the view keeps its box and end.
    const inside = lineBoxes(root, [range(line.firstChild!, 8, line.firstChild!, 12)], ORIGIN)
    expect(inside.boxes).toEqual([box(14, 10, 4 * CHAR)])
    expect(inside.end).toEqual({ x: 14 + 4 * CHAR, y: 10, height: LINE })
    // One scrolled wholly out of the view draws nothing.
    expect(lineBoxes(root, [range(line.firstChild!, 0, line.firstChild!, 5)], ORIGIN)).toEqual({ boxes: [] })
  })

  it('line_boxes_walk_only_the_range', () => {
    // A long report, and a comment in its middle: only the comment's own text nodes are measured or
    // have their ancestors' styles read, and the nodes around it are found by a binary search, so
    // only a handful of them is ever compared with the range (add-comment-popover D17).
    const ps = Array.from({ length: 256 }, (_, i) => el('p', {}, `paragraph ${i}`))
    const root = shadow(...ps)
    const texts = ps.map((p, i) => at(p.firstChild, 0, i * LINE))
    const inside = texts.slice(100, 103)
    const styled: Element[] = []
    const compared = new Set<Node>()
    const realStyle = globalThis.getComputedStyle
    const style = vi.spyOn(globalThis, 'getComputedStyle').mockImplementation((e: Element) => {
      styled.push(e)
      return realStyle(e)
    })
    const realCompare = Range.prototype.comparePoint
    const realIntersects = Range.prototype.intersectsNode
    const compare = vi.spyOn(Range.prototype, 'comparePoint').mockImplementation(function (this: Range, node: Node, offset: number) {
      compared.add(node)
      return realCompare.call(this, node, offset)
    })
    const intersects = vi.spyOn(Range.prototype, 'intersectsNode').mockImplementation(function (this: Range, node: Node) {
      compared.add(node)
      return realIntersects.call(this, node)
    })
    try {
      const lines = lineBoxes(root, [range(inside[0] as Text, 2, inside[2] as Text, 5)], ORIGIN)
      expect(lines.boxes).toHaveLength(3)
      expect(measured).toEqual(inside)
      expect(styled.every((e) => inside.some((t) => e.contains(t)))).toBe(true)
      const outside = [...compared].filter((n) => !inside.includes(n as Text))
      expect(outside.length).toBeLessThanOrEqual(Math.ceil(Math.log2(texts.length)) + 1)
    } finally {
      style.mockRestore()
      compare.mockRestore()
      intersects.mockRestore()
    }
  })

  it('clip_box_trims_and_drops', () => {
    const to = box(0, 0, 100, 40)
    expect(clipBox(box(10, 10, 20), to)).toEqual(box(10, 10, 20))
    expect(clipBox(box(-10, 30, 50), to)).toEqual(box(0, 30, 40, 10))
    expect(clipBox(box(90, 0, 50), to)).toEqual(box(90, 0, 10))
    expect(clipBox(box(100, 0, 50), to)).toBeUndefined()
    expect(clipBox(box(10, 40, 50), to)).toBeUndefined()
  })

  it('hit_test_returns_every_range_under_the_pointer', () => {
    const ranges = [
      { id: 'a', boxes: [box(0, 0, 100), box(0, 24, 40)] },
      { id: 'b', boxes: [box(50, 0, 100)] },
      { id: 'c', boxes: [box(300, 300, 10)] },
    ]
    expect(hitTest(60, 10, ranges)).toEqual(['a', 'b'])
    expect(hitTest(10, 30, ranges)).toEqual(['a'])
    // 2 px of slop by default, none past it.
    expect(hitTest(152, 10, ranges)).toEqual(['b'])
    expect(hitTest(153, 10, ranges)).toEqual([])
    expect(hitTest(153, 10, ranges, 4)).toEqual(['b'])
    expect(hitTest(200, 200, ranges)).toEqual([])
  })

  it('spread_markers_sets_close_ones_side_by_side', () => {
    const spread = spreadMarkers(
      [
        { id: 'a', x: 100, y: 10 },
        { id: 'b', x: 106, y: 10 },
        { id: 'c', x: 104, y: 12 },
        { id: 'far', x: 300, y: 10 },
        { id: 'below', x: 100, y: 40 },
      ],
      16,
    )
    expect(spread.get('a')).toEqual({ x: 100, y: 10 })
    expect(spread.get('b')).toEqual({ x: 116, y: 10 })
    expect(spread.get('c')).toEqual({ x: 132, y: 12 })
    expect(spread.get('far')).toEqual({ x: 300, y: 10 })
    expect(spread.get('below')).toEqual({ x: 100, y: 40 })
  })

  it('spread_markers_turn_back_at_the_edge', () => {
    // Ends past `maxX` start at it; a slot to the right that would pass it is taken to the left instead.
    const spread = spreadMarkers(
      [
        { id: 'a', x: 290, y: 10 },
        { id: 'b', x: 296, y: 10 },
        { id: 'c', x: 310, y: 10 },
        { id: 'd', x: 284, y: 12 },
      ],
      16,
      300,
    )
    expect(spread.get('a')).toEqual({ x: 290, y: 10 })
    expect(spread.get('b')).toEqual({ x: 274, y: 10 })
    expect(spread.get('c')).toEqual({ x: 258, y: 10 })
    expect(spread.get('d')).toEqual({ x: 242, y: 12 })
    const xs = [...spread.values()].map((p) => p.x).sort((m, n) => m - n)
    for (let i = 1; i < xs.length; i++) expect(xs[i]! - xs[i - 1]!).toBeGreaterThanOrEqual(16)
    for (const x of xs) expect(x).toBeLessThanOrEqual(300)
  })

  it('spread_markers_keep_off_the_icons', () => {
    // The second's own limit, where its item's icon starts, turns it back; one already past its limit stays at its place.
    const spread = spreadMarkers(
      [
        { id: 'a', x: 100, y: 10, limit: 104 },
        { id: 'b', x: 102, y: 10, limit: 104 },
        { id: 'past', x: 300, y: 10, limit: 290 },
      ],
      16,
      500,
    )
    expect(spread.get('a')).toEqual({ x: 100, y: 10 })
    expect(spread.get('b')).toEqual({ x: 84, y: 10 })
    expect(spread.get('past')).toEqual({ x: 300, y: 10 })
  })

  it('item_marker_gives_way_to_those_before_it', () => {
    const at = (left: number, top: number, width = 16): Box => ({ left, top, width, height: 16 })
    // On the edge: at its spot, or left of each marker there.
    const edge = { right: 200, top: 10, left: 0 }
    expect(placeItemMarker(edge, 16, 16, [])).toEqual({ x: 184, y: 10 })
    expect(placeItemMarker(edge, 16, 16, [at(180, 12), at(166, 8)])).toEqual({ x: 150, y: 10 })
    expect(placeItemMarker(edge, 16, 16, [at(184, 40)])).toEqual({ x: 184, y: 10 })
    // With no room left of them, it keeps its spot.
    expect(placeItemMarker({ ...edge, left: 180 }, 16, 16, [at(184, 10)])).toEqual({ x: 184, y: 10 })
    // Beside the icons: the middle, else the foot, else the head, and the middle when all are taken.
    const beside = { right: 200, beside: { top: 0, bottom: 28 } }
    expect(placeItemMarker(beside, 30, 16, [])).toEqual({ x: 170, y: 6 })
    expect(placeItemMarker(beside, 30, 16, [at(164, -4)])).toEqual({ x: 170, y: 12 })
    expect(placeItemMarker(beside, 30, 16, [at(164, 16)])).toEqual({ x: 170, y: 0 })
    expect(placeItemMarker(beside, 30, 16, [at(164, 6)])).toEqual({ x: 170, y: 6 })
  })
})

describe('carriedTo', () => {
  // A window 1,000 px high, scrolled to 500 before the page changed.
  const card = { top: 1200, height: 200, scroll: 500 }
  const at = (scroll: number) => ({ scroll, window: 1000 })

  it('goes as far as what it is on', () => {
    expect(carriedTo(card, 0, at(500))).toEqual({ top: 1200 })
    expect(carriedTo(card, -300, at(500))).toEqual({ top: 900 })
    // The browser scrolled as far, so on screen nothing moved.
    expect(carriedTo(card, 400, at(900))).toEqual({ top: 1600 })
  })

  it('stops at the edge of the window it was in', () => {
    // The page above got shorter, and the scroll was cut back with it.
    expect(carriedTo(card, 0, at(100))).toEqual({ edge: 'foot' })
    expect(carriedTo(card, 600, at(500))).toEqual({ edge: 'foot' })
    expect(carriedTo(card, -800, at(500))).toEqual({ edge: 'head' })
  })

  it('leaves one you had scrolled away from, or half away, where that takes it', () => {
    expect(carriedTo({ ...card, scroll: 0 }, 300, at(0))).toEqual({ top: 1500 })
    expect(carriedTo({ ...card, scroll: 1500 }, -300, at(1500))).toEqual({ top: 900 })
    // Its lower half was past the window's edge, and still is.
    expect(carriedTo({ ...card, scroll: 300 }, 50, at(350))).toEqual({ top: 1250 })
  })

  it('takes the window to start below the pinned top bar', () => {
    const pinned = pinForTest(53)
    // 30 px down the window: clear of its edge, but behind the bar.
    expect(carriedTo(card, -670, at(500))).toEqual({ edge: 'head' })
    expect(carriedTo(card, -639, at(500))).toEqual({ top: 561 })
    // Wholly behind the bar before: out of sight, so not brought back.
    expect(carriedTo({ top: 510, height: 40, scroll: 500 }, 10, at(500))).toEqual({ top: 520 })
    // The bar grew by 50 on a scrolled page, and the scroll with it: nothing moved in the window.
    pinned.grow(103)
    expect(carriedTo({ ...card, top: 560 }, 50, at(550))).toEqual({ top: 610 })
    pinned.stop()
  })
})
