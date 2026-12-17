import { describe, expect, it } from 'vitest'
import { type HunkPart, diffFoldAt, hunkParts, lineCode, lineMark, parsePatch } from './patch'
import { THREE_FILES } from './samples'


const context = (n: number, from = 1) => Array.from({ length: n }, (_, i) => ` line ${from + i}`)
const removed = (n: number) => Array.from({ length: n }, (_, i) => `-old ${i + 1}`)
const added = (n: number) => Array.from({ length: n }, (_, i) => `+new ${i + 1}`)

/** A one-file patch of `body` lines under a hunk header that counts them. */
function oneHunk(body: string[], oldStart = 1): string {
  const old = body.filter((l) => l[0] !== '+').length
  const now = body.filter((l) => l[0] !== '-').length
  return ['diff --git a/a.ts b/a.ts', '--- a/a.ts', '+++ b/a.ts', `@@ -${oldStart},${old} +${oldStart},${now} @@`, ...body, ''].join('\n')
}

const partsOf = (text: string): HunkPart[][] => parsePatch(text)!.files[0]!.hunks.map(hunkParts)

describe('parsePatch', () => {
  it('parses_git_diff_file_by_file', () => {
    const patch = parsePatch(THREE_FILES)
    expect(patch).toBeDefined()
    expect(patch!.preamble).toBe('')
    const [a, b, c] = patch!.files
    expect(patch!.files).toHaveLength(3)
    expect(a).toMatchObject({ oldPath: undefined, newPath: 'web/new.ts', status: 'added', added: 2, removed: 0 })
    expect(a!.hunks[0]).toMatchObject({ oldStart: 0, oldCount: 0, newStart: 1, newCount: 2, gapBefore: 0 })
    expect(a!.hunks[0]!.lines.map((l) => [l.kind, l.raw, l.old, l.new])).toEqual([
      ['added', '+export const a = 1\n', undefined, 1],
      ['added', '+export const b = 2\n', undefined, 2],
    ])
    expect(b).toMatchObject({ oldPath: 'old.txt', newPath: undefined, status: 'deleted', added: 0, removed: 1 })
    expect(b!.hunks[0]).toMatchObject({ oldStart: 1, oldCount: 1, newStart: 0, newCount: 0 })
    expect(c).toMatchObject({ oldPath: 'lib/mod.rs', newPath: 'lib/mod.rs', status: 'modified', added: 1, removed: 1 })
    expect(c!.hunks[0]!.header).toBe('@@ -1,3 +1,3 @@ fn main\n')
    expect(c!.hunks[0]!.lines.map((l) => [l.kind, l.old, l.new])).toEqual([
      ['context', 1, 1],
      ['removed', 2, undefined],
      ['added', undefined, 2],
      ['context', 3, 3],
    ])
    expect(c!.headerLines).toEqual([
      'diff --git a/lib/mod.rs b/lib/mod.rs\n',
      'index 2222222..3333333 100644\n',
      '--- a/lib/mod.rs\n',
      '+++ b/lib/mod.rs\n',
    ])
  })

  it('hunk_counts_must_match_or_the_patch_does_not_parse', () => {
    const base = ['diff --git a/a.ts b/a.ts', '--- a/a.ts', '+++ b/a.ts']
    expect(parsePatch([...base, '@@ -1,3 +1,4 @@', ' a', '-b', '+c', ''].join('\n'))).toBeUndefined()
    // Too many lines: the extra one is not a file start.
    expect(parsePatch([...base, '@@ -1,1 +1,1 @@', '-a', '+b', ' c', ''].join('\n'))).toBeUndefined()
    expect(parsePatch([...base, '@@ -1,3 +1,4 @@', ' a', '-b', '+c', '+d', ' e', ''].join('\n'))).toBeDefined()
    // Other text fails too, and nothing throws.
    for (const text of ['', 'hello\n', '+a\n-b\n', '@@ -1 +1 @@\n-a\n+b\n', `${THREE_FILES}trailing words\n`]) {
      expect(parsePatch(text), JSON.stringify(text)).toBeUndefined()
    }
  })

  it('gaps_between_hunks_count_unchanged_lines', () => {
    const text = [
      'diff --git a/a.ts b/a.ts',
      '--- a/a.ts',
      '+++ b/a.ts',
      '@@ -1,4 +1,4 @@',
      ...context(3),
      '-x',
      '+y',
      '@@ -23,4 +23,5 @@',
      ...context(4, 23),
      '+z',
      'diff --git a/b.ts b/b.ts',
      '--- a/b.ts',
      '+++ b/b.ts',
      '@@ -41,2 +41,2 @@',
      '-p',
      '+q',
      ' r',
      '',
    ].join('\n')
    const files = parsePatch(text)!.files
    expect(files[0]!.hunks.map((h) => h.gapBefore)).toEqual([0, 18])
    expect(files[1]!.hunks.map((h) => h.gapBefore)).toEqual([40])
  })

  it('renames_modes_and_binary_files_parse', () => {
    const text = [
      'diff --git a/old name.ts b/new name.ts',
      'similarity index 100%',
      'rename from old name.ts',
      'rename to new name.ts',
      'diff --git a/run.sh b/run.sh',
      'old mode 100644',
      'new mode 100755',
      'diff --git a/logo.png b/logo.png',
      'index 4444444..5555555 100644',
      'Binary files a/logo.png and b/logo.png differ',
      'diff --git "a/caf\\303\\251 menu.md" "b/caf\\303\\251 menu.md"',
      'index 6666666..7777777 100644',
      '--- "a/caf\\303\\251 menu.md"',
      '+++ "b/caf\\303\\251 menu.md"',
      '@@ -1 +1 @@',
      '-a',
      '+b',
      '',
    ].join('\n')
    const files = parsePatch(text)!.files
    expect(files.map((f) => [f.status, f.oldPath, f.newPath, f.hunks.length])).toEqual([
      ['renamed', 'old name.ts', 'new name.ts', 0],
      ['mode', 'run.sh', 'run.sh', 0],
      ['binary', 'logo.png', 'logo.png', 0],
      ['modified', 'café menu.md', 'café menu.md', 1],
    ])
  })

  it('mnemonic_prefixes_are_stripped', () => {
    // `diff.mnemonicPrefix` writes i/, w/, c/ or o/ for a/ and b/: the same file, not a rename.
    const file = (from: string, to: string, path: string) =>
      [`diff --git ${from}${path} ${to}${path}`, 'index 1111111..2222222 100644', `--- ${from}${path}`, `+++ ${to}${path}`, '@@ -1 +1 @@', '-a', '+b'].join('\n')
    const text = [file('i/', 'w/', 'web/x.ts'), file('c/', 'w/', 'b/y.ts'), file('o/', 'i/', 'z.md'), ''].join('\n')
    const files = parsePatch(text)!.files
    expect(files.map((f) => [f.oldPath, f.newPath, f.status])).toEqual([
      ['web/x.ts', 'web/x.ts', 'modified'],
      ['b/y.ts', 'b/y.ts', 'modified'],
      ['z.md', 'z.md', 'modified'],
    ])
    // A header-only file with mnemonic prefixes keeps its path too.
    const mode = parsePatch(['diff --git i/run.sh w/run.sh', 'old mode 100644', 'new mode 100755', ''].join('\n'))!.files[0]!
    expect([mode.oldPath, mode.newPath, mode.status]).toEqual(['run.sh', 'run.sh', 'mode'])
  })

  it('plain_unified_diff_parses', () => {
    const text = [
      '--- old/a.py\t2026-12-17 10:00:00.000000000 +0000',
      '+++ new/a.py\t2026-12-17 10:01:00.000000000 +0000',
      '@@ -1,2 +1,2 @@',
      ' import os',
      '-print(1)',
      '+print(2)',
      '--- old/b.py\t2026-12-17 10:00:00.000000000 +0000',
      '+++ new/b.py\t2026-12-17 10:01:00.000000000 +0000',
      '@@ -1 +1 @@',
      '-x = 1',
      '+x = 2',
      '',
    ].join('\n')
    const files = parsePatch(text)!.files
    expect(files.map((f) => [f.oldPath, f.newPath, f.status, f.added, f.removed])).toEqual([
      ['old/a.py', 'new/a.py', 'modified', 1, 1],
      ['old/b.py', 'new/b.py', 'modified', 1, 1],
    ])
  })

  it('text_before_the_first_file_is_kept', () => {
    const show = 'commit 0123abc\nAuthor: A Person <a@example.com>\nDate:   Thu Dec 17 2026\n\n    Fix the thing\n\n'
    const patch = parsePatch(show + THREE_FILES)!
    expect(patch.preamble).toBe(show)
    expect(patch.files).toHaveLength(3)
  })

  it('no_newline_marker_parses', () => {
    const text = [
      'diff --git a/a.txt b/a.txt',
      '--- a/a.txt',
      '+++ b/a.txt',
      '@@ -1,2 +1,2 @@',
      ' same',
      '-old',
      '\\ No newline at end of file',
      '+new',
      '\\ No newline at end of file',
    ].join('\n')
    const lines = parsePatch(text)!.files[0]!.hunks[0]!.lines
    expect(lines.map((l) => [l.kind, l.raw, l.noNewline])).toEqual([
      ['context', ' same\n', undefined],
      ['removed', '-old\n', '\\ No newline at end of file\n'],
      ['added', '+new\n', '\\ No newline at end of file'],
    ])
  })

  it('file_raw_is_exactly_its_part_of_the_patch', () => {
    const preamble = 'commit 0123abc\n\n    A message\n\n'
    const blanks = THREE_FILES.replace('diff --git a/old.txt', '\n  \ndiff --git a/old.txt')
    for (const text of [THREE_FILES, preamble + THREE_FILES, THREE_FILES.slice(0, -1), blanks, `${THREE_FILES}\n  \n`, 'diff --git a/a b/a\r\n--- a/a\r\n+++ b/a\r\n@@ -1 +1 @@\r\n-a\r\n+b\r\n']) {
      const patch = parsePatch(text)!
      expect(patch, JSON.stringify(text)).toBeDefined()
      expect(patch.preamble + patch.files.map((f) => f.raw).join('') + patch.trailer).toBe(text)
      // Each file's raw is its header lines, its hunks as written, then any blank lines before the next file.
      for (const file of patch.files) {
        const rebuilt =
          file.headerLines.join('') + file.hunks.map((h) => h.header + h.lines.map((l) => l.raw + (l.noNewline ?? '')).join('')).join('') + file.blankAfter
        expect(rebuilt).toBe(file.raw)
      }
    }
    expect(parsePatch(THREE_FILES)!.files[1]!.raw).toBe(
      'diff --git a/old.txt b/old.txt\ndeleted file mode 100644\nindex 1111111..0000000\n--- a/old.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-gone\n',
    )
  })

  it('blank_lines_after_files_are_kept', () => {
    // Blank or white space lines after a file's last hunk or header are kept as text (D18 as built).
    const between = THREE_FILES.replace('diff --git a/old.txt', '\n \t\ndiff --git a/old.txt')
    const patch = parsePatch(`${between}\n\n  \n`)!
    expect(patch).toBeDefined()
    expect(patch.files.map((f) => f.blankAfter)).toEqual(['\n \t\n', '', ''])
    expect(patch.files[0]!.raw.endsWith('+export const b = 2\n\n \t\n')).toBe(true)
    expect(patch.trailer).toBe('\n\n  \n')
    expect(parsePatch(THREE_FILES)!.trailer).toBe('')
    // After a header-only file too.
    const header = 'diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n\n'
    expect(parsePatch(header)!.trailer).toBe('\n')
    // Blank lines between hunks, or other text after them, still fail.
    expect(parsePatch(THREE_FILES.replace('@@ -1,3 +1,3 @@ fn main', '\n@@ -1,3 +1,3 @@ fn main'))).toBeUndefined()
    expect(parsePatch(`${THREE_FILES}\n-- \n2.47.0\n`)).toBeUndefined()
  })

  it('empty_context_lines_parse', () => {
    // An editor that strips trailing white space leaves a context line empty.
    const text = ['diff --git a/a.py b/a.py', '--- a/a.py', '+++ b/a.py', '@@ -1,3 +1,3 @@', 'def f():', '', '-    return 1', '+    return 2', ''].join('\n')
    expect(parsePatch(text)).toBeUndefined()
    const fixed = text.replace('\ndef f():', '\n def f():')
    const lines = parsePatch(fixed)!.files[0]!.hunks[0]!.lines
    expect(lines.map((l) => [l.kind, l.raw, l.old, l.new])).toEqual([
      ['context', ' def f():\n', 1, 1],
      ['context', '\n', 2, 2],
      ['removed', '-    return 1\n', 3, undefined],
      ['added', '+    return 2\n', undefined, 3],
    ])
    expect(lines.map(lineMark)).toEqual([' ', '', '-', '+'])
    expect(lines.map(lineCode)).toEqual(['def f():', '', '    return 1', '    return 2'])
    expect(parsePatch(fixed.replace(/\n/g, '\r\n'))!.files[0]!.hunks[0]!.lines[1]!.raw).toBe('\r\n')
  })

  it('a_5000_line_patch_parses_in_linear_time', () => {
    const body: string[] = []
    for (let i = 0; i < 1_000; i++) body.push(' same', '-old', '-old', '+new', '+new')
    const text = oneHunk(body)
    expect(text.split('\n').length).toBeGreaterThan(5_000)
    parsePatch(text)
    const start = performance.now()
    const patch = parsePatch(text)
    expect(performance.now() - start).toBeLessThan(200)
    expect(patch!.files[0]!.hunks[0]!.lines).toHaveLength(5_000)
  })
})

describe('hunkParts', () => {
  it('hunk_parts_pair_removed_and_added_runs', () => {
    const parts = partsOf(oneHunk([' a', '-b', '-c', '+d', ' e', '+f', ' g', '-h']))[0]!
    expect(
      parts.map((p) =>
        p.kind === 'context' ? p.line.raw : { removed: p.removed.map((l) => l.raw), added: p.added.map((l) => l.raw) },
      ),
    ).toEqual([
      ' a\n',
      { removed: ['-b\n', '-c\n'], added: ['+d\n'] },
      ' e\n',
      { removed: [], added: ['+f\n'] },
      ' g\n',
      { removed: ['-h\n'], added: [] },
    ])
  })

  it('hunk_parts_keep_interleaved_changes_in_order', () => {
    const parts = partsOf(oneHunk(['-a', '+b', '-c', '+d']))[0]!
    expect(parts.map((p) => (p.kind === 'change' ? [p.removed.map((l) => l.raw), p.added.map((l) => l.raw)] : p.kind))).toEqual([
      [['-a\n'], ['+b\n']],
      [['-c\n'], ['+d\n']],
    ])
  })
})

describe('diffFoldAt', () => {
  it('diff_fold_counts_lines_of_code', () => {
    expect(diffFoldAt(partsOf(oneHunk(context(20))))).toBeUndefined()
    expect(diffFoldAt(partsOf(oneHunk(context(21))))).toEqual({ part: 20, removed: 0, added: 0 })
    // A new file of 300 lines: one added run, folded after 20.
    expect(diffFoldAt(partsOf(oneHunk(added(300), 0)))).toEqual({ part: 0, removed: 0, added: 20 })
    // A mixed run reached with 10 lines left shows 5 of each side.
    expect(diffFoldAt(partsOf(oneHunk([...context(10), ...removed(30), ...added(30)])))).toEqual({ part: 10, removed: 5, added: 5 })
    // 2 removed and 30 added, reached with 10 left: both removed and 5 added.
    expect(diffFoldAt(partsOf(oneHunk([...context(10), ...removed(2), ...added(30)])))).toEqual({ part: 10, removed: 2, added: 5 })
    // 9 left: each side shows ⌈9/2⌉ = 5.
    expect(diffFoldAt(partsOf(oneHunk([...context(11), ...removed(30), ...added(30)])))).toEqual({ part: 11, removed: 5, added: 5 })
    // A mixed run whose sides both show whole folds at the next part, or not at all.
    expect(diffFoldAt(partsOf(oneHunk([...context(17), ...removed(2), ...added(2)])))).toBeUndefined()
    expect(diffFoldAt(partsOf(oneHunk([...context(17), ...removed(2), ...added(2), ...context(1)])))).toEqual({ part: 18, removed: 0, added: 0 })
    // Hunk headers don't count: two hunks of 10 lines are 20 lines.
    const two = [
      'diff --git a/a.ts b/a.ts',
      '--- a/a.ts',
      '+++ b/a.ts',
      '@@ -1,10 +1,10 @@',
      ...context(10),
      '@@ -40,11 +40,11 @@',
      ...context(11, 40),
      '',
    ].join('\n')
    expect(diffFoldAt(partsOf(two.replace('@@ -40,11 +40,11 @@', '@@ -40,10 +40,10 @@').replace(' line 50\n', '')))).toBeUndefined()
    expect(diffFoldAt(partsOf(two))).toEqual({ part: 20, removed: 0, added: 0 })
  })
})
