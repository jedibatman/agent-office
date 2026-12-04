import { describe, expect, it } from 'vitest'
import { QUOTE_LIMIT, anchorOf, locate, quoteFits, rangeOf, readAnchor } from './anchor'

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
})
