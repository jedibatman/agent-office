// Where a comment sits on a page (add-comments-everywhere D11, D16, D17). The
// quote, the text you selected, is the anchor the agent relies on; `start`
// and `end` are hints: offsets in UTF-16 code units into one text. That text
// is a part of an item, the text nodes of the elements marked as that part,
// joined in document order; or, with no `item`, a report's body, its text
// nodes in document order as the shadow root holds them. Neither counts chart
// hosts or the parts a code or diff view adds (`[data-ao-ui]`: titles, Copy,
// Show All, markers): a chart's ticks, labels and table, and a view's
// controls, are drawn by the UI, not written by the agent, and change as it
// redraws (add-report-charts D7, add-code-blocks D15). A view's code is its
// rows' text nodes, so the text over a fence is the fence's text.

import { type Item, type ItemInfo, isBlankText, itemKey, readItem } from './items'
import type { Root } from './roots'

/** Where in code a selection starts, and the line it ends on when that is a later one of the same side (D11). */
export interface CodeAt {
  file?: string
  side?: 'old' | 'new'
  line: number
  last?: number
}

export interface Anchor {
  /** What the comment is on; absent for a report's body. */
  item?: Item
  /** Which of the item's texts. Without it (and `start` and `end`) the comment is on the whole item. */
  part?: string
  start?: number
  end?: number
  quote: string
  code?: CodeAt
}

/** An anchor on words, wherever they are. */
export type WordsAnchor = Anchor & { start: number; end: number }

/** M1's limit on a quote, counted as M1 counts it: Unicode scalar values. */
export const QUOTE_LIMIT = 500

/** Whether a quote is within M1's 500 characters. */
export function quoteFits(quote: string): boolean {
  return Array.from(quote).length <= QUOTE_LIMIT
}

/** The attributes of what the UI draws in a report: chart hosts (`sanitize.ts`) and a view's parts (`CodeView.vue`). */
const NOT_TEXT = ['data-ao-chart', 'data-ao-ui']
const NOT_TEXT_SELECTOR = NOT_TEXT.map((a) => `[${a}]`).join(', ')

const ITEM = 'data-ao-item'
const PART = 'data-ao-part'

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

/** The text nodes under `root` in document order, outside chart hosts and view parts: what offsets count. */
export function textNodes(root: ShadowRoot | Element): Text[] {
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
 * selection offers nothing. Text that isn't drawn is left off either end.
 */
export function anchorOf(root: ShadowRoot | HTMLElement, range: AbstractRange): WordsAnchor | null {
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return null
  if (inChart(range.startContainer) || inChart(range.endContainer)) return null
  const nodes = textNodes(root)
  const [start, end] = shownPart(
    nodes,
    offsetOf(nodes, range.startContainer, range.startOffset),
    offsetOf(nodes, range.endContainer, range.endOffset),
  )
  const text = nodes.map((n) => n.data).join('')
  return { start, end, quote: text.slice(start, end) }
}

/** Whether a text node is drawn: folded code, a collapsed file and a diff's header lines are not. */
function isDrawn(node: Text): boolean {
  const parent = node.parentElement
  // A DOM that lays nothing out may not say.
  return !parent || typeof parent.checkVisibility !== 'function' || parent.checkVisibility()
}

/**
 * `start` to `end` without the text at either end that isn't drawn, which a
 * triple-click on the line before it passes over: cut to the first and the
 * last drawn words. As given where its ends are drawn, or none of it is.
 */
function shownPart(nodes: readonly Text[], start: number, end: number): [number, number] {
  let total = 0
  const pieces: { node: Text; from: number; to: number }[] = []
  for (const node of nodes) {
    const from = Math.max(start, total)
    const to = Math.min(end, total + node.length)
    if (from < to && !isBlankText(node.data.slice(from - total, to - total))) pieces.push({ node, from, to })
    total += node.length
  }
  const first = pieces.findIndex((p) => isDrawn(p.node))
  const last = pieces.findLastIndex((p) => isDrawn(p.node))
  if (first < 0) return [start, end]
  return [first === 0 ? start : (pieces[first]?.from ?? start), last === pieces.length - 1 ? end : (pieces[last]?.to ?? end)]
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
 * A live range over a text from `start` to `end`; null if they are backwards
 * or past the text. `nodes` is the text's nodes: `textNodes(root)`, read now
 * unless given.
 */
export function rangeOf(
  root: ShadowRoot | HTMLElement,
  start: number,
  end: number,
  nodes: readonly Text[] = textNodes(root),
): Range | null {
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end < start) return null
  const from = pointAt(nodes, start)
  const to = pointAt(nodes, end)
  if (!from || !to) return null
  const range = root.ownerDocument.createRange()
  range.setStart(from[0], from[1])
  range.setEnd(to[0], to[1])
  return range
}

/** A text's nodes and their text joined, read once for a caller that locates many comments. */
export interface Walk {
  nodes: readonly Text[]
  text: string
}

/** Walks the text under `root` once (`textNodes`), for `locate`. */
export function walk(root: ShadowRoot | Element): Walk {
  const nodes = textNodes(root)
  return { nodes, text: nodes.map((n) => n.data).join('') }
}

/**
 * Where a comment's quote is in a text as drawn: at its offsets when the
 * text there is the quote, else the occurrence of the quote nearest them.
 * Null when the quote isn't in the text (or is empty). `walked` is the text,
 * `walk(root)` taken now unless given: a caller locating many comments walks
 * once and passes it to every call.
 */
export function locate(root: ShadowRoot | HTMLElement, anchor: Anchor, walked?: Walk): Range | null {
  if (anchor.quote === '') return null
  const { nodes, text } = walked ?? walk(root)
  const { start = 0, end = 0 } = anchor
  if (text.slice(start, end) === anchor.quote) return rangeOf(root, start, end, nodes)
  let best = -1
  for (let at = text.indexOf(anchor.quote); at >= 0; at = text.indexOf(anchor.quote, at + 1)) {
    if (best < 0 || Math.abs(at - start) < Math.abs(best - start)) best = at
  }
  return best < 0 ? null : rangeOf(root, best, best + anchor.quote.length, nodes)
}

/** Whether the text from `start` to `end` runs from one marked element into another, as from one table cell into the next. */
function joinsMarked(nodes: readonly Text[], start: number, end: number): boolean {
  const marked = (at: number) => pointAt(nodes, at)?.[0].parentElement?.closest(`[${PART}]`)
  return marked(start) !== marked(end - 1)
}

/**
 * As `locate`, but it never guesses: at its offsets, or where the quote is
 * found exactly once (D4), and there not put together from two cells or rows.
 */
function locateStrictly(root: ShadowRoot | HTMLElement, anchor: Anchor, { nodes, text }: Walk): Range | null {
  const { start = 0, end = 0, quote } = anchor
  if (quote === '') return null
  if (text.slice(start, end) === quote) return rangeOf(root, start, end, nodes)
  const at = text.indexOf(quote)
  if (at < 0 || text.indexOf(quote, at + 1) >= 0 || joinsMarked(nodes, at, at + quote.length)) return null
  return rangeOf(root, at, at + quote.length, nodes)
}

/** One text comments count offsets in: an item's part, or (with no `key` and `name`) a report's body. */
export interface PartText extends Walk {
  root: Root
  key?: string
  name?: string
}

/** What is marked in a page's roots, each text walked once, when first asked for. */
export interface Texts {
  roots: readonly Root[]
  /** The element of the item with this key: its first, if it is drawn more than once. */
  item(key: string): Element | undefined
  part(key: string, name: string): PartText | undefined
  /** A report's body, once it is drawn. */
  body(): PartText | undefined
  /** The text that `node` is in, if it is in one. */
  at(node: Text): PartText | undefined
}

/** Reads the marks in `roots` (D16). A report's own attributes are never read: its body is one text. */
export function readTexts(roots: readonly Root[]): Texts {
  const items = new Map<string, Element>()
  const parts = new Map<string, { root: Root; key: string; name: string; elements: Element[] }>()
  const id = (key: string, name: string) => `${name} ${key}`
  /** The key of the item a marked element is of, unless that item was drawn already, elsewhere. */
  const keyOf = (el: Element): string | undefined => {
    const owner = el.closest(`[${ITEM}]`)
    const key = owner?.getAttribute(ITEM) ?? undefined
    return key !== undefined && items.get(key) === owner ? key : undefined
  }
  for (const root of roots) {
    if (root.body) continue
    for (const el of root.node.querySelectorAll(`[${ITEM}], [${PART}]`)) {
      const own = el.getAttribute(ITEM)
      if (own !== null && !items.has(own)) items.set(own, el)
      const name = el.getAttribute(PART)
      const key = name === null ? undefined : keyOf(el)
      if (name === null || key === undefined) continue
      const found = parts.get(id(key, name))
      if (found) found.elements.push(el)
      else parts.set(id(key, name), { root, key, name, elements: [el] })
    }
  }

  const walked = new Map<string, PartText>()
  function part(key: string, name: string): PartText | undefined {
    const known = walked.get(id(key, name))
    if (known) return known
    const found = parts.get(id(key, name))
    if (!found) return undefined
    const nodes = found.elements.flatMap((el) => textNodes(el))
    const text = { root: found.root, key, name, nodes, text: nodes.map((n) => n.data).join('') }
    walked.set(id(key, name), text)
    return text
  }
  const report = roots.find((r) => r.body)
  let drawn: PartText | undefined
  const body = () => (drawn ??= report && { root: report, ...walk(report.node) })

  function at(node: Text): PartText | undefined {
    if (inChart(node)) return undefined
    if (report?.node.contains(node)) return body()
    const el = node.parentElement?.closest(`[${PART}]`)
    const name = el?.getAttribute(PART)
    const key = el && keyOf(el)
    return key != null && name != null ? part(key, name) : undefined
  }
  return { roots, item: (key) => items.get(key), part, body, at }
}

/** The selected stretch of one text node. */
interface Piece {
  node: Text
  from: number
  to: number
}

/** The text nodes a range covers, whatever they are in, a report's own where its host stands. */
function piecesIn(range: Range, report: Root | undefined): Piece[] {
  const top = range.commonAncestorContainer
  if (top.nodeType === Node.TEXT_NODE) return [{ node: top as Text, from: range.startOffset, to: range.endOffset }]
  const out: Piece[] = []
  const walker = range.startContainer.ownerDocument!.createTreeWalker(top, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.nodeType !== Node.TEXT_NODE) {
      if (node === report?.host && range.intersectsNode(node)) out.push(...textNodes(report.node).map((n) => ({ node: n, from: 0, to: n.length })))
      continue
    }
    const text = node as Text
    if (range.comparePoint(text, text.length) < 0) continue
    if (range.comparePoint(text, 0) > 0) break
    const from = text === range.startContainer ? range.startOffset : 0
    const to = text === range.endContainer ? range.endOffset : text.length
    if (to > from) out.push({ node: text, from, to })
  }
  return out
}

/** The text a selection covers, in reading order across a page and its report; null if an end is outside them. */
function selectedPieces(roots: readonly Root[], range: AbstractRange): Piece[] | null {
  const report = roots.find((r) => r.body)
  const rootOf = (node: Node) => (report?.node.contains(node) ? report : roots.find((r) => !r.body && r.node.contains(node)))
  const from = rootOf(range.startContainer)
  const to = rootOf(range.endContainer)
  if (!from || !to) return null
  const doc = from.node.ownerDocument
  const live = doc.createRange()
  live.setStart(range.startContainer, range.startOffset)
  if (from === to) {
    live.setEnd(range.endContainer, range.endOffset)
    return piecesIn(live, report)
  }
  // One end in the report: a range can't cross into its shadow root, so each side is read on its own.
  const rest = doc.createRange()
  if (from.body) {
    live.setEnd(from.node, from.node.childNodes.length)
    rest.setStartAfter(from.host)
  } else {
    live.setEndBefore(to.host)
    rest.setStart(to.node, 0)
  }
  rest.setEnd(range.endContainer, range.endOffset)
  return [...piecesIn(live, report), ...piecesIn(rest, report)]
}

/**
 * Whether a piece can have been selected: it is drawn, and the browser lets
 * it be. A range passes over text that isn't, such as folded lines, or a code
 * view's Copy when a triple-click ends at the first row of code, but that
 * text was never part of the selection.
 */
function selectable({ node }: Piece): boolean {
  const parent = node.parentElement
  return !parent || (getComputedStyle(parent).userSelect !== 'none' && isDrawn(node))
}

/** Where `node` starts in a text. */
function startOf(nodes: readonly Text[], node: Text): number {
  let total = 0
  for (const n of nodes) {
    if (n === node) break
    total += n.length
  }
  return total
}

/**
 * A code row's file, side and line; undefined for a row with no number (a
 * hunk's header, "No newline"), or with one below 1, as a hunk that says it
 * starts at line 0 gives, which the service refuses.
 */
function codeRow(node: Text | undefined): CodeAt | undefined {
  const row = node?.parentElement?.closest<HTMLElement>('.code-row, .diff-row')
  if (!row) return undefined
  if (row.classList.contains('code-row')) return { line: Number(row.dataset.n) }
  // A removed line counts on the old side, any other on the new.
  const side = row.classList.contains('diff-removed') ? 'old' : 'new'
  const line = Number(side === 'old' ? row.dataset.o : row.dataset.n)
  const file = row.closest<HTMLElement>('[data-ao-file]')?.dataset.aoFile
  return line >= 1 && file !== undefined ? { file, side, line } : undefined
}

/** Where in a code or diff block's text `start` is, and the line `end` is on when that is a later one of its side. */
function codeAt(nodes: readonly Text[], start: number, end: number): CodeAt | undefined {
  const at = codeRow(pointAt(nodes, start)?.[0])
  if (!at) return undefined
  const last = codeRow(pointAt(nodes, end - 1)?.[0])
  return last && last.file === at.file && last.side === at.side && last.line > at.line ? { ...at, last: last.line } : at
}

/** A selection to comment on: its anchor, and the text and range that are quoted. */
export interface SelectionAnchor {
  anchor: WordsAnchor
  range: AbstractRange
  text: PartText
}

/**
 * The anchor of a selection (D16). It is trimmed to its first and last
 * selected characters that aren't white space, and offered only if both are in marked
 * text of the page's own `items`, or in a report's body; one that spans
 * several texts is cut to its first. Inside a report's body it is taken as
 * it is, as report comments always were.
 */
export function selectionAnchor(texts: Texts, items: readonly ItemInfo[], range: AbstractRange): SelectionAnchor | null {
  const report = texts.roots.find((r) => r.body)
  if (report?.node.contains(range.startContainer) && report.node.contains(range.endContainer)) {
    const anchor = anchorOf(report.node, range)
    const text = texts.body()
    if (!anchor || !text || isBlankText(anchor.quote)) return null
    return { anchor, range: rangeOf(report.node, anchor.start, anchor.end) ?? range, text }
  }
  const pieces = selectedPieces(texts.roots, range) ?? []
  // Looked for from each end, so a long selection computes few styles.
  const inked = (p: Piece) => !isBlankText(p.node.data.slice(p.from, p.to)) && selectable(p)
  const first = pieces.find(inked)
  const last = pieces.findLast(inked)
  if (!first || !last) return null
  const infoOf = (t: PartText) => items.find((i) => i.key === t.key)
  const offered = (t: PartText | undefined): t is PartText =>
    t !== undefined && (t.root.body || Object.hasOwn(infoOf(t)?.parts ?? {}, t.name ?? ''))
  const text = texts.at(first.node)
  if (!offered(text) || !offered(texts.at(last.node))) return null

  const { nodes, root } = text
  const selected = first.node.data.slice(first.from, first.to)
  const start = startOf(nodes, first.node) + first.from + selected.search(/\P{White_Space}/u)
  // The last of the selection that is in the text it starts in.
  const own = new Set(nodes)
  const until = pieces.findLast((p) => own.has(p.node) && inked(p)) ?? first
  const quote = text.text.slice(start, startOf(nodes, until.node) + until.to).replace(/\p{White_Space}+$/u, '')
  const end = start + quote.length
  const cut = rangeOf(root.node, start, end, nodes)
  if (!cut) return null
  if (root.body) return { anchor: { start, end, quote }, range: cut, text }
  const item = infoOf(text)?.item
  const code = text.name === 'source' || text.name === 'patch' ? codeAt(nodes, start, end) : undefined
  return { anchor: { item, part: text.name, start, end, quote, ...(code && { code }) }, range: cut, text }
}

/** Where a thread sits on the version shown (D17). */
export type Place =
  /** On its words, or, with no range, on its whole item, at `element`. */
  | { kind: 'placed'; range: Range; text: PartText }
  | { kind: 'placed'; range?: undefined; element: Element }
  /** Its item exists but isn't drawn, or not that text of it. */
  | { kind: 'hidden' }
  /** Its item (or the report) is drawn, without its words. */
  | { kind: 'outdated'; element?: Element }
  /** Its item isn't in the version shown. */
  | { kind: 'gone' }

/** The item of the page an anchor names: a plan's section by its heading, and by its place only among several (D17). */
function itemFor(item: Item, items: readonly ItemInfo[]): ItemInfo | undefined {
  if (item.kind === 'section') {
    const same = items.filter((i) => i.item.kind === 'section' && i.item.heading === item.heading)
    if (same.length === 1) return same[0]
  }
  const key = itemKey(item)
  return items.find((i) => i.key === key)
}

/** Whether an item is a block without an id, known only by its type and place. */
const byPlace = (item: Item): item is Extract<Item, { type: string }> => item.kind === 'block' && !('id' in item)

/**
 * The item once called `name`, on a page that may have a newer version: as
 * `itemFor` finds it, but where another block has the place of one with no
 * id, the only one of its type with its name, if there is one.
 */
export function itemNow(item: Item, name: string, items: readonly ItemInfo[]): ItemInfo | undefined {
  const at = itemFor(item, items)
  if (!byPlace(item) || at?.name === name) return at
  const named = items.filter((i) => byPlace(i.item) && i.item.type === item.type && i.name === name)
  return named.length === 1 ? named[0] : at
}

/**
 * Where a thread sits on the version `shown`, whose data has `items` and
 * whose marked texts are `texts` (`readTexts`, read once for every thread).
 * Whether its item exists is the data's to say. Text that changed since the
 * comment (another version, or live text at any time) must have the quote at
 * its offsets or exactly once; published text of its own version keeps the
 * nearest one. A comment on a whole item sits while the item is there, but
 * one on a block without an id only while the block at its place has its name.
 */
export function placeOfThread(
  thread: { anchor: Anchor; version: number },
  items: readonly ItemInfo[],
  texts: Texts,
  shown: number,
): Place {
  const { anchor } = thread
  const find = (text: PartText, strict: boolean) =>
    strict ? locateStrictly(text.root.node, anchor, text) : locate(text.root.node, anchor, text)
  if (!anchor.item) {
    const text = texts.body()
    const range = text && find(text, thread.version !== shown)
    return text && range ? { kind: 'placed', range, text } : { kind: 'outdated' }
  }
  const info = itemFor(anchor.item, items)
  if (!info) return { kind: 'gone' }
  const element = texts.item(info.key)
  if (!element) return { kind: 'hidden' }
  if (anchor.part === undefined) {
    // On a block known by its place alone, its name is all that says it is still the same one.
    const same = !byPlace(anchor.item) || thread.version === shown || info.name === anchor.quote
    return same ? { kind: 'placed', element } : { kind: 'outdated', element }
  }
  if (!Object.hasOwn(info.parts, anchor.part)) return { kind: 'outdated', element }
  const text = texts.part(info.key, anchor.part)
  if (!text) return { kind: 'hidden' }
  const range = find(text, info.live || thread.version !== shown)
  return range ? { kind: 'placed', range, text } : { kind: 'outdated', element }
}

function readCode(raw: unknown): CodeAt | undefined {
  if (typeof raw !== 'object' || raw === null) return undefined
  const { file, side, line, last } = raw as Record<string, unknown>
  if (typeof line !== 'number' || (last !== undefined && typeof last !== 'number')) return undefined
  if (file !== undefined && typeof file !== 'string') return undefined
  if (side !== undefined && side !== 'old' && side !== 'new') return undefined
  return { ...(file !== undefined && { file }), ...(side && { side }), line, ...(last !== undefined && { last }) }
}

/** A comment's anchor as the service sent it, if it has the right shape: only the fields it knows are kept. */
export function readAnchor(raw: unknown): Anchor | undefined {
  if (typeof raw !== 'object' || raw === null) return undefined
  const { item: rawItem, part, start, end, quote, code: rawCode } = raw as Record<string, unknown>
  if (typeof quote !== 'string') return undefined
  const words = typeof start === 'number' && typeof end === 'number'
  if (rawItem === undefined) return words ? { start, end, quote } : undefined
  const item = readItem(rawItem)
  if (!item) return undefined
  if (part === undefined && start === undefined && end === undefined && rawCode === undefined) return { item, quote }
  const code = rawCode === undefined ? undefined : readCode(rawCode)
  if (typeof part !== 'string' || !words || (rawCode !== undefined && !code)) return undefined
  return { item, part, start, end, quote, ...(code && { code }) }
}
