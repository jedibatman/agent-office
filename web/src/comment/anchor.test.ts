import { describe, expect, it } from 'vitest'
import { h, nextTick, render } from 'vue'
import { QUOTE_LIMIT, anchorOf, locate, quoteFits, rangeOf, readAnchor, walk } from './anchor'
import CodeView from '../code/CodeView.vue'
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
