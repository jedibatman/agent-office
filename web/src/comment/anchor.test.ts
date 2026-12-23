import { describe, expect, it } from 'vitest'
import { h, nextTick, render } from 'vue'
import {
  type Anchor,
  QUOTE_LIMIT,
  anchorOf,
  itemNow,
  locate,
  placeOfThread,
  quoteFits,
  rangeOf,
  readAnchor,
  readTexts,
  selectionAnchor,
  walk,
} from './anchor'
import { type Item, itemKey, itemsOf } from './items'
import type { Root } from './roots'
import CodeView from '../code/CodeView.vue'
import DiffView from '../code/DiffView.vue'
import type { PageType } from '../types'
import ReportChart from '../report/chart/ReportChart.vue'
import type { ChartSpec, Series } from '../report/chart/spec'

type Child = Node | string

function el(tag: string, ...children: Child[]): HTMLElement {
  const e = document.createElement(tag)
  e.append(...children)
  return e
}

/**
 * A report as the shadow root holds it:
 * `<h2>Ti😀tle</h2>` `\n` `<p>One <em>two</em> three</p>` `<p>é😀z</p>`.
 * Its text, in UTF-16 units: "Ti😀tle" (7) "\n" (1) "One " (4) "two" (3) " three" (6) "é😀z" (4).
 */
function report(): { root: ShadowRoot; h2: HTMLElement; p1: HTMLElement; em: HTMLElement; p2: HTMLElement } {
  const host = document.createElement('div')
  document.body.append(host)
  const root = host.attachShadow({ mode: 'open' })
  const h2 = el('h2', 'Ti😀tle')
  const em = el('em', 'two')
  const p1 = el('p', 'One ', em, ' three')
  const p2 = el('p', 'é😀z')
  root.append(h2, '\n', p1, p2)
  return { root, h2, p1, em, p2 }
}

const TEXT = 'Ti😀tle\nOne two threeé😀z'

function staticRange(startContainer: Node, startOffset: number, endContainer: Node, endOffset: number): StaticRange {
  return new StaticRange({ startContainer, startOffset, endContainer, endOffset })
}

describe('report anchors', () => {
  it('offsets_count_utf16_units_over_text_nodes', () => {
    const { root, h2, p1, em, p2 } = report()
    // The emoji is two UTF-16 units.
    const title = h2.firstChild as Text
    expect(anchorOf(root, staticRange(title, 4, title, 7))).toEqual({ start: 4, end: 7, quote: 'tle' })
    // Across text nodes and elements: from inside "One " to inside "three".
    const one = p1.firstChild as Text
    const three = p1.lastChild as Text
    expect(anchorOf(root, staticRange(one, 2, three, 3))).toEqual({ start: 10, end: 18, quote: 'e two th' })
    // Element boundaries count the text before the child they point at.
    expect(anchorOf(root, staticRange(p1, 1, p1, 2))).toEqual({ start: 12, end: 15, quote: 'two' })
    expect(anchorOf(root, staticRange(em, 0, em, 1))).toEqual({ start: 12, end: 15, quote: 'two' })
    // The end of an element, and the root itself as a container.
    expect(anchorOf(root, staticRange(p2, 0, p2, 1))).toEqual({ start: 21, end: 25, quote: 'é😀z' })
    expect(anchorOf(root, staticRange(root, 0, root, root.childNodes.length))).toEqual({ start: 0, end: 25, quote: TEXT })
    expect(TEXT.length).toBe(25)
    // A range outside the report offers nothing.
    const outside = document.createTextNode('elsewhere')
    document.body.append(outside)
    expect(anchorOf(root, staticRange(outside, 0, outside, 4))).toBeNull()
    expect(anchorOf(root, staticRange(outside, 0, three, 2))).toBeNull()
  })

  it('range_of_round_trips_anchor_of', () => {
    const { root } = report()
    for (const [start, end] of [
      [0, 0],
      [0, 25],
      [2, 4],
      [4, 7],
      [7, 8],
      [8, 12],
      [10, 18],
      [12, 15],
      [21, 25],
      [25, 25],
    ] as const) {
      const range = rangeOf(root, start, end)
      expect(range, `${start}-${end}`).not.toBeNull()
      expect(range?.toString()).toBe(TEXT.slice(start, end))
      expect(anchorOf(root, range as Range)).toEqual({ start, end, quote: TEXT.slice(start, end) })
    }
    // Offsets past the text, or backwards, have no range.
    expect(rangeOf(root, 0, 26)).toBeNull()
    expect(rangeOf(root, 5, 4)).toBeNull()
    expect(rangeOf(root, -1, 2)).toBeNull()
  })

  it('quote_limit_counts_scalar_values', () => {
    expect(QUOTE_LIMIT).toBe(500)
    // 500 emoji are 1,000 UTF-16 units but 500 characters as M1 counts them.
    const emoji = '😀'.repeat(500)
    expect(emoji.length).toBe(1000)
    expect(quoteFits(emoji)).toBe(true)
    expect(quoteFits(`${emoji}a`)).toBe(false)
    expect(quoteFits('a'.repeat(500))).toBe(true)
    expect(quoteFits('a'.repeat(501))).toBe(false)
    expect(quoteFits('')).toBe(true)
  })

  it('locate_falls_back_to_nearest_quote', () => {
    // "ab x ab" then "y " <em>a</em> "b": the text is "ab x aby ab", with "ab" at 0, 5 and 9 (the last across the em).
    const host = document.createElement('div')
    document.body.append(host)
    const root = host.attachShadow({ mode: 'open' })
    root.append(el('p', 'ab x ab'), el('p', 'y ', el('em', 'a'), 'b'))
    const at = (start: number, end: number, quote: string) => {
      const range = locate(root, { start, end, quote })
      return range ? anchorOf(root, range) : null
    }
    // Offsets that still hold the quote are used as they are.
    expect(at(5, 7, 'ab')).toEqual({ start: 5, end: 7, quote: 'ab' })
    expect(at(0, 2, 'ab')).toEqual({ start: 0, end: 2, quote: 'ab' })
    // Stale offsets: the occurrence nearest the old start, across element boundaries too.
    expect(at(4, 6, 'ab')).toEqual({ start: 5, end: 7, quote: 'ab' })
    expect(at(8, 10, 'ab')).toEqual({ start: 9, end: 11, quote: 'ab' })
    expect(locate(root, { start: 8, end: 10, quote: 'ab' })?.toString()).toBe('ab')
    expect(at(100, 102, 'ab')).toEqual({ start: 9, end: 11, quote: 'ab' })
    expect(at(1, 3, 'ab')).toEqual({ start: 0, end: 2, quote: 'ab' })
    expect(at(0, 4, 'aby a')).toEqual({ start: 5, end: 10, quote: 'aby a' })
    // A quote that isn't there, or an empty one, has no place.
    expect(locate(root, { start: 0, end: 2, quote: 'zz' })).toBeNull()
    expect(locate(root, { start: 0, end: 0, quote: '' })).toBeNull()
    expect(locate(root, { start: 3, end: 3, quote: '' })).toBeNull()
  })

  it('locate_reads_a_walk_taken_once', () => {
    const host = document.createElement('div')
    document.body.append(host)
    const root = host.attachShadow({ mode: 'open' })
    const second = el('p', 'y ', el('em', 'a'), 'b')
    root.append(el('p', 'ab x ab'), second)
    // One walk of the report's text serves every comment, with the same results as walking each time.
    const walked = walk(root)
    expect(walked.text).toBe('ab x aby ab')
    for (const anchor of [
      { start: 5, end: 7, quote: 'ab' },
      { start: 8, end: 10, quote: 'ab' },
      { start: 0, end: 4, quote: 'aby a' },
      { start: 0, end: 2, quote: 'zz' },
    ]) {
      const once = locate(root, anchor, walked)
      const each = locate(root, anchor)
      expect(once && anchorOf(root, once), JSON.stringify(anchor)).toEqual(each && anchorOf(root, each))
    }
    // It reads the walk it is given, not the root's text again.
    const nodes = walked.nodes.filter((n) => second.contains(n))
    const range = locate(root, { start: 0, end: 2, quote: 'ab' }, { nodes, text: nodes.map((n) => n.data).join('') })
    expect(range && second.contains(range.startContainer)).toBe(true)
  })

  it('read_anchor_checks_shape', () => {
    expect(readAnchor({ start: 1, end: 4, quote: 'abc' })).toEqual({ start: 1, end: 4, quote: 'abc' })
    // Only the three fields are kept.
    expect(readAnchor({ start: 0, end: 0, quote: '', extra: true })).toEqual({ start: 0, end: 0, quote: '' })
    for (const bad of [
      null,
      undefined,
      'quote',
      42,
      [],
      { start: 1, end: 4 },
      { start: '1', end: 4, quote: 'a' },
      { start: 1, end: null, quote: 'a' },
      { start: 1, end: 4, quote: 5 },
    ]) {
      expect(readAnchor(bad), JSON.stringify(bad) ?? 'undefined').toBeUndefined()
    }
  })

  it('anchor_offsets_skip_chart_text', async () => {
    // A paragraph, a chart drawn into its host (tick labels, an open table), then another paragraph.
    const host = document.createElement('div')
    document.body.append(host)
    const root = host.attachShadow({ mode: 'open' })
    const first = 'First paragraph.'
    const p1 = el('p', first)
    const chart = document.createElement('div')
    chart.setAttribute('data-ao-chart', '')
    const p2 = el('p', 'Second paragraph here.')
    root.append(p1, chart, p2)
    const spec: ChartSpec = {
      id: 'loss',
      type: 'line',
      title: 'Training Loss',
      x: { scale: 'linear' },
      y: { scale: 'linear' },
      series: [{ name: 'train', y: [3, 2, 1] }],
    }
    const draw = (series: Series[]) => render(h(ReportChart, { spec, series, interactive: true, index: 0 }), chart)
    draw(spec.series)
    chart.querySelector<HTMLButtonElement>('.ao-chart-toggle')?.click()
    await nextTick()
    expect(chart.querySelectorAll('svg text').length).toBeGreaterThan(0)
    expect(chart.querySelectorAll('table td').length).toBeGreaterThan(0)
    expect(chart.textContent).toMatch(/\d/)

    // The second paragraph's first word starts where the first paragraph's text ends.
    const second = p2.firstChild as Text
    const anchor = anchorOf(root, staticRange(second, 0, second, 6))
    expect(anchor).toEqual({ start: first.length, end: first.length + 6, quote: 'Second' })
    if (!anchor) return

    // The chart redraws with more points and a second series: the anchor still selects the word.
    draw([
      { name: 'train', y: [3, 2, 1, 0.5, 0.25, 0.125] },
      { name: 'validation', y: [3.5, 2.5, 1.5, 1, 0.75, 0.5] },
    ])
    await nextTick()
    expect(chart.querySelectorAll('table td').length).toBeGreaterThan(6)
    expect(rangeOf(root, anchor.start, anchor.end)?.toString()).toBe('Second')
    expect(locate(root, anchor)?.toString()).toBe('Second')

    // A range across the chart counts only report text; one that starts or ends in the chart has no anchor.
    const firstText = p1.firstChild as Text
    expect(anchorOf(root, staticRange(firstText, 6, second, 6))).toEqual({
      start: 6,
      end: first.length + 6,
      quote: 'paragraph.Second',
    })
    const cell = chart.querySelector('td')?.firstChild
    expect(cell).toBeTruthy()
    if (!cell) return
    expect(anchorOf(root, staticRange(firstText, 0, cell, 1))).toBeNull()
    expect(anchorOf(root, staticRange(cell, 0, second, 3))).toBeNull()
    expect(anchorOf(root, staticRange(chart, 0, second, 3))).toBeNull()
    expect(anchorOf(root, staticRange(firstText, 0, chart, 0))).toBeNull()
    render(null, chart)
  })

  it('anchor_offsets_skip_code_view_parts', async () => {
    // A paragraph, a 45-line fence drawn as a folded code view in its host, then another paragraph.
    const host = document.createElement('div')
    document.body.append(host)
    const root = host.attachShadow({ mode: 'open' })
    const first = 'First paragraph.'
    const code = `${Array.from({ length: 45 }, (_, i) => `line ${i + 1}`).join('\n')}\n`
    const p1 = el('p', first)
    const fence = document.createElement('div')
    fence.setAttribute('data-ao-code', '')
    const p2 = el('p', 'Second paragraph here.')
    root.append(p1, fence, p2)
    render(h(CodeView, { code, numbers: false, interactive: true }), fence)
    await nextTick()
    expect(fence.querySelector('[data-ao-fold]')?.getAttribute('hidden')).toBe('until-found')
    // The view adds text of its own (Copy, Show All), all inside `[data-ao-ui]`.
    expect(fence.textContent).toContain('Copy')
    expect(fence.textContent).toContain('Show all 45 lines')

    // The second paragraph's first word starts after the first paragraph and the fence's text, and nothing else.
    const second = p2.firstChild as Text
    const anchor = anchorOf(root, staticRange(second, 0, second, 6))
    expect(anchor).toEqual({ start: first.length + code.length, end: first.length + code.length + 6, quote: 'Second' })
    if (!anchor) return
    expect(rangeOf(root, anchor.start, anchor.end)?.toString()).toBe('Second')

    // A line inside the fold is anchored by its place in the code.
    const at = first.length + code.indexOf('line 30')
    expect(rangeOf(root, at, at + 7)?.toString()).toBe('line 30')

    // A range that starts or ends on the view's parts has no anchor.
    const copy = fence.querySelector('.code-copy')?.firstChild
    const toggle = fence.querySelector('.code-show-all')?.firstChild
    expect(copy && toggle).toBeTruthy()
    if (!copy || !toggle) return
    const firstText = p1.firstChild as Text
    expect(anchorOf(root, staticRange(firstText, 0, copy, 2))).toBeNull()
    expect(anchorOf(root, staticRange(toggle, 0, second, 3))).toBeNull()
    // One across the whole view counts only the code.
    expect(anchorOf(root, staticRange(firstText, 6, second, 6))?.quote).toBe(`paragraph.${code}Second`)
    render(null, fence)
  })
})

/** An element marked as an item, or as one of its parts. */
function marked(tag: string, marks: { item?: Item; part?: string }, ...children: Child[]): HTMLElement {
  const e = el(tag, ...children)
  if (marks.item) e.setAttribute('data-ao-item', itemKey(marks.item))
  if (marks.part) e.setAttribute('data-ao-part', marks.part)
  return e
}

/** A page's article holding `children`, as a root. */
function article(...children: Child[]): Root {
  const node = el('article', ...children)
  document.body.append(node)
  return { node, host: node, body: false }
}

/** A report's body holding `children`, as a root, in its host. */
function body(...children: Child[]): Root {
  const host = document.createElement('div')
  document.body.append(host)
  const node = host.attachShadow({ mode: 'open' })
  node.append(...children)
  return { node, host, body: true }
}

const items = (type: PageType, data: Record<string, unknown>, state: Record<string, unknown> = {}) =>
  itemsOf({ page_type: type, data, state })

const DISK: Item = { kind: 'option', of: 'cache', id: 'disk' }
const CACHE = {
  summary: 'One choice.',
  questions: [
    {
      id: 'cache',
      title: 'Where?',
      options: [{ id: 'disk', name: 'On Disk', summary: 'It survives.', cons: ['Needs clean-up', 'Slow 😀 start'] }],
    },
  ],
}

describe('item anchors', () => {
  it('part_offsets_count_only_the_part', () => {
    const name = marked('span', { part: 'name' }, 'On Disk')
    const summary = marked('div', { part: 'summary' }, el('p', 'It ', el('em', 'survives'), '.'))
    const one = marked('li', { part: 'cons' }, 'Needs clean-up')
    const two = marked('li', { part: 'cons' }, 'Slow 😀 start')
    const label = el('p', 'Cons')
    const root = article(
      el('h1', 'A Title'),
      marked('div', { item: DISK }, el('label', name), summary, label, el('ul', one, two)),
      // The same item drawn again: only its first element counts.
      marked('div', { item: DISK }, marked('span', { part: 'name' }, 'On Disk')),
    )
    const texts = readTexts([root])
    const list = items('options', CACHE)
    const at = (a: Node, from: number, b: Node, to: number) => selectionAnchor(texts, list, staticRange(a, from, b, to))
    const text = (e: Element, n = 0) => e.childNodes[n] as Text

    // Same-named parts are one text, in document order; the emoji is two UTF-16 units.
    expect(at(text(two), 5, text(two), 7)?.anchor).toEqual({ item: DISK, part: 'cons', start: 19, end: 21, quote: '😀' })
    const both = at(text(one), 6, text(two), 4)
    expect(both?.anchor).toEqual({ item: DISK, part: 'cons', start: 6, end: 18, quote: 'clean-upSlow' })
    expect(both?.range.toString()).toBe('clean-upSlow')
    // White space at either end is left out, as is the next block a triple-click ends in.
    const p = summary.firstChild as Element
    expect(at(text(p), 2, label, 0)?.anchor).toEqual({ item: DISK, part: 'summary', start: 3, end: 12, quote: 'survives.' })
    // Across parts, the first part's words alone, whichever way the label between them reads.
    const cut = at(text(p.querySelector('em')!), 0, text(one), 5)
    expect(cut?.anchor).toEqual({ item: DISK, part: 'summary', start: 3, end: 12, quote: 'survives.' })
    expect(cut?.range.toString()).toBe('survives.')
    // Text that isn't marked, at either end, offers nothing; nor does the item drawn again.
    expect(at(text(label), 0, text(label), 4)).toBeNull()
    expect(at(text(p), 0, text(label), 4)).toBeNull()
    expect(at(text(root.host.querySelector('h1')!), 0, text(name), 2)).toBeNull()
    const again = root.host.querySelectorAll('[data-ao-part="name"]')[1]!
    expect(at(text(again), 0, text(again), 7)).toBeNull()
    // Only the page's own items: a key the page doesn't have names nothing.
    expect(selectionAnchor(texts, items('options', { questions: [] }), staticRange(text(name), 0, text(name), 7))).toBeNull()
  })

  it('selection_between_a_report_and_its_summary_keeps_the_first', () => {
    const report = body(el('p', 'Body words.'), '\n', el('p', 'More.'))
    const summary = marked('div', { item: { kind: 'summary' }, part: 'summary' }, 'One choice.')
    const after = marked('p', { item: DISK, part: 'name' }, 'On Disk')
    const root = article(summary, report.host, after)
    const texts = readTexts([root, report])
    const list = items('options', CACHE)
    const p = report.node.querySelector('p')!
    expect(selectionAnchor(texts, list, staticRange(summary.firstChild!, 4, p.firstChild!, 4))?.anchor).toEqual({
      item: { kind: 'summary' },
      part: 'summary',
      start: 4,
      end: 11,
      quote: 'choice.',
    })
    expect(selectionAnchor(texts, list, staticRange(p.firstChild!, 5, after.firstChild!, 2))?.anchor).toEqual({
      start: 5,
      end: 17,
      quote: 'words.\nMore.',
    })
    // Within the body, nothing is trimmed: as report comments have always been.
    expect(selectionAnchor(texts, list, staticRange(p.firstChild!, 4, p.firstChild!, 11))?.anchor).toEqual({ start: 4, end: 11, quote: ' words.' })
  })

  it('place_is_strict_across_versions_and_on_live_text', () => {
    const name = marked('span', { part: 'name' }, 'On Disk')
    const summary = marked('div', { part: 'summary' }, 'ab x ab')
    const step: Item = { kind: 'step', id: 'build' }
    const detail = marked('div', { part: 'detail' }, 'ab x ab')
    const option = marked('div', { item: DISK }, name, summary)
    const root = article(option, marked('div', { item: step }, detail))
    const report = body(el('p', 'ab x ab, once'))
    const data = { questions: [{ id: 'cache', title: 'Where?', options: [{ id: 'disk', name: 'On Disk', summary: 'ab x ab', cost: '1 h' }] }] }
    const list = [...items('options', data), ...items('checks', {}, { order: [], steps: { build: { name: 'Build', state: 'pass', detail: 'ab x ab' } } })]
    const texts = readTexts([root, report])
    const place = (anchor: Anchor, version = 1) => {
      const p = placeOfThread({ anchor, version }, list, texts, 2)
      return p.kind === 'placed' ? (p.range ? `placed ${p.range.startOffset}` : 'item') : p.kind
    }
    const on = (item: Item, part: string, start: number, quote: string): Anchor => ({ item, part, start, end: start + quote.length, quote })

    // On its own version, published text keeps the nearest occurrence; from another version it doesn't guess.
    expect(place(on(DISK, 'summary', 4, 'ab'), 2)).toBe('placed 5')
    expect(place(on(DISK, 'summary', 4, 'ab'), 1)).toBe('outdated')
    expect(place(on(DISK, 'summary', 5, 'ab'), 1)).toBe('placed 5')
    expect(place(on(DISK, 'summary', 0, 'x'), 1)).toBe('placed 3')
    // Live text never guesses, on its own version either.
    expect(place(on(step, 'detail', 4, 'ab'), 2)).toBe('outdated')
    expect(place(on(step, 'detail', 0, 'x'), 2)).toBe('placed 3')
    // A report's body follows the same rules.
    expect(place({ start: 4, end: 6, quote: 'ab' }, 2)).toBe('placed 5')
    expect(place({ start: 4, end: 6, quote: 'ab' }, 1)).toBe('outdated')
    expect(place({ start: 0, end: 4, quote: 'once' }, 1)).toBe('placed 9')
    // On the whole item; a part the item no longer has; an item the version doesn't have.
    expect(place({ item: DISK, quote: 'An old name' }, 1)).toBe('item')
    expect(place(on(DISK, 'cons', 0, 'Slow'), 1)).toBe('outdated')
    expect(place(on({ kind: 'option', of: 'cache', id: 'gone' }, 'name', 0, 'Gone'), 1)).toBe('gone')
    // In the page's data but not drawn: a part, then the whole item.
    expect(place(on(DISK, 'cost', 0, '1 h'), 1)).toBe('hidden')
    option.remove()
    const without = readTexts([root, report])
    expect(placeOfThread({ anchor: on(DISK, 'summary', 5, 'ab'), version: 1 }, list, without, 2).kind).toBe('hidden')
    expect(placeOfThread({ anchor: { item: DISK, quote: 'On Disk' }, version: 1 }, list, without, 2).kind).toBe('hidden')
  })

  it('carried_quote_never_joins_two_cells', () => {
    const table: Item = { kind: 'block', id: 't' }
    const place = (cells: string[], start: number, quote: string, version = 1) => {
      const root = article(marked('table', { item: table }, el('tr', ...cells.map((c) => marked('td', { part: 'cells' }, c)))))
      const list = items('blocks', { blocks: [{ type: 'table', id: 't', columns: cells, rows: [] }] })
      const anchor = { item: table, part: 'cells', start, end: start + quote.length, quote }
      const p = placeOfThread({ anchor, version }, list, readTexts([root]), 2)
      return p.kind === 'placed' && p.range ? `placed ${p.range.toString()}` : p.kind
    }
    // "12" was one cell; now a "1" and a "2" stand side by side.
    expect(place(['a', '1', '2'], 0, '12')).toBe('outdated')
    // In one cell, wherever that is now, up to the cell's very end.
    expect(place(['a', '12', 'b'], 0, '12')).toBe('placed 12')
    expect(place(['a', '12'], 0, '12')).toBe('placed 12')
    // Selected across two cells, and both still where they were.
    expect(place(['a', '1', '2'], 1, '12')).toBe('placed 12')
    // On its own version it is where it was made, or nearest to it.
    expect(place(['a', '1', '2'], 0, '12', 2)).toBe('placed 12')
  })

  it('whole_block_by_position_keeps_only_its_own_name', () => {
    const texts = (...bodies: string[]) => ({ blocks: bodies.map((body) => ({ type: 'text', body })) })
    const at = (path: number[]): Item => ({ kind: 'block', type: 'text', path })
    const place = (bodies: string[], anchor: Anchor, version = 1) => {
      const root = article(...bodies.map((body, i) => marked('div', { item: at([i]) }, marked('p', { part: 'body' }, body))))
      return placeOfThread({ anchor, version }, items('blocks', texts(...bodies)), readTexts([root]), 2)
    }
    const whole = { item: at([0]), quote: 'The plan.' }
    expect(place(['The plan.', 'More.'], whole).kind).toBe('placed')
    // Another block has its place now: the comment is on neither, and that block's marker says so.
    const moved = place(['New here.', 'The plan.'], whole)
    expect(moved.kind).toBe('outdated')
    expect(moved.kind === 'outdated' && moved.element?.textContent).toBe('New here.')
    // On the version it was made on there is nothing to doubt.
    expect(place(['New here.'], whole, 2).kind).toBe('placed')
  })

  it('item_now_finds_what_a_version_moved', () => {
    const plan = (...headings: string[]) => items('plan', { sections: headings.map((heading) => ({ heading, body: 'x' })), questions: [] })
    const section = (index: number, heading: string): Item => ({ kind: 'section', index, heading })
    expect(itemNow(section(0, 'Gate'), 'Gate', plan('New', 'Gate'))?.item).toEqual(section(1, 'Gate'))
    expect(itemNow(section(0, 'Gate'), 'Gate', plan('New'))).toBeUndefined()

    const blocks = (...bodies: string[]) => items('blocks', { blocks: bodies.map((body) => ({ type: 'text', body })) })
    const block = (at: number): Item => ({ kind: 'block', type: 'text', path: [at] })
    // By its name where another block has its place, else by its place: renamed, or one of several alike.
    expect(itemNow(block(0), 'One.', blocks('New.', 'One.'))?.item).toEqual(block(1))
    expect(itemNow(block(0), 'One.', blocks('Won.', 'Two.'))?.item).toEqual(block(0))
    expect(itemNow(block(0), 'One.', blocks('New.', 'One.', 'One.'))?.item).toEqual(block(0))
    expect(itemNow(block(0), 'One.', blocks('One.', 'One.'))?.item).toEqual(block(0))
  })

  it('section_matches_by_heading_then_position', () => {
    const sections = (...of: [string, string][]) => {
      const root = article(
        ...of.map(([heading, text], index) =>
          marked('section', { item: { kind: 'section', index, heading } }, marked('h2', { part: 'heading' }, heading), marked('div', { part: 'body' }, text)),
        ),
      )
      const list = items('plan', { sections: of.map(([heading, body]) => ({ heading, body })), questions: [] })
      return (index: number, heading: string) => {
        const p = placeOfThread(
          { anchor: { item: { kind: 'section', index, heading }, part: 'body', start: 0, end: 3, quote: 'the' }, version: 1 },
          list,
          readTexts([root]),
          2,
        )
        return p.kind === 'placed' && p.range ? (p.range.startContainer as Text).data : p.kind
      }
    }
    // The only one with its heading, wherever it moved to.
    const moved = sections(['New', 'other words'], ['Gate', 'the gate'])
    expect(moved(0, 'Gate')).toBe('the gate')
    expect(moved(0, 'Cut')).toBe('gone')
    // Among several, the one at its index; none there is none.
    const twice = sections(['Check', 'the first'], ['Gate', 'the gate'], ['Check', 'the second'])
    expect(twice(2, 'Check')).toBe('the second')
    expect(twice(0, 'Check')).toBe('the first')
    expect(twice(1, 'Check')).toBe('gone')
  })

  it('code_line_comes_from_the_selected_rows', async () => {
    const source = 'let a = 1\nlet b = 2\nlet c = 3\n'
    const patch = [
      'diff --git a/web/app.ts b/web/app.ts',
      '--- a/web/app.ts',
      '+++ b/web/app.ts',
      '@@ -10,3 +10,4 @@',
      ' keep one',
      '-old two',
      '+new two',
      '+new three',
      ' keep four',
      'diff --git a/gone.ts b/gone.ts',
      'deleted file mode 100644',
      '--- a/gone.ts',
      '+++ /dev/null',
      '@@ -1,2 +0,0 @@',
      '-gone one',
      '-gone two',
      '',
    ].join('\n')
    const code: Item = { kind: 'block', id: 'code' }
    const diff: Item = { kind: 'block', id: 'diff' }
    const plain: Item = { kind: 'block', id: 'plain' }
    const hosts = [code, diff, plain].map((item) => marked('div', { item }))
    const root = article(...hosts)
    render(h(CodeView, { code: source, numbers: true, interactive: true, 'data-ao-part': 'source' }), hosts[0]!)
    render(h(DiffView, { patch, interactive: true, 'data-ao-part': 'patch' }), hosts[1]!)
    render(h(DiffView, { patch: 'not a\npatch', interactive: true, 'data-ao-part': 'patch' }), hosts[2]!)
    await nextTick()
    const list = items('blocks', {
      blocks: [
        { type: 'code', id: 'code', language: 'js', source },
        { type: 'diff', id: 'diff', patch },
        { type: 'diff', id: 'plain', patch: 'not a\npatch' },
      ],
    })
    const texts = readTexts([root])
    const pick = (item: Item, part: string, from: string, to = from) => {
      const { nodes, text } = texts.part(itemKey(item), part)!
      const start = text.indexOf(from)
      const range = rangeOf(root.node, start, text.indexOf(to, start) + to.length, nodes)!
      return selectionAnchor(texts, list, range)?.anchor
    }
    // The view's text is the source, and the patch, exactly.
    expect(texts.part(itemKey(code), 'source')?.text).toBe(source)
    expect(texts.part(itemKey(diff), 'patch')?.text).toBe(patch)
    expect(pick(code, 'source', 'b = 2')).toEqual({ item: code, part: 'source', start: 14, end: 19, quote: 'b = 2', code: { line: 2 } })
    expect(pick(code, 'source', 'a = 1', 'let c')?.code).toEqual({ line: 1, last: 3 })
    // A line break at the end doesn't reach the next line.
    expect(pick(code, 'source', 'a = 1\n')?.code).toEqual({ line: 1 })

    // A removed line counts on the old side, any other on the new.
    expect(pick(diff, 'patch', 'keep one')?.code).toEqual({ file: 'web/app.ts', side: 'new', line: 10 })
    expect(pick(diff, 'patch', 'old two')?.code).toEqual({ file: 'web/app.ts', side: 'old', line: 11 })
    expect(pick(diff, 'patch', 'new two', 'keep four')?.code).toEqual({ file: 'web/app.ts', side: 'new', line: 11, last: 13 })
    expect(pick(diff, 'patch', 'gone one', 'gone two')?.code).toEqual({ file: 'gone.ts', side: 'old', line: 1, last: 2 })
    // One that ends on the other side, or in another file, says only where it starts.
    expect(pick(diff, 'patch', 'old two', 'new two')?.code).toEqual({ file: 'web/app.ts', side: 'old', line: 11 })
    expect(pick(diff, 'patch', 'keep four', 'gone one')?.code).toEqual({ file: 'web/app.ts', side: 'new', line: 13 })
    // A hunk's own line has no number, and a patch that doesn't parse is lines of text.
    expect(pick(diff, 'patch', '@@ -10,3 +10,4 @@')).not.toHaveProperty('code')
    expect(pick(plain, 'patch', 'patch')?.code).toEqual({ line: 2 })
    // A hunk can count from line 0, which no comment may name.
    const zero: Item = { kind: 'block', id: 'zero' }
    const lines = 'diff --git a/z.ts b/z.ts\n--- a/z.ts\n+++ b/z.ts\n@@ -0,2 +0,3 @@\n nought\n+one\n two\n'
    const host = marked('div', { item: zero })
    root.node.append(host)
    render(h(DiffView, { patch: lines, interactive: true, 'data-ao-part': 'patch' }), host)
    await nextTick()
    const read = readTexts([root])
    const { nodes, text } = read.part(itemKey(zero), 'patch')!
    const codeOf = (from: string, to: string) => {
      const range = rangeOf(root.node, text.indexOf(from), text.indexOf(to) + to.length, nodes)!
      return selectionAnchor(read, items('blocks', { blocks: [{ type: 'diff', id: 'zero', patch: lines }] }), range)?.anchor
    }
    expect(codeOf('nought', 'nought')?.quote).toBe('nought')
    expect(codeOf('nought', 'nought')).not.toHaveProperty('code')
    expect(codeOf('nought', 'two')).not.toHaveProperty('code')
    expect(codeOf('one', 'two')?.code).toEqual({ file: 'z.ts', side: 'new', line: 1, last: 2 })
    for (const host of hosts) render(null, host)
  })

  it('read_anchor_reads_an_item', () => {
    const whole = { item: DISK, quote: 'On Disk' }
    const words = { item: DISK, part: 'name', start: 0, end: 2, quote: 'On' }
    const line = { item: { kind: 'block', id: 'a' }, part: 'patch', start: 0, end: 1, quote: 'a', code: { file: 'a.ts', side: 'new', line: 2, last: 4 } }
    for (const good of [whole, words, line]) expect(readAnchor(good)).toEqual(good)
    for (const bad of [
      { item: { kind: 'status' }, quote: 'On' },
      { item: DISK },
      { ...words, end: undefined },
      { ...words, part: undefined },
      { ...words, start: '0' },
      { ...line, code: { line: '2' } },
      { ...line, code: { file: 'a.ts', side: 'both', line: 2 } },
    ]) {
      expect(readAnchor(bad), JSON.stringify(bad)).toBeUndefined()
    }
  })
})
