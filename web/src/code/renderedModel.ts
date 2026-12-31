// What changed in a Markdown file's hunk, as a document (add-rendered-diff
// D5, D8 to D11). Each side of the hunk (its context lines with the removed
// ones, or with the added ones) is split into Markdown tokens, and the two
// are matched: equal blocks, blocks that pair and merge, and the rest, which
// were removed or added. Nothing here draws.
//
// Every character of a side knows its offset in the patch text. `marked`
// gives no positions, so they come from the tokens' nesting (`Source`), never
// from searching the file for a text, which would find the wrong one of two.

import { Lexer, type Token, type Tokens } from 'marked'
import { type Leaf, leaves } from '../text/tokens'
import { type Hunk, type PatchFile, type PatchLine, languagePath, lineCode, lineMark } from './patch'

/**
 * Pairs compared at most (D10): for equal parts, in one gap between them for
 * like ones, and in a whole hunk, where a pair compared for likeness, word by
 * word, counts as `LIKE_COST`.
 */
export const EQUAL_LIMIT = 4_000_000
export const LIKE_LIMIT = 10_000
export const HUNK_LIMIT = 16_000_000
const LIKE_COST = 50

/** What is left of a hunk's `HUNK_LIMIT`. */
export interface Budget {
  left: number
}

/** Whether a file can be shown Rendered (D3): Markdown, with lines in the patch. */
export function isMarkdownFile(file: PatchFile): boolean {
  return file.hunks.length > 0 && /\.(?:md|markdown)$/i.test(languagePath(file) ?? '')
}

/** Text whose characters know their offsets in the patch; -1 for one that isn't there as written. */
export class Source {
  /** Where the next `take` looks from. */
  pos = 0
  constructor(
    readonly text: string,
    readonly at: readonly number[],
  ) {}

  slice(from: number, to: number): Source {
    return new Source(this.text.slice(from, to), this.at.slice(from, to))
  }

  /** The next `part` of this text, as a text of its own: as it stands, or (inside a list item or a quote) each line as the end of a line here. */
  take(part: string, block = false): Source {
    const at = this.text.indexOf(part, this.pos)
    // Between blocks there are only blank lines, indents and quote marks, so past other text it is a later twin.
    if (at < 0 || (block && !/^[\s>]*$/.test(this.text.slice(this.pos, at)))) return new Source(part, this.takeLines(part))
    this.pos = at + part.length
    return this.slice(at, this.pos)
  }

  private takeLines(part: string): number[] {
    const out: number[] = []
    const lines = part.split('\n')
    for (const [i, line] of lines.entries()) {
      const found = this.lineEnding(line)
      for (let j = 0; j < line.length; j++) out.push(found && j >= found.skip ? (this.at[found.from + j] ?? -1) : -1)
      if (i < lines.length - 1) out.push(found ? (this.at[found.end] ?? -1) : -1)
      if (found) this.pos = Math.min(found.end + 1, this.text.length)
    }
    return out
  }

  /**
   * The next line here that ends in `line`; a blank one matches only a line of
   * quote marks and spaces. `skip` is how much of `line` isn't here as written:
   * spaces that `marked` put for tabs.
   */
  private lineEnding(line: string): { from: number; end: number; skip: number } | undefined {
    const bare = line.trimStart()
    const blank = bare === ''
    for (let start = this.pos; start <= this.text.length; ) {
      const next = this.text.indexOf('\n', start)
      const end = next < 0 ? this.text.length : next
      const here = this.text.slice(start, end)
      if (blank && /^[\s>]*$/.test(here)) return { from: end - line.length, end, skip: Math.max(line.length - here.length, 0) }
      if (!blank && here.endsWith(line)) return { from: end - line.length, end, skip: 0 }
      if (!blank && here.includes('\t') && here.endsWith(bare) && /^[\s>]*$/.test(here.slice(0, here.length - bare.length))) {
        return { from: end - line.length, end, skip: line.length - bare.length }
      }
      if (blank || next < 0) return undefined
      start = next + 1
    }
    return undefined
  }
}

/** Where each token, list item and table cell of a side is. */
type Places = Map<object, Source>

/** An item's marker and the space after it; more spaces can be the indent of code. */
const MARKER = /^\s*(?:[*+-]|\d{1,9}[.)])[ \t]?/

/** Cuts `source` down to each token in it, by nesting. */
function place(tokens: readonly Token[] | undefined, source: Source, places: Places, inline = false): void {
  for (const token of tokens ?? []) {
    // Blank lines hold no text, and one may be behind already.
    if (token.type === 'space') continue
    const own = source.take(token.raw, !inline)
    places.set(token, own)
    if (token.type === 'list') {
      const items = own.slice(0, own.text.length)
      for (const item of (token as Tokens.List).items) {
        const inside = items.take(item.raw, true)
        places.set(item, inside)
        const body = inside.slice(0, inside.text.length)
        body.pos = MARKER.exec(inside.text)?.[0].length ?? 0
        place(item.tokens, body, places)
      }
    } else if (token.type === 'table') placeCells(token as Tokens.Table, own, places)
    else if ('tokens' in token) {
      const body = own.slice(0, own.text.length)
      if (token.type === 'heading') body.pos = /^ {0,3}#{1,6}[ \t]+/.exec(own.text)?.[0].length ?? 0
      place(token.tokens, body, places, token.type !== 'blockquote')
    }
  }
}

/** A table's rows are its lines, without the one under the header; a row's cells are what its unescaped pipes divide. */
function placeCells(table: Tokens.Table, source: Source, places: Places): void {
  const lines: Source[] = []
  let start = 0
  for (const line of source.text.split('\n')) {
    lines.push(source.slice(start, start + line.length))
    start += line.length + 1
  }
  for (const [i, row] of [table.header, ...table.rows].entries()) {
    const line = lines[i === 0 ? 0 : i + 1]
    if (!line) return
    const cells = splitCells(line)
    for (const [k, cell] of row.entries()) {
      const own = cells[k]
      if (own) place(cell.tokens, own, places)
    }
  }
}

function splitCells(line: Source): Source[] {
  const cells: { text: string; at: number[] }[] = [{ text: '', at: [] }]
  for (let i = 0; i < line.text.length; i++) {
    const cell = cells[cells.length - 1]!
    const add = () => {
      cell.text += line.text[i]
      cell.at.push(line.at[i] ?? -1)
    }
    if (line.text[i] === '|') {
      cells.push({ text: '', at: [] })
      continue
    }
    if (line.text[i] === '\\') {
      // An escaped pipe is a pipe in the cell; an escaped backslash escapes nothing after it.
      if (line.text[i + 1] === '\\') add()
      if (line.text[i + 1] === '\\' || line.text[i + 1] === '|') i++
    }
    add()
  }
  // A pipe before the first cell divides nothing.
  if (cells.length > 1 && cells[0]!.text.trim() === '') cells.shift()
  return cells.map((c) => new Source(c.text, c.at))
}

/** A part of a document that is matched as one: a block, a list's item or a table's row. */
export interface Block {
  type: string
  /** The token, the item, or the row's cells. */
  token: Token
  cells?: Tokens.TableCell[]
  /** Its source, by which two are equal. */
  key: string
  /** Its number, for an item of a numbered list. */
  value?: number
}

export type State = 'same' | 'old' | 'new'

/** A word, a run of spaces or a mark, with its formatting: in both versions, or one. */
export interface Word extends Leaf {
  state: State
  /** Each character's offset in the patch, in the new version and in the old. */
  at?: readonly number[]
  old?: readonly number[]
}

/** A line of a changed code block. */
export interface CodeLine {
  state: State
  text: string
  at?: readonly number[]
  old?: readonly number[]
}

export type Part =
  | { kind: 'same'; old: Block; now: Block }
  | { kind: 'old'; old: Block; now?: undefined }
  | { kind: 'new'; now: Block; old?: undefined }
  /** A paragraph or a heading, word by word. */
  | { kind: 'words'; old: Block; now: Block; words: Word[] }
  /** A row, cell by cell. */
  | { kind: 'cells'; old: Block; now: Block; cells: Word[][] }
  /** A list, an item, a quote or a table, part by part; `head` is a table's header row. */
  | { kind: 'parts'; old: Block; now: Block; parts: Part[]; head?: Part }
  | { kind: 'lines'; old: Block; now: Block; lines: CodeLine[] }

export interface RenderedHunk {
  parts: Part[]
  /** The offsets of a token's text, character by character. */
  offsets(token: Token, text: string): readonly number[]
  /** The offset in the old version of a character of the new one that is on another line there. */
  twins: ReadonlyMap<number, number>
}

/** Where a code block's text starts in its token: after a fence's first line. */
function codeOffsets(token: Tokens.Code, own: Source): readonly number[] {
  const body = own.slice(0, own.text.length)
  if (token.codeBlockStyle !== 'indented' && /^\s*(?:`{3,}|~{3,})/.test(own.text)) body.pos = own.text.indexOf('\n') + 1
  return body.take(token.text).at
}

/** Where the text of a code span, an image or an escape starts in its token: after its marks, which can read the same. */
function inlineOffsets(token: Token, text: string, own: Source): readonly number[] {
  if (token.type === 'codespan') {
    const ticks = /^`*/.exec(own.text)![0].length
    const inside = own.slice(ticks, own.text.length - ticks)
    // A space inside each end isn't part of it, and a line break is a space.
    const from = inside.text.length === text.length + 2 ? 1 : 0
    if (inside.text.slice(from, from + text.length).replace(/\n/g, ' ') === text) return inside.slice(from, from + text.length).at
  }
  const body = own.slice(0, own.text.length)
  if (token.type === 'image') body.pos = 2
  if (token.type === 'escape') body.pos = 1
  return body.take(text).at
}

/** One side of a hunk: its text, and where each character is in the patch. */
function sideOf(lines: readonly { line: PatchLine; start: number }[]): Source {
  let text = ''
  const at: number[] = []
  for (const { line, start } of lines) {
    const code = lineCode(line).replace(/\r$/, '')
    const from = start + lineMark(line).length
    for (let i = 0; i < code.length; i++) at.push(from + i)
    text += code
    if (line.raw.endsWith('\n')) {
      text += '\n'
      at.push(start + line.raw.length - 1)
    }
  }
  return new Source(text, at)
}

/** How much of `text` is front matter (D11): from a first line of `---` to the next, or all of it when the hunk ends first. */
function frontMatter(text: string): number {
  if (!/^---[ \t]*\n[^\n]*\S/.test(text)) return 0
  const close = /\n---[ \t]*(?=\n|$)/.exec(text)
  if (close) return close.index + close[0].length
  return /^---[ \t]*\n[\w-]+:/.test(text) ? text.length : 0
}

/** A side's blocks, and the addresses its reference links go to. */
function lexSide(source: Source, first: boolean): { tokens: Token[]; links: string } {
  const front = first ? frontMatter(source.text) : 0
  const rest = Lexer.lex(source.text.slice(front), { gfm: true, breaks: false })
  const links = JSON.stringify(Object.entries(rest.links).sort(([a], [b]) => (a < b ? -1 : 1)))
  if (front === 0) return { tokens: rest, links }
  const raw = source.text.slice(0, front)
  // Marked as indented so that its first line, the `---`, is part of the code.
  const code: Tokens.Code = { type: 'code', raw, lang: 'yaml', text: raw.replace(/\n$/, ''), codeBlockStyle: 'indented' }
  return { tokens: [code, ...rest], links }
}

/** A pair of parts, or one that has none. */
export type Match<T> = { old: T; now: T; equal: boolean } | { old: T; now?: undefined } | { old?: undefined; now: T }

/**
 * `old` and `now` matched in order: parts that are the `same`, as many as can
 * be, then, in each gap between those, like ones, where `like` is over 0, the
 * likest first. Past a limit, or with the `budget` spent, nothing in the gap
 * pairs (D10).
 */
export function align<T>(
  old: readonly T[],
  now: readonly T[],
  same: (a: T, b: T) => boolean,
  like: (a: T, b: T) => number,
  budget: Budget = { left: HUNK_LIMIT },
): Match<T>[] {
  /** Whether `pairs` can be compared, which spends them. */
  const spend = (pairs: number, limit: number, cost = 1) => {
    if (pairs > limit || pairs * cost > budget.left) return false
    budget.left -= pairs * cost
    return true
  }
  let head = 0
  while (head < old.length && head < now.length && same(old[head]!, now[head]!)) head++
  let tail = 0
  while (tail < old.length - head && tail < now.length - head && same(old[old.length - 1 - tail]!, now[now.length - 1 - tail]!)) tail++
  const a = old.slice(head, old.length - tail)
  const b = now.slice(head, now.length - tail)
  const out: Match<T>[] = old.slice(0, head).map((o, i) => ({ old: o, now: now[i]!, equal: true }))
  let i = 0
  let j = 0
  const gap = (toA: number, toB: number) => {
    const x = a.slice(i, toA)
    const y = b.slice(j, toB)
    let p = 0
    let q = 0
    const one = (toP: number, toQ: number) => {
      for (; p < toP; p++) out.push({ old: x[p]! })
      for (; q < toQ; q++) out.push({ now: y[q]! })
    }
    for (const [u, v] of spend(x.length * y.length, LIKE_LIMIT, LIKE_COST) ? best(x, y, like) : []) {
      one(u, v)
      out.push({ old: x[p++]!, now: y[q++]!, equal: false })
    }
    one(x.length, y.length)
  }
  for (const [u, v] of spend(a.length * b.length, EQUAL_LIMIT) ? best(a, b, (x, y) => (same(x, y) ? 1 : 0)) : []) {
    gap(u, v)
    out.push({ old: a[u]!, now: b[v]!, equal: true })
    i = u + 1
    j = v + 1
  }
  gap(a.length, b.length)
  for (let k = tail; k > 0; k--) out.push({ old: old[old.length - k]!, now: now[now.length - k]!, equal: true })
  return out
}

/** The pairs, in order, whose scores add up to the most. */
function best<T>(a: readonly T[], b: readonly T[], score: (x: T, y: T) => number): [number, number][] {
  const n = a.length
  const m = b.length
  if (n === 0 || m === 0) return []
  const width = m + 1
  const sum = new Float32Array((n + 1) * width)
  const scores = new Float32Array(n * m)
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      // Rounded before it is added, so that the way back finds the same sums.
      const s = Math.fround(score(a[i]!, b[j]!))
      scores[i * m + j] = s
      const skip = Math.max(sum[(i + 1) * width + j]!, sum[i * width + j + 1]!)
      sum[i * width + j] = s > 0 ? Math.max(skip, s + sum[(i + 1) * width + j + 1]!) : skip
    }
  }
  const out: [number, number][] = []
  for (let i = 0, j = 0; i < n && j < m; ) {
    const s = scores[i * m + j]!
    const here = sum[i * width + j]!
    if (s > 0 && here === Math.fround(s + sum[(i + 1) * width + j + 1]!)) out.push([i++, j++])
    else if (here === sum[(i + 1) * width + j]!) i++
    else j++
  }
  return out
}

const WORD = /[\p{L}\p{N}_]+/gu
const PIECE = /\s+|[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu
const isWord = (text: string) => /[\p{L}\p{N}]/u.test(text)

/** The share of the old words that the new text keeps. */
function kept(old: readonly string[], now: readonly string[]): number {
  if (old.length === 0) return 0
  const left = new Map<string, number>()
  for (const w of now) left.set(w, (left.get(w) ?? 0) + 1)
  let n = 0
  for (const w of old) {
    const more = left.get(w) ?? 0
    if (more === 0) continue
    left.set(w, more - 1)
    n++
  }
  return n / old.length
}

/** Runs of text and paragraphs are one kind: a list turning loose changes one into the other. */
const isProse = (type: string) => type === 'paragraph' || type === 'text'

const words = new WeakMap<Block, readonly string[]>()

/** The words two blocks are compared by: an item's are those of its first text. */
function wordsOf(block: Block): readonly string[] {
  let found = words.get(block)
  if (!found) {
    const item = block.type === 'item' ? (block.token as Tokens.ListItem) : undefined
    const text = item ? (item.tokens.find((t) => isProse(t.type))?.raw ?? '') : block.key
    words.set(block, (found = text.match(WORD) ?? []))
  }
  return found
}

/** How like two blocks are: 0 when they don't pair (D8). */
function likeness(a: Block, b: Block): number {
  if (a.type !== b.type && !(isProse(a.type) && isProse(b.type))) return 0
  const share = kept(wordsOf(a), wordsOf(b))
  switch (a.type) {
    case 'heading':
      return (a.token as Tokens.Heading).depth === (b.token as Tokens.Heading).depth && share >= 0.5 ? share : 0
    case 'paragraph':
    case 'text':
    case 'item':
    case 'row':
      return share >= 0.5 ? share : 0
    case 'list':
      return (a.token as Tokens.List).ordered === (b.token as Tokens.List).ordered ? (1 + share) / 2 : 0
    case 'table':
      return (a.token as Tokens.Table).header.length === (b.token as Tokens.Table).header.length ? (1 + share) / 2 : 0
    case 'blockquote':
    case 'code':
      return (1 + share) / 2
    default:
      return 0
  }
}

const blocksOf = (tokens: readonly Token[]): Block[] =>
  tokens.filter((t) => t.type !== 'space' && t.type !== 'def').map((token) => ({ type: token.type, token, key: token.raw.trimEnd() }))

function itemsOf(list: Tokens.List): Block[] {
  const first = typeof list.start === 'number' ? list.start : 1
  return list.items.map((item, i) => ({
    type: 'item',
    token: item,
    // Its own number isn't part of it, since an item added above changes that, nor is the space before its text.
    key: item.raw.replace(MARKER, '').replace(/^ {1,3}(?=\S)/, '').trimEnd(),
    ...(list.ordered && { value: first + i }),
  }))
}

const rowOf = (table: Tokens.Table, cells: Tokens.TableCell[]): Block => ({
  type: 'row',
  token: table,
  cells,
  key: cells.map((c) => c.text).join('\0'),
})

/** A hunk as a document with its changes; `base` is where the hunk starts in the patch. */
export function renderHunk(hunk: Hunk, base: number): RenderedHunk {
  const lines: { line: PatchLine; start: number }[] = []
  let start = base + hunk.header.length
  for (const line of hunk.lines) {
    lines.push({ line, start })
    start += line.raw.length + (line.noNewline?.length ?? 0)
  }
  const places: Places = new Map()
  const budget: Budget = { left: HUNK_LIMIT }
  const links = new Set<string>()
  const side = (left: PatchLine['kind'], first: boolean) => {
    const source = sideOf(lines.filter(({ line }) => line.kind !== left))
    const lexed = lexSide(source, first)
    links.add(lexed.links)
    place(lexed.tokens, source, places)
    return blocksOf(lexed.tokens)
  }
  const twins = new Map<number, number>()
  const twin = (now: readonly number[], old: readonly number[]) => {
    if (now.length !== old.length) return
    for (const [i, at] of now.entries()) if (at >= 0 && old[i]! >= 0 && old[i] !== at) twins.set(at, old[i]!)
  }

  const offsets = (token: Token, text: string): readonly number[] => {
    const own = places.get(token)
    if (!own) return Array.from({ length: text.length }, () => -1)
    return token.type === 'code' ? codeOffsets(token as Tokens.Code, own) : inlineOffsets(token, text, own)
  }

  /** Two blocks with the same source, on whichever lines. */
  function equal(old: Block, now: Block): Part {
    const a = places.get(old.token)
    const b = places.get(now.token)
    // From the end: an item's number may differ.
    const n = Math.min(old.key.length, a?.text.trimEnd().length ?? 0, b?.text.trimEnd().length ?? 0)
    if (a && b && n > 0) twin(b.at.slice(b.text.trimEnd().length - n, b.text.trimEnd().length), a.at.slice(a.text.trimEnd().length - n, a.text.trimEnd().length))
    return { kind: 'same', old, now }
  }

  function wordsIn(tokens: Token[] | undefined): Word[] {
    return leaves(tokens, 's').flatMap((leaf) => {
      const at = leaf.br ? [-1] : offsets(leaf.token, leaf.text)
      return [...leaf.text.matchAll(PIECE)].map((m) => ({
        ...leaf,
        text: m[0],
        state: 'same' as const,
        at: at.slice(m.index, m.index + m[0].length),
      }))
    })
  }

  /** Two texts merged word by word: a word is its text and its formatting (D9). */
  function merge(oldTokens: Token[] | undefined, nowTokens: Token[] | undefined): Word[] {
    const id = (w: Word) => `${w.br ? 'br' : w.text.trim() === '' ? ' ' : w.text}\0${w.path.map((p) => p.key).join('\0')}\0to ${w.to ?? ''}`
    const keyed = (tokens: Token[] | undefined) => wordsIn(tokens).map((word) => ({ word, id: id(word) }))
    const matches = align(keyed(oldTokens), keyed(nowTokens), (a, b) => a.id === b.id, () => 0, budget)
    const out: Word[] = []
    let olds: Word[] = []
    let news: Word[] = []
    /** Unchanged words since the last change, held until one says something. */
    let held: { old: Word; now: Word }[] = []
    const keep = ({ old, now }: { old: Word; now: Word }) => {
      if (now.at && old.at) twin(now.at, old.at)
      out.push({ ...now, state: 'same', old: old.at })
    }
    const flush = () => {
      for (const w of olds) out.push({ ...w, state: 'old', at: undefined, old: w.at })
      for (const w of news) out.push({ ...w, state: 'new' })
      olds = []
      news = []
      held.forEach(keep)
      held = []
    }
    for (const m of matches) {
      if (m.old && m.now) {
        held.push({ old: m.old.word, now: m.now.word })
        if (isWord(m.now.word.text)) flush()
        continue
      }
      // Only spaces or marks since the last change: one change, not two.
      if (olds.length > 0 || news.length > 0) {
        olds.push(...held.map((h) => h.old))
        news.push(...held.map((h) => h.now))
      } else held.forEach(keep)
      held = []
      if (m.old) olds.push(m.old.word)
      else if (m.now) news.push(m.now.word)
    }
    flush()
    return out
  }

  const changed = (list: readonly { state: State }[]) => list.some((w) => w.state !== 'same')

  function pair(old: Block, now: Block): Part {
    if (now.type === 'item') return nested(old, now, blocksOf((old.token as Tokens.ListItem).tokens), blocksOf((now.token as Tokens.ListItem).tokens))
    if (now.type === 'row') {
      const cells = (now.cells ?? []).map((cell, i) => merge(old.cells?.[i]?.tokens, cell.tokens))
      return cells.some(changed) ? { kind: 'cells', old, now, cells } : { kind: 'same', old, now }
    }
    if (now.type === 'list') {
      const [a, b] = [itemsOf(old.token as Tokens.List), itemsOf(now.token as Tokens.List)]
      // Numbered from elsewhere, which would otherwise show nowhere.
      return nested(old, now, a, b, a[0]?.value !== b[0]?.value)
    }
    if (now.type === 'blockquote') return nested(old, now, blocksOf((old.token as Tokens.Blockquote).tokens), blocksOf((now.token as Tokens.Blockquote).tokens))
    if (now.type === 'table') {
      const a = old.token as Tokens.Table
      const b = now.token as Tokens.Table
      const part = nested(old, now, a.rows.map((r) => rowOf(a, r)), b.rows.map((r) => rowOf(b, r)), true)
      const head = pair(rowOf(a, a.header), rowOf(b, b.header))
      if (part.kind !== 'parts') return part
      const aligned = JSON.stringify(a.align) === JSON.stringify(b.align)
      return aligned && head.kind === 'same' && part.parts.every((p) => p.kind === 'same') ? { kind: 'same', old, now } : { ...part, head }
    }
    if (now.type === 'code') {
      const lines = codeLines(old.token as Tokens.Code, now.token as Tokens.Code)
      return changed(lines) ? { kind: 'lines', old, now, lines } : { kind: 'same', old, now }
    }
    const inline = (b: Block) => (b.type === 'text' ? [b.token] : (b.token as Tokens.Paragraph).tokens)
    const merged = merge(inline(old), inline(now))
    return changed(merged) ? { kind: 'words', old, now, words: merged } : { kind: 'same', old, now }
  }

  function nested(old: Block, now: Block, olds: Block[], news: Block[], keep = false): Part {
    const parts = match(olds, news)
    return !keep && parts.every((p) => p.kind === 'same') ? { kind: 'same', old, now } : { kind: 'parts', old, now, parts }
  }

  function codeLines(old: Tokens.Code, now: Tokens.Code): CodeLine[] {
    const split = (token: Tokens.Code) => {
      const at = offsets(token, token.text)
      let from = 0
      return token.text.split('\n').map((text) => {
        const own = at.slice(from, from + text.length)
        from += text.length + 1
        return { text, at: own }
      })
    }
    return align(split(old), split(now), (a, b) => a.text === b.text, () => 0, budget).map((m): CodeLine => {
      if (!m.now) return { state: 'old', text: m.old.text, old: m.old.at }
      if (!m.old) return { state: 'new', text: m.now.text, at: m.now.at }
      twin(m.now.at, m.old.at)
      return { state: 'same', text: m.now.text, at: m.now.at, old: m.old.at }
    })
  }

  function match(olds: readonly Block[], news: readonly Block[]): Part[] {
    return align(olds, news, (a, b) => a.type === b.type && a.key === b.key, likeness, budget).map((m): Part => {
      if (!m.now) return { kind: 'old', old: m.old }
      if (!m.old) return { kind: 'new', now: m.now }
      if (!m.equal) return pair(m.old, m.now)
      // A row's key leaves out its spaces, so its words are matched to find their places.
      if (m.now.type === 'row') return pair(m.old, m.now)
      const part = equal(m.old, m.now)
      // The same source, but a reference link in it may go elsewhere.
      return links.size > 1 ? pair(m.old, m.now) : part
    })
  }

  const [olds, news] = [side('added', hunk.oldStart === 1), side('removed', hunk.newStart === 1)]
  const parts = match(olds, news)
  return { parts, offsets, twins }
}
