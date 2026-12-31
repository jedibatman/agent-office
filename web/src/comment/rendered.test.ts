import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import DiffView from '../code/DiffView.vue'
import { rangeOf } from './anchor'
import { shownRanges, sourceRange } from './rendered'
import { textNodes } from './text'

/** A git diff of `path` whose single hunk is `body`. */
function file(body: string[], path = 'a.md'): string {
  const old = body.filter((l) => l[0] !== '+').length
  const now = body.filter((l) => l[0] !== '-').length
  return [`diff --git a/${path} b/${path}`, `--- a/${path}`, `+++ b/${path}`, `@@ -1,${old} +1,${now} @@`, ...body, ''].join('\n')
}

/** The patch drawn, with each Markdown file shown Rendered. */
async function draw(patch: string, split = false): Promise<HTMLElement> {
  const w = mount(DiffView, { props: { patch, interactive: true }, attachTo: document.body })
  for (const b of w.findAll('.diff-rendered-toggle')) await b.trigger('click')
  if (split) for (const b of w.findAll('.diff-split-toggle')) await b.trigger('click')
  return w.find('.diff-view').element as HTMLElement
}

/** The drawn text node that holds `text`, the `nth` one that can be selected, and where it starts there. */
function drawn(view: HTMLElement, text: string, nth = 0): [Text, number] {
  const walker = document.createTreeWalker(view.querySelector('.diff-rendered')!, NodeFilter.SHOW_TEXT)
  let left = nth
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    // Split draws unchanged blocks twice; the copy on the left is inert.
    if (node.parentElement!.closest('[inert]')) continue
    const at = node.nodeValue!.indexOf(text)
    if (at >= 0 && left-- === 0) return [node as Text, at]
  }
  throw new Error(`no ${text}`)
}

/** A selection from the start of `from` to the end of `to` in Rendered. */
function select(view: HTMLElement, from: string, to = from, [n, m] = [0, 0]): StaticRange {
  const [a, i] = drawn(view, from, n)
  const [b, j] = drawn(view, to, m)
  return new StaticRange({ startContainer: a, startOffset: i, endContainer: b, endOffset: j + to.length })
}

/** What a range on the rows says, and where that is in the patch. */
function read(view: HTMLElement, range: AbstractRange | null): { quote: string; start: number } | null {
  if (!range) return null
  const nodes = textNodes(view)
  const at = (container: Node, offset: number) => {
    const i = nodes.indexOf(container as Text)
    expect(i, 'an end on the rows').toBeGreaterThanOrEqual(0)
    return nodes.slice(0, i).reduce((n, t) => n + t.length, 0) + offset
  }
  const start = at(range.startContainer, range.startOffset)
  const text = nodes.map((n) => n.data).join('')
  return { start, quote: text.slice(start, at(range.endContainer, range.endOffset)) }
}

const painted = (view: HTMLElement, patch: string, quote: string, from = 0) => {
  const start = patch.indexOf(quote, from)
  const range = rangeOf(view, start, start + quote.length)!
  const shown = shownRanges(range, textNodes(view))
  return { ...shown, texts: shown.ranges.map((r) => r.toString()) }
}

afterEach(() => document.body.replaceChildren())

const WORDS = file(['-Lasts **30 days**, then ends.', '+Lasts **14 days**, then ends.'])

describe('sourceRange', () => {
  it('rendered_selection_quotes_the_new_version', async () => {
    const view = await draw(WORDS)
    const line = WORDS.indexOf('+Lasts')
    expect(read(view, sourceRange(select(view, '14', ' days')))).toEqual({ quote: '14 days', start: line + 9 })
    // Across a removed word and bold text: the new line's own text, asterisks included.
    expect(read(view, sourceRange(select(view, 'Lasts', 'then')))).toEqual({ quote: 'Lasts **14 days**, then', start: line + 1 })
    // Starting on the removed word: the new words of the selection.
    expect(read(view, sourceRange(select(view, '30', ' days')))).toEqual({ quote: '14 days', start: line + 9 })
    // Part of a word.
    const [node, at] = drawn(view, 'Lasts')
    const part = new StaticRange({ startContainer: node, startOffset: at + 1, endContainer: node, endOffset: at + 3 })
    expect(read(view, sourceRange(part))).toEqual({ quote: 'as', start: line + 2 })
  })

  it('rendered_removed_words_quote_the_old_line', async () => {
    const view = await draw(WORDS)
    expect(read(view, sourceRange(select(view, '30')))).toEqual({ quote: '30', start: WORDS.indexOf('30') })
    // Split's old column quotes the old line, unchanged words included.
    const split = await draw(WORDS, true)
    expect(read(split, sourceRange(select(split, 'Lasts', ' days')))).toEqual({ quote: 'Lasts **30 days', start: WORDS.indexOf('Lasts') })
  })

  it('table cells and code lines', async () => {
    const patch = file([' | a | b |', ' |---|---|', '-| x | 1 |', '+| x | 2 |', ' ', '+```sh', '+ls', '+cd web', '+```'])
    const view = await draw(patch)
    expect(read(view, sourceRange(select(view, '2')))).toEqual({ quote: '2', start: patch.indexOf('| 2 |') + 2 })
    expect(read(view, sourceRange(select(view, 'ls', 'cd')))).toEqual({ quote: 'ls\n+cd', start: patch.indexOf('+ls') + 1 })
    // The line break that ends a row of code isn't part of the line.
    const [row] = drawn(view, 'ls')
    const whole = document.createRange()
    whole.selectNodeContents(row.parentElement!.closest('.code-row')!)
    expect(read(view, sourceRange(whole))?.quote).toBe('ls')
  })

  it('code indented with tabs in a list', async () => {
    const patch = file([' - item', ' ', '+\t\tls -la', '+\t\tcd web'])
    const view = await draw(patch)
    // The spaces drawn for the tabs aren't in the patch.
    const [first] = drawn(view, 'ls -la')
    const row = first.parentElement!.closest('.code-row')!
    const whole = document.createRange()
    whole.selectNodeContents(row)
    expect(read(view, sourceRange(whole))).toEqual({ quote: 'ls -la', start: patch.indexOf('ls -la') })
    expect(painted(view, patch, '\t\tls -la').texts).toEqual(['ls -la'])
  })

  it('a code row of only tabs holds nothing of the line above', async () => {
    const patch = file([' - item', ' ', '+\t\tls -la', '+\t\t\t', '+\t\tcd web'])
    const view = await draw(patch)
    const row = view.querySelectorAll('.diff-rendered .code-row')[1]!
    const [end, at] = drawn(view, 'cd web')
    const range = document.createRange()
    range.setStart(document.createTreeWalker(row, NodeFilter.SHOW_TEXT).nextNode()!, 0)
    range.setEnd(end, at + 'cd web'.length)
    expect(read(view, sourceRange(range))?.quote).toMatch(/^\t*\n\+\t\tcd web$/)
  })

  it('an end outside Rendered stays where it is, and text with no place offers nothing', async () => {
    const view = await draw(WORDS)
    const before = document.createElement('p')
    before.append('Before')
    view.before(before)
    const [node, at] = drawn(view, '14')
    const range = sourceRange(new StaticRange({ startContainer: before.firstChild!, startOffset: 2, endContainer: node, endOffset: at + 2 }))!
    expect([range.startContainer, range.startOffset]).toEqual([before.firstChild, 2])
    expect(range.endContainer.nodeValue!.slice(0, range.endOffset).endsWith('14')).toBe(true)
    const plain = new StaticRange({ startContainer: before.firstChild!, startOffset: 0, endContainer: before.firstChild!, endOffset: 3 })
    expect(sourceRange(plain)).toBe(plain)
    const note = await draw(file(['-a b', '-c', '+a', '+b c']))
    expect(sourceRange(select(note, 'No visible changes'))).toBeNull()
  })
})

describe('shownRanges', () => {
  it('rendered_ranges_skip_the_other_version', async () => {
    const view = await draw(WORDS)
    const whole = painted(view, WORDS, 'Lasts **14 days**, then ends.')
    expect(whole.rendered).toBe(true)
    expect(whole.texts).toEqual(['Lasts ', '14 days, then ends.'])
    expect(whole.ranges.every((r) => view.querySelector('.diff-rendered')!.contains(r.startContainer))).toBe(true)
    expect(whole.nodes.map((n) => n.data).join('')).toBe('Lasts 14 days, then ends.')
  })

  it('rendered_ranges_find_unchanged_words_of_the_old_line', async () => {
    const view = await draw(WORDS)
    expect(painted(view, WORDS, 'days').texts).toEqual(['days'])
    expect(painted(view, WORDS, '30 days').texts).toEqual(['30', ' days'])
    // In Split the old line's words are the old column's.
    const split = await draw(WORDS, true)
    const { ranges, texts } = painted(split, WORDS, '30 days')
    expect(texts).toEqual(['30 days'])
    expect(ranges[0]!.startContainer.parentElement!.closest('.rendered-cell-old')).not.toBeNull()
  })

  it('a line that both versions have is highlighted once', async () => {
    // Split draws it in both columns, and a replaced block has it too.
    const wrapped = file([' first line', '-second line', '+other words', ' third line'])
    for (const split of [false, true]) {
      const view = await draw(wrapped, split)
      const { ranges, texts } = painted(view, wrapped, 'third line')
      expect(texts, `${split}`).toEqual(['third line'])
      expect(ranges[0]!.startContainer.parentElement!.closest('.rendered-cell-old')).toBeNull()
      document.body.replaceChildren()
    }
    const code = file([' ```js', ' let a = 1', '-let b = 2', '+let b = 3', ' ```'])
    expect(painted(await draw(code, true), code, 'let a').texts).toEqual(['let a'])
  })

  it('a removed line whose words stay is highlighted in Split', async () => {
    const patch = file([' | a |', ' |---|', '-| keep me |', '-| x |', '+| keep me   |', '+| y |'])
    expect(painted(await draw(patch), patch, 'keep me').texts).toEqual(['keep me'])
    expect(painted(await draw(patch, true), patch, 'keep me').texts).toEqual(['keep me'])
  })

  it('rendered_range_without_words_stays_on_the_rows', async () => {
    const patch = file([' | a |', ' |---|', '-| 1 |', '+| 2 |'])
    const view = await draw(patch)
    expect(painted(view, patch, '|---|')).toMatchObject({ ranges: [], nodes: [], rendered: true })
    // Not shown Rendered: the range itself.
    const plain = mount(DiffView, { props: { patch, interactive: true }, attachTo: document.body }).find('.diff-view').element as HTMLElement
    const nodes = textNodes(plain)
    const range = rangeOf(plain, 0, 20)!
    const shown = shownRanges(range, nodes)
    expect(shown.rendered).toBe(false)
    expect(shown.ranges[0]).toBe(range)
    expect(shown.nodes).toBe(nodes)
  })

  it('a range over two files is drawn in each file’s own view', async () => {
    const patch = file(['+const a = 1'], 'a.ts') + file(['+Some words.'])
    const view = await draw(patch)
    const { texts, rendered } = painted(view, patch, patch.slice(patch.indexOf('const a')))
    expect(rendered).toBe(true)
    expect(texts).toHaveLength(2)
    expect(texts[0]!.startsWith('const a = 1\n')).toBe(true)
    expect(texts[1]).toBe('Some words.')
  })

  it('every selection comes back as itself', async () => {
    const patch = file([' # T', ' ', '-one two three', '+one 2 three', ' ', ' - a **b** c', '+- d', ' ', '+```js', '+let x = 1', '+```'])
    for (const split of [false, true]) {
      const view = await draw(patch, split)
      for (const text of ['T', 'one', '2', 'b', 'd', 'let x']) {
        const source = sourceRange(select(view, text))!
        const live = document.createRange()
        live.setStart(source.startContainer, source.startOffset)
        live.setEnd(source.endContainer, source.endOffset)
        const back = shownRanges(live, textNodes(view))
        expect(back.ranges.map((r) => r.toString()), `${text}, ${split ? 'split' : 'unified'}`).toContain(text)
      }
      document.body.replaceChildren()
    }
  })
})
