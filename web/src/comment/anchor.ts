// Where a comment sits in a report. The quote, the text you selected, is the
// anchor the agent relies on; `start` and `end` are hints: offsets in UTF-16
// code units into the report's text, which is its text nodes in document
// order, as the shadow root holds them, outside chart hosts and outside the
// parts a code or diff view adds (`[data-ao-ui]`: titles, Copy, Show All,
// markers): a chart's ticks, labels and table, and a view's controls, are
// drawn by the UI, not written by the agent, and change as it redraws
// (add-report-charts D7, add-code-blocks D15). A view's code is its rows'
// text nodes, so the report's text over a fence is the fence's text.

export interface Anchor {
  start: number
  end: number
  quote: string
}

/** M1's limit on a quote, counted as M1 counts it: Unicode scalar values. */
export const QUOTE_LIMIT = 500

/** Whether a quote is within M1's 500 characters. */
export function quoteFits(quote: string): boolean {
  return Array.from(quote).length <= QUOTE_LIMIT
}

/** The attributes of what the UI draws in a report: chart hosts (`sanitize.ts`) and a view's parts (`CodeView.vue`). */
const NOT_TEXT = ['data-ao-chart', 'data-ao-ui']
const NOT_TEXT_SELECTOR = NOT_TEXT.map((a) => `[${a}]`).join(', ')

/** Skips each chart host and view part with everything in it; walks through every other element to its text. */
function reportText(node: Node): number {
  if (node.nodeType !== Node.ELEMENT_NODE) return NodeFilter.FILTER_ACCEPT
  return NOT_TEXT.some((a) => (node as Element).hasAttribute(a)) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP
}

/** Whether `node` is a chart host or a view part, or inside one. */
function inChart(node: Node): boolean {
  const el = node instanceof Element ? node : node.parentElement
  return el?.closest(NOT_TEXT_SELECTOR) != null
}

/** The report's text nodes in document order, outside chart hosts and view parts: what offsets count. */
export function textNodes(root: ShadowRoot): Text[] {
  const walker = root.ownerDocument.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, reportText)
  const out: Text[] = []
  for (let node = walker.nextNode(); node; node = walker.nextNode()) out.push(node as Text)
  return out
}

/** The offset of a boundary point (a node and an offset in it) over the text nodes. */
function offsetOf(nodes: Text[], container: Node, offset: number): number {
  const point = container.ownerDocument?.createRange()
  if (!point) return 0
  point.setStart(container, offset)
  let total = 0
  for (const node of nodes) {
    if (node === container) return total + offset
    // A whole text node before the point counts in full; the first one after it ends the count.
    if (point.comparePoint(node, node.length) > 0) break
    total += node.length
  }
  return total
}

/**
 * The anchor of a range in the report: its offsets and its text. Null when
 * either end is outside the shadow root or inside a chart or a view's part, so such a
 * selection offers nothing.
 */
export function anchorOf(root: ShadowRoot, range: AbstractRange): Anchor | null {
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return null
  if (inChart(range.startContainer) || inChart(range.endContainer)) return null
  const nodes = textNodes(root)
  const start = offsetOf(nodes, range.startContainer, range.startOffset)
  const end = offsetOf(nodes, range.endContainer, range.endOffset)
  const text = nodes.map((n) => n.data).join('')
  return { start, end, quote: text.slice(start, end) }
}

/** The text node and the offset in it where `at` falls; the end of the last node for the very end. */
function pointAt(nodes: readonly Text[], at: number): [Text, number] | undefined {
  let total = 0
  for (const node of nodes) {
    if (at < total + node.length) return [node, at - total]
    total += node.length
  }
  const last = nodes[nodes.length - 1]
  return last && at === total ? [last, last.length] : undefined
}

/**
 * A live range over the report's text from `start` to `end`; null if they
 * are backwards or past the text. `nodes` is `textNodes(root)`, read now
 * unless given.
 */
export function rangeOf(root: ShadowRoot, start: number, end: number, nodes: readonly Text[] = textNodes(root)): Range | null {
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end < start) return null
  const from = pointAt(nodes, start)
  const to = pointAt(nodes, end)
  if (!from || !to) return null
  const range = root.ownerDocument.createRange()
  range.setStart(from[0], from[1])
  range.setEnd(to[0], to[1])
  return range
}

/** The report's text nodes and their text joined, read once for a caller that locates many comments. */
export interface Walk {
  nodes: readonly Text[]
  text: string
}

/** Walks the report's text once (`textNodes`), for `locate`. */
export function walk(root: ShadowRoot): Walk {
  const nodes = textNodes(root)
  return { nodes, text: nodes.map((n) => n.data).join('') }
}

/**
 * Where a comment's quote is in the report as drawn: at its offsets when the
 * text there is the quote, else the occurrence of the quote nearest them.
 * Null when the quote isn't in the report (or is empty). `walked` is
 * `walk(root)`, taken now unless given: a caller locating many comments
 * walks once and passes it to every call.
 */
export function locate(root: ShadowRoot, anchor: Anchor, walked?: Walk): Range | null {
  if (anchor.quote === '') return null
  const { nodes, text } = walked ?? walk(root)
  if (text.slice(anchor.start, anchor.end) === anchor.quote) return rangeOf(root, anchor.start, anchor.end, nodes)
  let best = -1
  for (let at = text.indexOf(anchor.quote); at >= 0; at = text.indexOf(anchor.quote, at + 1)) {
    if (best < 0 || Math.abs(at - anchor.start) < Math.abs(best - anchor.start)) best = at
  }
  return best < 0 ? null : rangeOf(root, best, best + anchor.quote.length, nodes)
}

/** A comment's anchor as the service sent it, if it has the right shape. */
export function readAnchor(raw: unknown): Anchor | undefined {
  if (typeof raw !== 'object' || raw === null) return undefined
  const { start, end, quote } = raw as Record<string, unknown>
  if (typeof start !== 'number' || typeof end !== 'number' || typeof quote !== 'string') return undefined
  return { start, end, quote }
}
