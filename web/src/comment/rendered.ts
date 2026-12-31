// Between a file's rows and its Rendered view (add-rendered-diff D6, D7). A
// comment is always on the rows' text, hidden while the file is shown
// Rendered. A selection made in Rendered is moved onto the rows before it is
// read (`sourceRange`), and a comment's range on hidden rows is drawn on the
// words Rendered has for it (`shownRanges`). Both go by the places
// `RenderedDiff.ts` puts on what it draws: offsets in the patch.

import { pointAt, textNodes } from './text'

const RENDERED = '[data-ao-rendered]'

/** The Rendered view that `node` is in. */
export function renderedOf(node: Node): Element | null {
  return (node instanceof Element ? node : node.parentElement)?.closest(RENDERED) ?? null
}

/** The Rendered view shown in place of the rows that `node` is in, if they are hidden for one. */
export function shownFor(node: Node): Element | null {
  const rows = (node instanceof Element ? node : node.parentElement)?.closest('.diff-raw')
  const next = rows?.nextElementSibling
  return next?.matches(RENDERED) ? next : null
}

/** A drawn text node and where its text starts in the patch: in the new version (or unchanged), and on a removed line. */
interface Leaf {
  node: Text
  /** How much of it is the patch's: not the line break that ends a row of code. */
  length: number
  /** How many characters it starts with that aren't in the patch: spaces drawn for tabs. */
  skip: number
  at?: number
  old?: number
  /** Whether it is the old version's copy of a line that both have, and the new version's is drawn too. */
  copy?: boolean
}

const offsetIn = (el: Element, name: string): number | undefined => {
  const value = el.getAttribute(name)
  return value === null ? undefined : Number(value)
}

/** Every text node of a Rendered view, in order; those without a place are the UI's, or text the patch doesn't hold as written. */
function leavesOf(rendered: Element): Leaf[] {
  const walker = rendered.ownerDocument.createTreeWalker(rendered, NodeFilter.SHOW_TEXT)
  const out: Leaf[] = []
  let row: { el: Element; next: number; skip: number } | undefined
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const node = n as Text
    const own = node.parentElement!.closest('[data-ao-at], [data-ao-old], .code-row, [data-ao-ui], [inert]')
    if (own?.matches('[data-ao-at], [data-ao-old]')) {
      out.push({ node, length: node.length, skip: 0, at: offsetIn(own, 'data-ao-at'), old: offsetIn(own, 'data-ao-old') })
      continue
    }
    const host = own?.matches('.code-row') ? own.closest('[data-ao-lines]') : null
    if (!own || !host) {
      out.push({ node, length: node.length, skip: 0 })
      continue
    }
    // A row of code: its colours split it into several text nodes.
    if (row?.el !== own) {
      const [start, skip] = (host.getAttribute('data-ao-lines')!.split(' ')[Number(own.getAttribute('data-n')) - 1] ?? '-1').split(':')
      row = { el: own, next: Number(start), skip: Number(skip ?? 0) }
    }
    const length = node.data.replace(/\n$/, '').length
    const place = row.next < 0 ? undefined : row.next
    const skip = Math.min(row.skip, length)
    row.skip -= skip
    if (place !== undefined) row.next += length
    out.push({ node, length, skip, [host.getAttribute('data-ao-side') === 'old' ? 'old' : 'at']: place })
  }
  const drawn = new Uint8Array(out.reduce((most, leaf) => Math.max(most, (leaf.at ?? 0) + leaf.length), 0))
  for (const { at, skip, length } of out) if (at !== undefined) drawn.fill(1, at + skip, at + length)
  for (const leaf of out) leaf.copy = leaf.at === undefined && leaf.old !== undefined && drawn[leaf.old + leaf.skip] === 1
  return out
}

/** The point on the rows of `rendered`'s diff at `at` in the patch; `end` keeps to the text before it. */
function rowPoint(rendered: Element, at: number, end: boolean): [Text, number] | undefined {
  const view = rendered.closest('.diff-view')
  if (!view) return undefined
  const nodes = textNodes(view)
  if (!end) return pointAt(nodes, at)
  const last = pointAt(nodes, at - 1)
  return last && [last[0], last[1] + 1]
}

/** The words of a selection inside `rendered` that have a place in the patch; an end not given is the view's own. */
function piecesIn(rendered: Element, from?: [Node, number], to?: [Node, number]): { leaf: Leaf; from: number; to: number }[] {
  const range = rendered.ownerDocument.createRange()
  range.selectNodeContents(rendered)
  if (from) range.setStart(...from)
  if (to) range.setEnd(...to)
  const pieces: { leaf: Leaf; from: number; to: number }[] = []
  for (const leaf of leavesOf(rendered)) {
    const { node } = leaf
    if (range.comparePoint(node, node.length) < 0) continue
    if (range.comparePoint(node, 0) > 0) break
    const a = Math.max(node === range.startContainer ? range.startOffset : 0, leaf.skip)
    const b = Math.min(node === range.endContainer ? range.endOffset : node.length, leaf.length)
    if (b > a && (leaf.at !== undefined || leaf.old !== undefined)) pieces.push({ leaf, from: a, to: b })
  }
  return pieces
}

/**
 * The words of a selection in the Rendered view that it ends in, as they are
 * drawn. Its quote can take in more, such as the rest of a removed line that
 * it runs over.
 */
export function pickedIn(range: AbstractRange): { range: Range; nodes: readonly Text[] } | undefined {
  const view = renderedOf(range.endContainer)
  if (!view) return undefined
  const pieces = piecesIn(view, renderedOf(range.startContainer) === view ? [range.startContainer, range.startOffset] : undefined, [range.endContainer, range.endOffset])
  const [first, last] = [pieces[0], pieces[pieces.length - 1]]
  if (!first || !last) return undefined
  const words = view.ownerDocument.createRange()
  words.setStart(first.leaf.node, first.from)
  words.setEnd(last.leaf.node, last.to)
  return { range: words, nodes: pieces.map((p) => p.leaf.node) }
}

/** The stretch of the patch that the part of a selection inside `rendered` is on. */
function selectedIn(rendered: Element, from?: [Node, number], to?: [Node, number]): { start: number; end: number } | undefined {
  const pieces = piecesIn(rendered, from, to)
  // The new version's words, wherever there are any; else the removed ones.
  for (const side of ['at', 'old'] as const) {
    const on = pieces.flatMap(({ leaf, from, to }) => (leaf[side] === undefined ? [] : [{ from: leaf[side] + from, to: leaf[side] + to }]))
    if (on.length > 0) return { start: Math.min(...on.map((p) => p.from)), end: Math.max(...on.map((p) => p.to)) }
  }
  return undefined
}

/**
 * A selection with each end that is inside a Rendered view moved onto the rows
 * it was drawn from; the range itself when neither is. Null when what is
 * selected there has no place in the patch.
 */
export function sourceRange(range: AbstractRange): AbstractRange | null {
  const from = renderedOf(range.startContainer)
  const to = renderedOf(range.endContainer)
  if (!from && !to) return range
  const start: [Node, number] = [range.startContainer, range.startOffset]
  const end: [Node, number] = [range.endContainer, range.endOffset]
  const first = from && selectedIn(from, start, from === to ? end : undefined)
  const last = from === to ? first : to && selectedIn(to, undefined, end)
  const a = from ? first && rowPoint(from, first.start, false) : start
  const b = to ? last && rowPoint(to, last.end, true) : end
  if (!a || !b) return null
  return new StaticRange({ startContainer: a[0], startOffset: a[1], endContainer: b[0], endOffset: b[1] })
}

/** What was read of each view, for a caller with many ranges: good until the page changes. */
export interface Read {
  leaves: Map<Element, readonly Leaf[]>
  /** Where each of a diff's text nodes starts in its patch. */
  starts: Map<Element, ReadonlyMap<Text, number>>
}
export const newRead = (): Read => ({ leaves: new Map(), starts: new Map() })

function kept<K, V>(map: Map<K, V>, key: K, make: () => V): V {
  const known = map.get(key)
  if (known !== undefined) return known
  const made = make()
  map.set(key, made)
  return made
}

function startsIn(view: Element): Map<Text, number> {
  const out = new Map<Text, number>()
  let total = 0
  for (const node of textNodes(view)) {
    out.set(node, total)
    total += node.length
  }
  return out
}

/** Where a range over a page's text is drawn. */
export interface Shown {
  /** On the words shown, in page order; none when Rendered shows none of them. */
  ranges: readonly Range[]
  /** The text nodes those are in. */
  nodes: readonly Text[]
  /** Whether any of it is in a file shown Rendered. */
  rendered: boolean
}

/** The stretch of a text node that is in a range, or none. */
function partOf(range: Range, node: Text): [number, number] | undefined {
  const from = node === range.startContainer ? range.startOffset : range.comparePoint(node, 0) < 0 ? node.length : 0
  const to = node === range.endContainer ? range.endOffset : range.comparePoint(node, node.length) > 0 ? 0 : node.length
  return to > from ? [from, to] : undefined
}

/**
 * Where a range over `nodes`, a page's text, is drawn: the range itself, but
 * on Rendered's own words where the file it is in is shown Rendered. There it
 * is one range for each unbroken run of its words, so the other version's
 * words between them are left out. A word is the range's when either of its
 * places is; of a line drawn for both versions, the new version's words are.
 */
export function shownRanges(range: Range, nodes: readonly Text[], read: Read = newRead()): Shown {
  const top = range.commonAncestorContainer
  // Most ranges are nowhere near a diff.
  if (!shownFor(range.startContainer) && !shownFor(range.endContainer) && !(top instanceof Node && 'querySelector' in top && (top as ParentNode).querySelector(RENDERED))) {
    return { ranges: [range], nodes, rendered: false }
  }
  const ranges: Range[] = []
  const drawn: Text[] = []
  let rendered = false
  /** The run being gathered: its first and last points. */
  let run: { from: [Text, number]; to: [Text, number] } | undefined
  const flush = () => {
    if (run) {
      const r = range.startContainer.ownerDocument!.createRange()
      r.setStart(...run.from)
      r.setEnd(...run.to)
      ranges.push(r)
    }
    run = undefined
  }
  const add = (node: Text, from: number, to: number) => {
    drawn.push(node)
    if (run && from === 0 && run.to[1] === run.to[0].length) run.to = [node, to]
    else {
      flush()
      run = { from: [node, from], to: [node, to] }
    }
  }
  /** The stretch of the patch covered in the file last met that is shown Rendered. */
  let file: { view: Element; start: number; end: number } | undefined
  const drawFile = () => {
    if (!file) return
    const { view, start, end } = file
    file = undefined
    for (const leaf of kept(read.leaves, view, () => leavesOf(view))) {
      const on = (leaf.copy ? [] : [leaf.at, leaf.old]).flatMap((place) => {
        if (place === undefined) return []
        const from = Math.max(start - place, leaf.skip)
        const to = Math.min(end - place, leaf.length)
        return to > from ? [[from, to] as const] : []
      })
      if (on.length > 0) add(leaf.node, Math.min(...on.map(([from]) => from)), Math.max(...on.map(([, to]) => to)))
      else if (leaf.node.data.trim() !== '') flush()
    }
    flush()
  }
  const [first, last] = [nodes.indexOf(range.startContainer as Text), nodes.indexOf(range.endContainer as Text)]
  for (const node of first < 0 || last < 0 ? nodes : nodes.slice(first, last + 1)) {
    const part = partOf(range, node)
    if (!part) continue
    const view = shownFor(node)
    if (file && file.view !== view) drawFile()
    if (!view) {
      add(node, ...part)
      continue
    }
    rendered = true
    if (!file) flush()
    const diff = view.closest('.diff-view') ?? view
    const at = kept(read.starts, diff, () => startsIn(diff)).get(node) ?? 0
    file = { view, start: file?.start ?? at + part[0], end: at + part[1] }
  }
  drawFile()
  flush()
  return rendered ? { ranges, nodes: drawn, rendered } : { ranges: [range], nodes, rendered: false }
}
