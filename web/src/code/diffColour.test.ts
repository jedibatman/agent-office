import { Blob as NodeBlob } from 'node:buffer'
import { describe, expect, it } from 'vitest'
import { colourHunk } from './diffColour'
import { startHighlighter, whenSettled } from './highlight'
import { parsePatch } from './patch'

// jsdom's Blob has no `stream()`, which Shiki's engine reads its inlined binary with.
globalThis.Blob = NodeBlob as unknown as typeof Blob

describe('colourHunk', () => {
  it('diff_sides_are_coloured_as_whole_runs', async () => {
    startHighlighter()
    const h = await whenSettled(20_000)
    if (!h) throw new Error('the highlighter did not load')
    expect(await h.prepare('typescript')).toBe(true)
    // A comment opened on a context line runs over the added line; a template
    // string opened on a removed line runs over the next removed line.
    const text = [
      'diff --git a/a.ts b/a.ts',
      '--- a/a.ts',
      '+++ b/a.ts',
      '@@ -1,5 +1,3 @@',
      ' /*',
      '+ added inside comment',
      '  */',
      '-const s = `',
      '-inside template',
      '-`',
      '',
    ].join('\n')
    const hunk = parsePatch(text)!.files[0]!.hunks[0]!
    const colours = colourHunk(h, hunk, 'typescript')
    expect(colours).toBeDefined()
    const colourOf = (code: string, word: string) =>
      h.highlight(code, 'typescript')!.flat().find((t) => t.text.includes(word))!.light
    const comment = colourOf('/* note */', 'note')
    const string = colourOf('const s = `note`', 'note')
    expect(comment).toBeDefined()
    expect(string).toBeDefined()
    expect(comment).not.toBe(string)

    const [, addedLine, , , insideTemplate] = hunk.lines
    const words = (line: typeof addedLine) => colours!.get(line!)!.filter((t) => t.text.trim() !== '')
    expect(words(addedLine).length).toBeGreaterThan(0)
    for (const t of words(addedLine)) expect(t.light, t.text).toBe(comment)
    for (const t of words(insideTemplate)) expect(t.light, t.text).toBe(string)
    // Each line's tokens join to its text without the mark; the marks are never coloured.
    for (const line of hunk.lines) {
      expect(colours!.get(line)!.map((t) => t.text).join('')).toBe(line.raw.slice(1).replace(/\n$/, ''))
    }
  }, 30_000)
})
