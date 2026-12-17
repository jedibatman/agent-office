// Patch text as `git diff` or `diff -u` prints it, parsed in the browser
// (add-code-blocks D6, D18): files, their extended headers, and hunks whose
// lines must match their counts. Anything else fails the parse, and the view
// draws the text as code. One pass over the lines; every line keeps its line
// break, so the parts joined are exactly the text.

import { FOLD_AT } from './lines'

export type LineKind = 'context' | 'removed' | 'added'

export interface PatchLine {
  kind: LineKind
  /** The line as written, mark and line break included. */
  raw: string
  /** Old and new line numbers; absent on the side the line isn't on. */
  old?: number
  new?: number
  /** A following "\ No newline at end of file" line, as written. */
  noNewline?: string
}

export interface Hunk {
  /** The "@@" line as written. */
  header: string
  oldStart: number
  oldCount: number
  newStart: number
  newCount: number
  /** Unchanged lines between the previous hunk (or line 1) and this one. */
  gapBefore: number
  lines: PatchLine[]
}

export interface PatchFile {
  /** This file's part of the patch, exactly (what Copy writes). */
  raw: string
  /** Its header lines as written. */
  headerLines: string[]
  oldPath?: string
  newPath?: string
  status: 'added' | 'deleted' | 'modified' | 'renamed' | 'copied' | 'mode' | 'binary'
  added: number
  removed: number
  hunks: Hunk[]
  /** Blank or white space lines between this file and the next, as written (part of `raw`). */
  blankAfter: string
}

export interface Patch {
  preamble: string
  files: PatchFile[]
  /** Blank or white space lines after the last file, as written. */
  trailer: string
}

/** A hunk's lines grouped into context rows and runs of changes (removed, then added). */
export type HunkPart = { kind: 'context'; line: PatchLine } | { kind: 'change'; removed: PatchLine[]; added: PatchLine[] }

/** Where a file folds (D8): the part (counted over all its hunks) where line 20 falls, and how many of its removed and added lines show. */
export interface FoldPoint {
  part: number
  removed: number
  added: number
}

/** Extended header lines git writes between `diff --git` and the hunks. */
const EXTENDED = [
  'old mode ',
  'new mode ',
  'deleted file mode ',
  'new file mode ',
  'similarity index ',
  'dissimilarity index ',
  'rename from ',
  'rename to ',
  'copy from ',
  'copy to ',
  'index ',
  'Binary files ',
]

const HUNK = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/

/** `text` split after each "\n"; the last line may have none. */
function splitAfterBreaks(text: string): string[] {
  const out: string[] = []
  let start = 0
  for (let at = text.indexOf('\n'); at !== -1; at = text.indexOf('\n', start)) {
    out.push(text.slice(start, at + 1))
    start = at + 1
  }
  if (start < text.length) out.push(text.slice(start))
  return out
}

/** A line of nothing but spaces and tabs (and its line break). */
const isBlank = (line: string) => /^[ \t]*\r?\n?$/.test(line)

/** A line's mark: its first character, or nothing for a context line left empty by a stripped trailing space. */
export function lineMark(line: PatchLine): string {
  const first = line.raw[0]
  return first === ' ' || first === '-' || first === '+' ? first : ''
}

/** A line's code: its text without the mark and the line break. */
export function lineCode(line: PatchLine): string {
  return line.raw.slice(lineMark(line).length).replace(/\n$/, '')
}

/** A line without its line break (and a `\r` before it). */
const bare = (line: string) => line.replace(/\r?\n$/, '')

const ESCAPES: Record<string, number> = { a: 7, b: 8, t: 9, n: 10, v: 11, f: 12, r: 13, '"': 34, '\\': 92 }

/** A path git quoted (`"a/caf\303\251.md"`): its C escapes and octal bytes read as UTF-8, and the text after it; undefined if malformed. */
function unquote(quoted: string): { path: string; rest: string } | undefined {
  const bytes: number[] = []
  const encoder = new TextEncoder()
  for (let i = 1; i < quoted.length; i++) {
    const c = quoted[i]!
    if (c === '"') return { path: new TextDecoder().decode(new Uint8Array(bytes)), rest: quoted.slice(i + 1) }
    if (c !== '\\') {
      bytes.push(...encoder.encode(c))
      continue
    }
    const octal = /^[0-7]{1,3}/.exec(quoted.slice(i + 1))?.[0]
    const next = quoted[i + 1] ?? ''
    if (octal) {
      bytes.push(parseInt(octal, 8) & 0xff)
      i += octal.length
    } else if (next in ESCAPES) {
      bytes.push(ESCAPES[next]!)
      i += 1
    } else return undefined
  }
  return undefined
}

const strip = (path: string, prefix: string | undefined) => (prefix && path.startsWith(prefix) ? path.slice(prefix.length) : path)

/** A path as a `---`/`+++` or rename line writes it: unquoted, without a timestamp after a tab; undefined for /dev/null. */
function readPath(text: string, prefix: string | undefined): string | undefined {
  let path = text
  if (path.startsWith('"')) path = unquote(path)?.path ?? path
  else {
    const tab = path.indexOf('\t')
    if (tab !== -1) path = path.slice(0, tab)
  }
  return path === '/dev/null' ? undefined : strip(path, prefix)
}

/** A path's one-letter prefix (`a/`, or with `diff.mnemonicPrefix` `i/`, `w/`, `c/` or `o/`), if it has one. */
const prefixOf = (path: string) => (/^[a-z]\//.test(path) ? path.slice(0, 2) : undefined)

/** A `diff --git` line's paths, and the prefix each side's paths carry (`a/` and `b/` unless the line shows others). */
interface GitPaths {
  oldPath?: string
  newPath?: string
  oldPrefix: string
  newPrefix: string
}

/** The paths of a `diff --git <old> <new>` line, each without its one-letter prefix. */
function gitPaths(rest: string): GitPaths {
  const read = (old: string, now: string): GitPaths => {
    const oldPrefix = prefixOf(old.startsWith('"') ? old.slice(1) : old) ?? 'a/'
    const newPrefix = prefixOf(now.startsWith('"') ? now.slice(1) : now) ?? 'b/'
    return { oldPath: readPath(old, oldPrefix), newPath: readPath(now, newPrefix), oldPrefix, newPrefix }
  }
  const none: GitPaths = { oldPrefix: 'a/', newPrefix: 'b/' }
  if (rest.startsWith('"')) {
    const first = unquote(rest)
    if (!first) return none
    const prefix = prefixOf(first.path) ?? 'a/'
    const now = first.rest.trimStart()
    const newPrefix = prefixOf(now.startsWith('"') ? now.slice(1) : now) ?? 'b/'
    return { oldPath: strip(first.path, prefix), newPath: readPath(now, newPrefix), oldPrefix: prefix, newPrefix }
  }
  const quoted = rest.indexOf(' "')
  if (quoted !== -1) return read(rest.slice(0, quoted), rest.slice(quoted + 1))
  // Unquoted: the same path both sides splits in the middle; otherwise at " b/", or at the
  // first " <letter>/" when the old side has a mnemonic prefix.
  const middle = (rest.length - 1) / 2
  if (Number.isInteger(middle) && rest[middle] === ' ' && rest.slice(2, middle) === rest.slice(middle + 3)) {
    return read(rest.slice(0, middle), rest.slice(middle + 1))
  }
  let at = rest.indexOf(' b/')
  if (at === -1 && prefixOf(rest) !== 'a/') at = rest.search(/ [a-z]\//)
  return at === -1 ? none : read(rest.slice(0, at), rest.slice(at + 1))
}

/** Whether a file starts at line `i`: `diff --git`, or a `--- ` line followed by a `+++ ` line. */
function fileStarts(lines: readonly string[], i: number): boolean {
  const line = lines[i]
  if (line === undefined) return false
  return line.startsWith('diff --git ') || (line.startsWith('--- ') && (lines[i + 1]?.startsWith('+++ ') ?? false))
}

/** The patch's files, or undefined if any line doesn't fit D18's rules. Never throws. */
export function parsePatch(text: string): Patch | undefined {
  try {
    return parse(splitAfterBreaks(text))
  } catch {
    return undefined
  }
}

function parse(lines: string[]): Patch | undefined {
  let i = 0
  while (i < lines.length && !fileStarts(lines, i)) i++
  if (i === lines.length) return undefined
  const preamble = lines.slice(0, i).join('')
  const files: PatchFile[] = []
  while (i < lines.length) {
    const start = i
    const file = readFile(lines, i)
    if (!file) return undefined
    // Blank lines after a file belong to it when another file follows, else to the trailer.
    let next = file.end
    while (next < lines.length && isBlank(lines[next]!)) next++
    if (next === lines.length) {
      file.value.raw = lines.slice(start, file.end).join('')
      files.push(file.value)
      return { preamble, files, trailer: lines.slice(file.end).join('') }
    }
    if (!fileStarts(lines, next)) return undefined
    file.value.blankAfter = lines.slice(file.end, next).join('')
    file.value.raw = lines.slice(start, next).join('')
    files.push(file.value)
    i = next
  }
  return { preamble, files, trailer: '' }
}

function readFile(lines: string[], from: number): { value: PatchFile; end: number } | undefined {
  let i = from
  const headerLines: string[] = []
  let oldPath: string | undefined
  let newPath: string | undefined
  let git = false
  let prefixes = { old: 'a/', new: 'b/' }
  const seen = new Set<string>()
  if (lines[i]!.startsWith('diff --git ')) {
    git = true
    const paths = gitPaths(bare(lines[i]!).slice('diff --git '.length))
    ;({ oldPath, newPath } = paths)
    prefixes = { old: paths.oldPrefix, new: paths.newPrefix }
    headerLines.push(lines[i++]!)
    for (; i < lines.length; i++) {
      const line = lines[i]!
      const kind = EXTENDED.find((p) => line.startsWith(p))
      if (!kind) break
      seen.add(kind)
      const value = bare(line).slice(kind.length)
      if (kind === 'rename from ' || kind === 'copy from ') oldPath = readPath(value, undefined)
      if (kind === 'rename to ' || kind === 'copy to ') newPath = readPath(value, undefined)
      headerLines.push(line)
    }
  }
  let dashed = false
  if (lines[i]?.startsWith('--- ') && lines[i + 1]?.startsWith('+++ ')) {
    oldPath = readPath(bare(lines[i]!).slice(4), git ? prefixes.old : undefined)
    newPath = readPath(bare(lines[i + 1]!).slice(4), git ? prefixes.new : undefined)
    headerLines.push(lines[i]!, lines[i + 1]!)
    i += 2
    dashed = true
  }
  // A git file needs a path from somewhere; without one it isn't a file we can name.
  if (git && oldPath === undefined && newPath === undefined) return undefined
  if (seen.has('new file mode ')) oldPath = undefined
  if (seen.has('deleted file mode ')) newPath = undefined
  const hunks: Hunk[] = []
  let added = 0
  let removed = 0
  let lastOld = 0
  while (lines[i]?.startsWith('@@ ')) {
    const hunk = readHunk(lines, i, lastOld)
    if (!hunk) return undefined
    i = hunk.end
    const h = hunk.value
    lastOld = h.oldCount > 0 ? h.oldStart + h.oldCount - 1 : h.oldStart
    for (const line of h.lines) {
      if (line.kind === 'added') added++
      else if (line.kind === 'removed') removed++
    }
    hunks.push(h)
  }
  // A plain `diff -u` file needs its hunks; a git file may be a header only.
  if (!git && hunks.length === 0) return undefined
  if (dashed && hunks.length === 0 && !seen.has('Binary files ')) return undefined
  let status: PatchFile['status'] = 'modified'
  if (seen.has('Binary files ')) status = 'binary'
  else if (seen.has('rename from ')) status = 'renamed'
  else if (seen.has('copy from ')) status = 'copied'
  else if (oldPath === undefined) status = 'added'
  else if (newPath === undefined) status = 'deleted'
  else if (hunks.length === 0 && seen.has('new mode ')) status = 'mode'
  return { value: { raw: '', headerLines, oldPath, newPath, status, added, removed, hunks, blankAfter: '' }, end: i }
}

function readHunk(lines: string[], from: number, lastOld: number): { value: Hunk; end: number } | undefined {
  const header = lines[from]!
  const m = HUNK.exec(header)
  if (!m) return undefined
  const oldStart = Number(m[1])
  const oldCount = m[2] === undefined ? 1 : Number(m[2])
  const newStart = Number(m[3])
  const newCount = m[4] === undefined ? 1 : Number(m[4])
  const firstOld = oldCount > 0 ? oldStart : oldStart + 1
  const out: PatchLine[] = []
  let oldLeft = oldCount
  let newLeft = newCount
  let oldAt = oldStart
  let newAt = newStart
  let i = from + 1
  for (; oldLeft > 0 || newLeft > 0; i++) {
    const line = lines[i]
    if (line === undefined) return undefined
    const mark = line[0]
    if (mark === ' ' && oldLeft > 0 && newLeft > 0) {
      out.push({ kind: 'context', raw: line, old: oldAt++, new: newAt++ })
      oldLeft--
      newLeft--
    } else if (mark === '-' && oldLeft > 0) {
      out.push({ kind: 'removed', raw: line, old: oldAt++ })
      oldLeft--
    } else if (mark === '+' && newLeft > 0) {
      out.push({ kind: 'added', raw: line, new: newAt++ })
      newLeft--
    } else if ((line === '\n' || line === '\r\n') && oldLeft > 0 && newLeft > 0) {
      // A context line whose space was stripped.
      out.push({ kind: 'context', raw: line, old: oldAt++, new: newAt++ })
      oldLeft--
      newLeft--
    } else if (mark === '\\' && out.length > 0 && out.at(-1)!.noNewline === undefined) {
      out.at(-1)!.noNewline = line
    } else return undefined
  }
  // The marker can follow the hunk's last line too.
  const last = out.at(-1)
  if (last && last.noNewline === undefined && lines[i]?.startsWith('\\')) last.noNewline = lines[i++]
  const value: Hunk = { header, oldStart, oldCount, newStart, newCount, gapBefore: Math.max(0, firstOld - lastOld - 1), lines: out }
  return { value, end: i }
}

/** A hunk's lines as context rows and runs of changes, in patch order: a removed line after an added one starts a new run. */
export function hunkParts(hunk: Hunk): HunkPart[] {
  const parts: HunkPart[] = []
  let run: Extract<HunkPart, { kind: 'change' }> | undefined
  for (const line of hunk.lines) {
    if (line.kind === 'context') {
      run = undefined
      parts.push({ kind: 'context', line })
      continue
    }
    if (!run || (line.kind === 'removed' && run.added.length > 0)) {
      run = { kind: 'change', removed: [], added: [] }
      parts.push(run)
    }
    run[line.kind].push(line)
  }
  return parts
}

/** Lines of code in a part: context, removed and added lines. */
const size = (part: HunkPart) => (part.kind === 'context' ? 1 : part.removed.length + part.added.length)

/**
 * Where a file of `parts` (one list per hunk) folds (D8): undefined for 20
 * lines of code or fewer. Otherwise line 20 falls in a part: after it, or
 * inside a run with one side only, the fold falls right after line 20; inside
 * a run with both sides, each side shows min(its length, ⌈r/2⌉) of its lines,
 * with r of the run's lines before the fold point. If that shows both sides
 * whole, the fold moves to the next part, or there is none.
 */
export function diffFoldAt(parts: readonly (readonly HunkPart[])[]): FoldPoint | undefined {
  const flat = parts.flat()
  if (flat.reduce((n, p) => n + size(p), 0) <= FOLD_AT) return undefined
  let left = FOLD_AT
  for (const [index, part] of flat.entries()) {
    const n = size(part)
    if (n <= left) {
      left -= n
      continue
    }
    if (part.kind === 'context' || left === 0) return { part: index, removed: 0, added: 0 }
    if (part.removed.length === 0 || part.added.length === 0) {
      return { part: index, removed: part.removed.length > 0 ? left : 0, added: part.added.length > 0 ? left : 0 }
    }
    const each = Math.ceil(left / 2)
    const removed = Math.min(part.removed.length, each)
    const added = Math.min(part.added.length, each)
    // Both sides show whole: the fold moves to the next part, or there is none.
    if (removed === part.removed.length && added === part.added.length) {
      return index + 1 < flat.length ? { part: index + 1, removed: 0, added: 0 } : undefined
    }
    return { part: index, removed, added }
  }
  return undefined
}

/** Whether a fence's language asks for the diff view: `diff` or `patch`, in any case (D19). */
export function isDiffFence(language: string | undefined): boolean {
  const word = language?.toLowerCase()
  return word === 'diff' || word === 'patch'
}

/** The path a file's language comes from (D11): the new path, or the old one for a deleted file. */
export function languagePath(file: PatchFile): string | undefined {
  return file.newPath ?? file.oldPath
}
