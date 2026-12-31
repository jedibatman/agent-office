// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { Token, Tokens } from 'marked'
import { parsePatch } from './patch'
import { EQUAL_LIMIT, HUNK_LIMIT, LIKE_LIMIT, type Part, type RenderedHunk, type Word, align, isMarkdownFile, renderHunk } from './renderedModel'

/** A patch of one file whose lines are `body`, marks included. */
function patchOf(body: string[], path = 'a.md', start = 1): string {
  const old = body.filter((l) => l[0] !== '+').length
  const now = body.filter((l) => l[0] !== '-').length
  return [`diff --git a/${path} b/${path}`, `--- a/${path}`, `+++ b/${path}`, `@@ -${start},${old} +${start},${now} @@`, ...body, ''].join('\n')
}

function render(body: string[], start = 1): { patch: string; hunk: RenderedHunk } {
  const patch = patchOf(body, 'a.md', start)
  const file = parsePatch(patch)!.files[0]!
  return { patch, hunk: renderHunk(file.hunks[0]!, file.headerLines.join('').length) }
}

const kinds = (parts: Part[]) => parts.map((p) => p.kind)

/** Merged words as text, `[-old-]` and `[+new+]`, neighbours of one state together. */
function marked(words: Word[]): string {
  const runs: { state: string; text: string }[] = []
  for (const w of words) {
    const last = runs[runs.length - 1]
    if (last?.state === w.state) last.text += w.text
    else runs.push({ state: w.state, text: w.text })
  }
  return runs.map((r) => (r.state === 'old' ? `[-${r.text}-]` : r.state === 'new' ? `[+${r.text}+]` : r.text)).join('')
}

/** Every word at an offset reads the same in the patch there. */
function expectInPlace(patch: string, words: Word[]): void {
  for (const w of words) {
    for (const [i, ch] of [...w.text].entries()) {
      if (w.br) continue
      for (const at of [w.at?.[i], w.old?.[i]]) if (at !== undefined && at >= 0) expect(patch[at]).toBe(ch)
    }
  }
}

describe('isMarkdownFile', () => {
  it('rendered_button_needs_markdown_with_hunks', () => {
    const file = (path: string) => parsePatch(patchOf(['+a'], path))!.files[0]!
    for (const path of ['a.md', 'docs/B.MD', 'c.markdown']) expect(isMarkdownFile(file(path))).toBe(true)
    for (const path of ['a.mdx', 'md', 'a.md.txt', 'a.ts']) expect(isMarkdownFile(file(path))).toBe(false)
    const renamed = 'diff --git a/a.md b/b.md\nsimilarity index 100%\nrename from a.md\nrename to b.md\n'
    expect(isMarkdownFile(parsePatch(renamed)!.files[0]!)).toBe(false)
  })
})

describe('renderHunk', () => {
  it('rendered_words_are_marked', () => {
    const { patch, hunk } = render([' # Title', ' ', '-The trial lasts 30 days, then it ends.', '+The trial lasts 14 days, then it ends.', ' ', '+A new paragraph.'])
    expect(kinds(hunk.parts)).toEqual(['same', 'words', 'new'])
    const words = hunk.parts[1]!
    if (words.kind !== 'words') throw new Error('words')
    expect(marked(words.words)).toBe('The trial lasts [-30-][+14+] days, then it ends.')
    expectInPlace(patch, words.words)
    const days = words.words.find((w) => w.text === 'days')!
    // An unchanged word is on both lines.
    expect(days.at![0]).toBe(patch.indexOf('days', patch.indexOf('+The')))
    expect(days.old![0]).toBe(patch.indexOf('days', patch.indexOf('-The')))
  })

  it('spaces and marks between two changes are part of the change', () => {
    const { hunk } = render(['-It has one two, and stays the same after.', '+It has six ten, and stays the same after.'])
    const part = hunk.parts[0]!
    if (part.kind !== 'words') throw new Error('words')
    expect(marked(part.words)).toBe('It has [-one two-][+six ten+], and stays the same after.')
  })

  it('a paragraph that keeps under half its words is removed and added', () => {
    const { hunk } = render(['-Alpha beta gamma delta.', '+Something else entirely, alpha.'])
    expect(kinds(hunk.parts)).toEqual(['old', 'new'])
  })

  it('rendered_formatting_changes_are_marked', () => {
    const bold = render(['-Keep the old key safe.', '+Keep the **old** key safe.']).hunk.parts[0]!
    if (bold.kind !== 'words') throw new Error('words')
    expect(marked(bold.words)).toBe('Keep the [-old-][+old+] key safe.')
    const link = render(['-Read [the guide](https://a.test) first.', '+Read [the guide](https://b.test) first.']).hunk.parts[0]!
    if (link.kind !== 'words') throw new Error('words')
    expect(marked(link.words)).toBe('Read [-the guide-][+the guide+] first.')
    // A rewrapped paragraph shows no change.
    expect(kinds(render(['-one two', '-three four', '+one two three', '+four']).hunk.parts)).toEqual(['same'])
  })

  it('rendered_lists_and_tables_pair_their_parts', () => {
    const { patch, hunk } = render([
      ' - apples are red',
      '-- pears are green',
      '+- pears are yellow',
      '+- plums',
      ' ',
      ' | Name | Days |',
      ' |---|---|',
      '-| Trial | 30 |',
      '+| Trial | 14 |',
      '+| Full | 365 |',
    ])
    expect(kinds(hunk.parts)).toEqual(['parts', 'parts'])
    const list = hunk.parts[0]!
    const table = hunk.parts[1]!
    if (list.kind !== 'parts' || table.kind !== 'parts') throw new Error('parts')
    expect(kinds(list.parts)).toEqual(['same', 'parts', 'new'])
    const item = list.parts[1]!
    if (item.kind !== 'parts' || item.parts[0]!.kind !== 'words') throw new Error('item')
    expect(marked(item.parts[0]!.words)).toBe('pears are [-green-][+yellow+]')
    expectInPlace(patch, item.parts[0]!.words)
    expect(table.head!.kind).toBe('same')
    expect(kinds(table.parts)).toEqual(['cells', 'new'])
    const row = table.parts[0]!
    if (row.kind !== 'cells') throw new Error('cells')
    expect(row.cells.map(marked)).toEqual(['Trial', '[-30-][+14+]'])
    row.cells.forEach((c) => expectInPlace(patch, c))
  })

  it('an item added above renumbers a list without changing the rest', () => {
    const { hunk } = render(['-1. first thing', '-2. second thing', '+1. zeroth', '+2. first thing', '+3. second thing'])
    const list = hunk.parts[0]!
    if (list.kind !== 'parts') throw new Error('parts')
    expect(kinds(list.parts)).toEqual(['new', 'same', 'same'])
    expect(list.parts.map((p) => p.now?.value)).toEqual([1, 2, 3])
  })

  it('a different kind of list, column count or heading depth does not pair', () => {
    expect(kinds(render(['-- a b c', '+1. a b c']).hunk.parts)).toEqual(['old', 'new'])
    expect(kinds(render(['-# Same words', '+## Same words']).hunk.parts)).toEqual(['old', 'new'])
    expect(kinds(render(['-| a |', '-|---|', '-| b |', '+| a | c |', '+|---|---|', '+| b | d |']).hunk.parts)).toEqual(['old', 'new'])
  })

  it('rendered_code_merges_by_line', () => {
    const { patch, hunk } = render([' ```sh', ' cd web', '-npm test', '+pnpm test', ' ```'])
    const part = hunk.parts[0]!
    if (part.kind !== 'lines') throw new Error('lines')
    expect(part.lines.map((l) => [l.state, l.text])).toEqual([
      ['same', 'cd web'],
      ['old', 'npm test'],
      ['new', 'pnpm test'],
    ])
    expect(part.lines[1]!.old![0]).toBe(patch.indexOf('npm test'))
    expect(part.lines[2]!.at![0]).toBe(patch.indexOf('pnpm test'))
  })

  it('rendered_front_matter_is_code', () => {
    const body = [' ---', '-name: old', '+name: new', ' ---', ' ', ' # Title']
    const { patch, hunk } = render(body)
    expect(kinds(hunk.parts)).toEqual(['lines', 'same'])
    const part = hunk.parts[0]!
    if (part.kind !== 'lines') throw new Error('lines')
    expect((part.now.token as Tokens.Code).lang).toBe('yaml')
    expect(part.lines.map((l) => l.text)).toEqual(['---', 'name: old', 'name: new', '---'])
    expect(part.lines[2]!.at![0]).toBe(patch.indexOf('name: new'))
    // Only at line 1.
    expect(kinds(render(body, 5).hunk.parts)).not.toContain('lines')
    // A rule at the top of a file is a rule.
    expect(render([' ---', ' ', '+text']).hunk.parts[0]!.now!.type).toBe('hr')
  })

  it('exact offsets for text that repeats', () => {
    const at = (body: string[]) => {
      const { patch, hunk } = render(body)
      const part = hunk.parts[0]!
      const token = part.now!.token
      return { patch, hunk, part, token }
    }
    const link = at(['+[docs](docs) docs'])
    const [first, rest] = (link.token as Tokens.Paragraph).tokens as [Tokens.Link, Tokens.Text]
    const line = link.patch.indexOf('+[docs]')
    expect(link.hunk.offsets(first.tokens[0]!, 'docs')).toEqual([2, 3, 4, 5].map((n) => line + n))
    expect(link.hunk.offsets(rest, ' docs')[0]).toBe(line + '+[docs](docs)'.length)

    const list = at(['+1. 1 apple'])
    const item = (list.token as Tokens.List).items[0]!.tokens[0]!
    expect(list.hunk.offsets(item, '1 apple')[0]).toBe(list.patch.indexOf('+1. 1') + 4)

    const table = at(['+| a | a |', '+|---|---|', '+| a | \\|a |'])
    const t = table.token as Tokens.Table
    const head = table.patch.indexOf('+| a | a |')
    expect(t.header.map((c) => table.hunk.offsets(c.tokens[0]!, 'a')[0])).toEqual([head + 3, head + 7])
    const row = table.patch.indexOf('+| a | \\|a')
    const last = t.rows[0]![1]!.tokens[0]!
    expect(table.hunk.offsets(last, '|a')).toEqual([row + 8, row + 9])
  })

  it('offsets inside quotes and nested lists', () => {
    const { patch, hunk } = render(['+> same', '+> same', '+', '+- a', '+  - a', '+', '+    same'])
    const quote = hunk.parts[0]!.now!.token as Tokens.Blockquote
    const text = (quote.tokens[0] as Tokens.Paragraph).tokens[0]!
    const start = patch.indexOf('+> same')
    expect(hunk.offsets(text, 'same\nsame')).toEqual([3, 4, 5, 6, 7, 11, 12, 13, 14].map((n) => start + n))
    const inner = ((hunk.parts[1]!.now!.token as Tokens.List).items[0]!.tokens.find((k) => k.type === 'list') as Tokens.List).items[0]!
    const lineA = patch.indexOf('+  - a')
    expect(hunk.offsets((inner.tokens[0] as Tokens.Text).tokens?.[0] ?? inner.tokens[0]!, 'a')[0]).toBe(lineA + 5)
  })

  /** Where each `text` of the new version starts, in the order drawn. */
  const startsOf = (body: string[], text: string) => {
    const { patch, hunk } = render(body)
    const starts: number[] = []
    const walk = (tokens: Token[] | undefined) => {
      for (const t of tokens ?? []) {
        if (t.type === 'list') (t as Tokens.List).items.forEach((i) => walk(i.tokens))
        else if (t.type === 'table') [(t as Tokens.Table).header, ...(t as Tokens.Table).rows].flat().forEach((c) => walk(c.tokens))
        else if ('tokens' in t && t.tokens) walk(t.tokens)
        else if ('text' in t && (t.text as string).includes(text)) starts.push(hunk.offsets(t, t.text as string)[(t.text as string).indexOf(text)]!)
      }
    }
    walk(hunk.parts.map((p) => p.now!.token))
    return { patch, starts }
  }
  const everyAt = (patch: string, text: string) => [...patch.matchAll(new RegExp(text.replace(/[^\w ]/g, '\\$&'), 'g'))].map((m) => m.index)

  it('offsets after a blank line in a list item', () => {
    const loose = startsOf(['+- First point runs over', '+  two lines.', '+', '+  Run it.', '+', '+  Run it.', '+', '+1. ```sh', '+   ls', '+   ```', '+', '+   Run it.'], 'Run it.')
    expect(loose.starts).toEqual(everyAt(loose.patch, 'Run it.'))
    expect(loose.starts).toHaveLength(3)
  })

  it('offsets of code spans, images, escapes and headings', () => {
    // The first of two that read the same, where one line continues it without its indent.
    const lazy = startsOf(['+- foo', '+  bar', '+', '+  foo', '+bar'], 'bar')
    expect(lazy.starts).toEqual([lazy.patch.indexOf('bar'), lazy.patch.lastIndexOf('bar')])
    const spans = startsOf(['+Use `cargo test', '+--all` now.'], 'cargo')
    expect(spans.starts).toEqual(everyAt(spans.patch, 'cargo'))
    const wrapped = render(['+Use `cargo test', '+--all` now.'])
    const span = (wrapped.hunk.parts[0]!.now!.token as Tokens.Paragraph).tokens[1]!
    const from = wrapped.patch.indexOf('cargo')
    expect(wrapped.hunk.offsets(span, 'cargo test --all')).toEqual([...'cargo test --all'].map((_, i) => from + i + (i > 10 ? 1 : 0)))
    const inline = (body: string, n = 0) => {
      const { patch, hunk } = render([`+${body}`])
      const token = (hunk.parts[0]!.now!.token as Tokens.Paragraph).tokens[n]!
      return hunk.offsets(token, (token as Tokens.Text).text)[0]! - patch.indexOf(`+${body}`) - 1
    }
    expect(inline('`` ` ``')).toBe(3)
    expect(inline('![!](a)')).toBe(2)
    expect(inline('\\\\')).toBe(1)
    const setext = startsOf(['+#hashed title', '+==='], '#hashed')
    expect(setext.starts).toEqual(everyAt(setext.patch, '#hashed'))
  })

  it('offsets of cells after an escaped backslash, and of code indented with tabs', () => {
    const cells = startsOf(['+| x\\\\| y | y |', '+|---|---|---|'], 'y')
    expect(cells.starts).toEqual(everyAt(cells.patch, 'y'))
    const code = startsOf(['+- item', '+', '+\t\tls -la', '+\t\tls -la'], 'ls -la')
    expect(code.starts[0]).toBe(code.patch.indexOf('ls -la'))
    const direct = startsOf(['+1.     ls -la'], 'ls -la')
    expect(direct.starts).toEqual([direct.patch.indexOf('ls -la')])
  })

  it('a row padded anew keeps its places, and one whose cells moved is changed', () => {
    const { patch, hunk } = render([' | Name | Days |', ' |---|---|', '-| Trial | 30 |', '+| Trial | 30       |'])
    expect(kinds(hunk.parts)).toEqual(['same'])
    expect(hunk.twins.get(patch.lastIndexOf('30'))).toBe(patch.indexOf('| 30') + 2)
    expect(hunk.twins.get(patch.lastIndexOf('Trial'))).toBe(patch.indexOf('Trial'))
    const moved = render([' | p | q |', ' |---|---|', '-| a \\| b | c |', '+| a | b \\| c |'])
    expect(kinds(moved.hunk.parts)).toEqual(['parts'])
  })

  it('a changed address of a reference link is a change', () => {
    const { hunk } = render([' Read [the guide][g] first.', ' ', ' - see [the guide][g]', ' - plain', ' ', '-[g]: https://a.test', '+[g]: https://b.test'])
    expect(kinds(hunk.parts)).toEqual(['words', 'parts'])
    const [words, list] = hunk.parts
    if (words?.kind !== 'words' || list?.kind !== 'parts') throw new Error('kinds')
    expect(marked(words.words)).toBe('Read [-the guide-][+the guide+] first.')
    expect(kinds(list.parts)).toEqual(['parts', 'same'])
  })

  it('a list numbered from elsewhere is a change', () => {
    expect(kinds(render(['-3. one', '-4. two', '+1. one', '+2. two']).hunk.parts)).toEqual(['parts'])
    // Numbers that draw the same aren't.
    expect(kinds(render(['-1. one', '-1. two', '+1. one', '+2. two']).hunk.parts)).toEqual(['same'])
  })

  it('a very long changed line is merged', () => {
    // 240 KB in one line.
    const one = render(['-a b', `+a ${'b,'.repeat(120_000)}`])
    expect(kinds(one.hunk.parts)).toEqual(['words'])
  })

  it('offsets skip carriage returns and "No newline" lines', () => {
    const patch = `--- a/a.md\n+++ b/a.md\n@@ -1 +1 @@\n-one two three\r\n\\ No newline at end of file\n+one two four\r\n`
    const file = parsePatch(patch)!.files[0]!
    const part = renderHunk(file.hunks[0]!, file.headerLines.join('').length).parts[0]!
    if (part.kind !== 'words') throw new Error('words')
    expect(marked(part.words)).toBe('one two [-three-][+four+]')
    expectInPlace(patch, part.words)
    expect(part.words.find((w) => w.text === 'four')!.at![0]).toBe(patch.indexOf('four'))
  })
})

describe('align', () => {
  const same = (a: string, b: string) => a === b
  it('pairs the likest in a gap, in order', () => {
    const like = (a: string, b: string) => (a[0] === b[0] ? (a[1] === b[1] ? 1 : 0.5) : 0)
    expect(align(['ax1', '=', 'k'], ['ay', 'ax2', '=', 'z'], same, like)).toEqual([
      { now: 'ay' },
      { old: 'ax1', now: 'ax2', equal: false },
      { old: '=', now: '=', equal: true },
      { old: 'k' },
      { now: 'z' },
    ])
  })

  it('rendered_alignment_gives_up_past_its_limits', () => {
    let compared = 0
    const count = (a: number, b: number) => {
      compared++
      return a === b
    }
    const n = Math.ceil(Math.sqrt(EQUAL_LIMIT)) + 1
    const old = Array.from({ length: n }, (_, i) => i)
    const now = Array.from({ length: n }, (_, i) => n - i)
    const like = () => {
      throw new Error('compared')
    }
    const out = align([-1, ...old, -2], [-1, ...now, -2], count, like)
    // The ends still match; between them, all the old, then all the new.
    expect(compared).toBeLessThan(10)
    expect(out).toHaveLength(2 * n + 2)
    expect(out[1]).toEqual({ old: 0 })
    expect(out[n + 1]).toEqual({ now: n })
    const m = Math.sqrt(LIKE_LIMIT)
    const wide = (k: number) => align(Array.from({ length: k }, (_, i) => i), Array.from({ length: k }, (_, i) => -1 - i), (a, b) => a === b, () => 1)
    expect(wide(m).every((x) => x.old !== undefined && x.now !== undefined)).toBe(true)
    expect(wide(m + 1).some((x) => x.old !== undefined && x.now !== undefined)).toBe(false)
  })

  it('items with new space after their markers are the same past the limit', () => {
    const items = Array.from({ length: 120 }, (_, i) => `item ${i}`)
    const { hunk } = render([...items.map((t) => `--   ${t}`), ...items.map((t) => `+- ${t}`)])
    expect(JSON.stringify(hunk.parts)).not.toMatch(/"kind":"(new|old|words)"/)
  })

  it('many alignments share one budget', () => {
    const budget = { left: HUNK_LIMIT }
    const pairs = () => align(['a', 'b', 'c'], ['x', 'b', 'y'], same, () => 0, budget).filter((m) => m.old !== undefined && m.now !== undefined)
    expect(pairs()).toHaveLength(1)
    expect(budget.left).toBeLessThan(HUNK_LIMIT)
    budget.left = 8
    expect(pairs()).toHaveLength(0)
  })
})
