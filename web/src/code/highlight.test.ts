import { Blob as NodeBlob } from 'node:buffer'
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import type { Highlighter, Load, TokenLine } from './highlight'
import { splitLines } from './lines'
import { SAMPLES } from './samples'

// jsdom's Blob has no `stream()`, which Shiki's engine reads its inlined binary with.
globalThis.Blob = NodeBlob as unknown as typeof Blob

type Seam = typeof import('./highlight')
type Adapter = typeof import('./shiki')

/** A fresh copy of the seam (and the adapter), so each test starts it once. */
async function fresh(): Promise<{ seam: Seam; adapter: Adapter }> {
  vi.resetModules()
  return { seam: await import('./highlight'), adapter: await import('./shiki') }
}


/** Every token of `lines` joined per line. */
const joined = (lines: readonly TokenLine[]) => lines.map((line) => line.map((t) => t.text).join(''))
const coloured = (line: TokenLine) => line.some((t) => t.light !== undefined || t.dark !== undefined)

describe('the Shiki adapter behind the seam', () => {
  let seam: Seam
  let adapter: Adapter
  let h: Highlighter

  beforeAll(async () => {
    ;({ seam, adapter } = await fresh())
    seam.startHighlighter()
    const ready = await seam.whenSettled(20_000)
    if (!ready) throw new Error('the highlighter did not load')
    h = ready
  }, 30_000)

  it('highlighter_tokens_join_back_to_each_line', async () => {
    expect(Object.keys(SAMPLES).sort()).toEqual(adapter.LANGUAGES.map((l) => l.id).sort())
    // One token line per row of `splitLines`, each joining to the row's text;
    // text ending in a line break has no empty last row (design D9).
    const rows = (code: string) => splitLines(code).map((l) => l.text)
    for (const [id, sample] of Object.entries(SAMPLES)) for (const code of [sample, `${sample}\n`]) {
      expect(await h.prepare(id), id).toBe(true)
      const lines = seam.highlightCode(h, code, id)
      expect(lines, id).toBeDefined()
      expect(lines!.length, id).toBe(splitLines(code).length)
      expect(joined(lines!), id).toEqual(rows(code))
      expect(lines!.some(coloured), id).toBe(true)
      for (const line of lines!) {
        for (const t of line) {
          for (const c of [t.light, t.dark]) if (c !== undefined) expect(c, id).toMatch(/^#[0-9a-f]{6}$/)
        }
      }
    }
    // A line break with a carriage return keeps it in the line's text.
    const crlf = 'const a = 1\r\nconst b = 2\r\n'
    expect(joined(seam.highlightCode(h, crlf, 'typescript')!)).toEqual(['const a = 1\r', 'const b = 2\r'])
    // A blank last line before the final break is a row of its own.
    expect(joined(seam.highlightCode(h, 'const a = 1\n\n', 'typescript')!)).toEqual(['const a = 1', ''])
    expect(joined(seam.highlightCode(h, '', 'typescript')!)).toEqual([''])
  })

  it('every_starting_language_resolves', () => {
    const expected: Record<string, string> = {
      typescript: 'typescript',
      ts: 'typescript',
      TS: 'typescript',
      tsx: 'tsx',
      javascript: 'javascript',
      js: 'javascript',
      rust: 'rust',
      rs: 'rust',
      python: 'python',
      py: 'python',
      go: 'go',
      golang: 'go',
      java: 'java',
      csharp: 'csharp',
      cs: 'csharp',
      'c#': 'csharp',
      json: 'json',
      yaml: 'yaml',
      yml: 'yaml',
      toml: 'toml',
      bash: 'shellscript',
      sh: 'shellscript',
      shell: 'shellscript',
      zsh: 'shellscript',
      sql: 'sql',
      css: 'css',
      html: 'html',
      markdown: 'markdown',
      md: 'markdown',
      diff: 'diff',
      patch: 'diff',
    }
    for (const [name, id] of Object.entries(expected)) expect(h.language(name), name).toBe(id)
  })

  it('file_paths_resolve_by_extension', () => {
    const expected: Record<string, string | undefined> = {
      'src/a.ts': 'typescript',
      'web/b.tsx': 'tsx',
      'c.mjs': 'javascript',
      'lib.rs': 'rust',
      'x.py': 'python',
      'main.go': 'go',
      'A.java': 'java',
      'B.cs': 'csharp',
      'd.json': 'json',
      'e.yml': 'yaml',
      'Cargo.toml': 'toml',
      'run.sh': 'shellscript',
      'q.sql': 'sql',
      's.css': 'css',
      'i.html': 'html',
      'README.md': 'markdown',
      Makefile: undefined,
      noext: undefined,
    }
    for (const [path, id] of Object.entries(expected)) expect(h.languageForPath(path), path).toBe(id)
  })

  it('unknown_or_missing_language_stays_uncoloured', async () => {
    const errors = vi.spyOn(console, 'error').mockImplementation(() => {})
    expect(h.language('cobol-85')).toBeUndefined()
    expect(h.language(undefined)).toBeUndefined()
    expect(await h.prepare('cobol-85')).toBe(false)
    expect(h.highlight('IDENTIFICATION DIVISION.', 'cobol-85')).toBeUndefined()
    expect(seam.highlightCode(h, 'IDENTIFICATION DIVISION.', 'cobol-85')).toBeUndefined()
    expect(errors).not.toHaveBeenCalled()
    errors.mockRestore()
  })

  it('large_code_stays_uncoloured', async () => {
    expect(await h.prepare('typescript')).toBe(true)
    const line = 'export const value: number = 1 // a comment\n'
    const big = line.repeat(Math.ceil(65_537 / line.length)).slice(0, 65_537)
    expect(new TextEncoder().encode(big).length).toBe(65_537)
    expect(big.split('\n').length).toBeLessThanOrEqual(2_000)
    expect(seam.highlightCode(h, big, 'typescript')).toBeUndefined()
    // Bytes are UTF-8: 21,846 three-byte characters are over 65,536 bytes in a third as many code units.
    expect(seam.highlightCode(h, `const s = '${'€'.repeat(21_846)}'`, 'typescript')).toBeUndefined()
    const many = Array.from({ length: 2_001 }, () => 'a').join('\n')
    expect(seam.highlightCode(h, many, 'typescript')).toBeUndefined()
    // At the limits it still colours.
    const atLimit = Array.from({ length: 2_000 }, () => 'a').join('\n')
    expect(seam.highlightCode(h, atLimit, 'typescript')).toHaveLength(2_000)
    // Lines count as design D9 counts them: a final line break adds none.
    expect(seam.highlightCode(h, `${atLimit}\n`, 'typescript')).toHaveLength(2_000)
  })

  it('utf8_bytes_count_lone_surrogates_as_three', async () => {
    expect(await h.prepare('typescript')).toBe(true)
    // A surrogate pair is one 4-byte character: 16,384 of them are 65,536 bytes, at the limit.
    expect(seam.highlightCode(h, '\u{1f600}'.repeat(16_384), 'typescript')).toBeDefined()
    expect(seam.highlightCode(h, '\u{1f600}'.repeat(16_384) + 'a', 'typescript')).toBeUndefined()
    // A high surrogate with no low one after it is 3 bytes (U+FFFD), as is a lone low one.
    expect(seam.highlightCode(h, '\ud800'.repeat(21_845) + 'a', 'typescript')).toBeDefined()
    expect(seam.highlightCode(h, '\ud800'.repeat(21_846), 'typescript')).toBeUndefined()
    expect(seam.highlightCode(h, '\udc00'.repeat(21_846), 'typescript')).toBeUndefined()
    expect(seam.highlightCode(h, `${'\ud800a'.repeat(16_384)}`, 'typescript')).toBeDefined()
    expect(seam.highlightCode(h, `${'\ud800a'.repeat(16_384)}a`, 'typescript')).toBeUndefined()
  })

  it('long_lines_stay_uncoloured', async () => {
    expect(await h.prepare('typescript')).toBe(true)
    const long = `const s = '${'x'.repeat(1_001 - 12)}'`
    expect(long).toHaveLength(1_001)
    const lines = seam.highlightCode(h, `const a = 1\n${long}\nconst b = 'two'`, 'typescript')!
    expect(joined(lines)).toEqual(['const a = 1', long, "const b = 'two'"])
    expect(coloured(lines[0]!)).toBe(true)
    expect(coloured(lines[1]!)).toBe(false)
    expect(coloured(lines[2]!)).toBe(true)
    // 1,000 characters is not over the cap.
    const edge = `const s = '${'x'.repeat(1_000 - 12)}'`
    expect(coloured(seam.highlightCode(h, edge, 'typescript')![0]!)).toBe(true)
  })

  it('token_with_a_theme_background_drops_its_colour', async () => {
    // `markup.ignored` and `carriage-return` are rules with a background, and
    // their foregrounds are unreadable without it (`#eaeef2` on white is
    // 1.17:1; `carriage-return`'s `#f6f8fa` is 1.06:1), so they draw plain.
    // The themes Shiki was given: no rule keeps a background, and each dropped
    // rule draws in its theme's plain foreground.
    const themes = adapter.loadedThemes()
    expect(themes.map((t) => t.name).sort()).toEqual(['github-dark-default', 'github-light-default'])
    for (const theme of themes) {
      const plain = theme.colors?.['editor.foreground']
      expect(plain, theme.name).toMatch(/^#[0-9a-f]{6}$/i)
      let dropped = 0
      for (const rule of theme.tokenColors ?? []) {
        expect(rule.settings.background, `${theme.name} ${String(rule.scope)}`).toBeUndefined()
        const names = (typeof rule.scope === 'string' ? rule.scope.split(',') : (rule.scope ?? [])).map((n) => n.trim())
        if (names.some((n) => adapter.droppedRules().includes(n))) {
          expect(rule.settings.foreground, `${theme.name} ${String(rule.scope)}`).toBe(plain)
          dropped++
        }
      }
      expect(dropped, theme.name).toBeGreaterThanOrEqual(2)
    }
    const ignored = adapter.droppedRules()
    expect(ignored).toEqual(expect.arrayContaining(['carriage-return', 'markup.ignored', 'markup.untracked']))
    for (const kept of ['markup.inserted', 'markup.deleted', 'markup.changed', 'meta.diff.header.from-file', 'meta.diff.header.to-file']) {
      expect(ignored, kept).not.toContain(kept)
    }
    // A diff's `+` and `-` lines keep their colours, in both themes.
    expect(await h.prepare('diff')).toBe(true)
    const lines = seam.highlightCode(h, '--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old line\n+new line', 'diff')!
    const colours = (line: TokenLine) => line.filter((t) => t.text.trim() !== '').map((t) => [t.light, t.dark])
    expect(colours(lines[3]!)).toEqual(colours(lines[3]!).map(() => ['#82071e', '#ffa198']))
    expect(colours(lines[4]!)).toEqual(colours(lines[4]!).map(() => ['#116329', '#7ee787']))
    expect(coloured(lines[0]!)).toBe(true)
    expect(coloured(lines[1]!)).toBe(true)
  })

  it('highlights_2000_lines_within_budget', async () => {
    expect(await h.prepare('typescript')).toBe(true)
    const block = SAMPLES.typescript!.split('\n')
    const code = Array.from({ length: 2_000 }, (_, i) => block[i % block.length]).join('\n')
    const start = performance.now()
    const lines = seam.highlightCode(h, code, 'typescript')
    const ms = performance.now() - start
    expect(lines).toHaveLength(2_000)
    expect(ms).toBeLessThan(2_000)
  })
})

describe('loading', () => {
  afterEach(() => {
    vi.restoreAllMocks()
    vi.useRealTimers()
  })

  it('highlighter_load_failure_leaves_code_plain', async () => {
    const { seam } = await fresh()
    const errors = vi.spyOn(console, 'error').mockImplementation(() => {})
    seam.startHighlighter(() => Promise.reject(new Error('no engine')))
    expect(seam.highlighterState.value.status).toBe('loading')
    expect(document.documentElement.getAttribute('data-ao-highlighter')).toBe('loading')
    expect(await seam.whenSettled(1_000)).toBeUndefined()
    expect(seam.highlighterState.value.status).toBe('failed')
    expect(document.documentElement.getAttribute('data-ao-highlighter')).toBe('failed')
    expect(await seam.whenSettled(10)).toBeUndefined()
    await seam.whenReadyFor(['rust'], ['a.rs'], 1_000)
    // A second start does nothing, and the error is logged once.
    seam.startHighlighter()
    expect(seam.highlighterState.value.status).toBe('failed')
    expect(errors).toHaveBeenCalledTimes(1)
  })

  it('grammars_load_on_first_use', async () => {
    const { seam, adapter } = await fresh()
    const loads = adapter.LANGUAGES.map((l) => vi.spyOn(l, 'grammar'))
    const total = () => loads.reduce((n, spy) => n + spy.mock.calls.length, 0)
    seam.startHighlighter()
    const h = await seam.whenSettled(20_000)
    expect(h).toBeDefined()
    expect(total()).toBe(0)
    expect(await h!.prepare('ts')).toBe(true)
    expect(total()).toBe(1)
    expect(loads[adapter.LANGUAGES.findIndex((l) => l.id === 'typescript')]!.mock.calls).toHaveLength(1)
    expect(await h!.prepare('ts')).toBe(true)
    expect(await h!.prepare('typescript')).toBe(true)
    expect(total()).toBe(1)
    expect(await h!.prepare('nope')).toBe(false)
    expect(total()).toBe(1)
  }, 30_000)

  it('when_ready_for_waits_for_its_languages', async () => {
    const { seam } = await fresh()
    let release: (ok: boolean) => void = () => {}
    const held = new Promise<boolean>((resolve) => (release = resolve))
    const prepared: string[] = []
    const fake: Highlighter = {
      language: (name) => (name?.toLowerCase() === 'rust' || name?.toLowerCase() === 'rs' ? 'rust' : undefined),
      languageForPath: (path) => (path.endsWith('.rs') ? 'rust' : undefined),
      prepare: (language) => {
        prepared.push(language)
        return held
      },
      highlight: () => undefined,
    }
    const load: Load = () => Promise.resolve(fake)
    seam.startHighlighter(load)
    let done = false
    const waiting = seam.whenReadyFor(['rust'], [], 1_000).then(() => (done = true))
    await new Promise((r) => setTimeout(r, 50))
    expect(prepared).toEqual(['rust'])
    expect(done).toBe(false)
    release(true)
    await waiting
    expect(done).toBe(true)

    // Held past its timeout, it resolves at the timeout.
    const { seam: second } = await fresh()
    second.startHighlighter(() =>
      Promise.resolve({ ...fake, prepare: () => new Promise<boolean>(() => {}) } satisfies Highlighter),
    )
    const start = performance.now()
    await second.whenReadyFor(['rust'], [], 200)
    const ms = performance.now() - start
    expect(ms).toBeGreaterThanOrEqual(190)
    expect(ms).toBeLessThan(1_000)
    // An unknown language needs no wait.
    await second.whenReadyFor(['cobol-85'], ['Makefile'], 5_000)
  })

  it('waits_clear_their_timers', async () => {
    // A wait that settles early leaves no timer behind (add-code-blocks D14).
    const { seam } = await fresh()
    const fake: Highlighter = {
      language: (name) => (name === 'rust' ? 'rust' : undefined),
      languageForPath: () => undefined,
      prepare: () => Promise.resolve(true),
      highlight: () => undefined,
    }
    seam.startHighlighter(() => Promise.resolve(fake))
    const set = vi.spyOn(globalThis, 'setTimeout')
    const clear = vi.spyOn(globalThis, 'clearTimeout')
    const timer = (ms: number) => set.mock.results[set.mock.calls.findIndex((call) => call[1] === ms)]?.value
    await seam.whenReadyFor(['rust'], [], 60_001)
    expect(timer(60_001)).toBeDefined()
    expect(clear).toHaveBeenCalledWith(timer(60_001))
    expect(await seam.whenSettled(60_002)).toBe(fake)
    expect(clear).toHaveBeenCalledWith(timer(60_002))
    expect(await seam.withTimeout(Promise.resolve('done'), 60_003)).toBe('done')
    expect(clear).toHaveBeenCalledWith(timer(60_003))
    vi.restoreAllMocks()
  })

  it('when_ready_for_resolves_paths_by_extension', async () => {
    // A diff host's wait names its files' paths, not languages (D14).
    const { seam } = await fresh()
    let release: (ok: boolean) => void = () => {}
    const held = new Promise<boolean>((resolve) => (release = resolve))
    const prepared: string[] = []
    seam.startHighlighter(() =>
      Promise.resolve({
        language: () => undefined,
        languageForPath: (path) => (path.endsWith('.rs') ? 'rust' : undefined),
        prepare: (language) => {
          prepared.push(language)
          return held
        },
        highlight: () => undefined,
      } satisfies Highlighter),
    )
    let done = false
    const waiting = seam.whenReadyFor([], ['lib/a.rs'], 1_000).then(() => (done = true))
    await new Promise((r) => setTimeout(r, 50))
    expect(prepared).toEqual(['rust'])
    expect(done).toBe(false)
    release(true)
    await waiting
    expect(done).toBe(true)
  })

  it('when_ready_for_waits_for_a_late_start', async () => {
    // A report can fill before the highlighter starts at idle: the wait covers the start too.
    const { seam } = await fresh()
    const fake: Highlighter = {
      language: (name) => (name === 'rust' ? 'rust' : undefined),
      languageForPath: () => undefined,
      prepare: () => Promise.resolve(true),
      highlight: () => undefined,
    }
    const start = performance.now()
    const waiting = seam.whenReadyFor(['rust'], [], 3_000)
    const settled = seam.whenSettled(3_000)
    setTimeout(() => seam.startHighlighter(() => Promise.resolve(fake)), 50)
    await waiting
    expect(await settled).toBe(fake)
    expect(performance.now() - start).toBeLessThan(1_000)
  })

  it('seam_keeps_long_lines_plain_whatever_the_adapter', async () => {
    // An adapter that colours every line, long ones too: the seam drops the long line's colours itself.
    const { seam } = await fresh()
    const red = (line: string) => (line ? [{ text: line, light: '#cf222e', dark: '#ff7b72' }] : [])
    const fake: Highlighter = {
      language: () => 'typescript',
      languageForPath: () => undefined,
      prepare: () => Promise.resolve(true),
      highlight: (code) => code.split('\n').map(red),
    }
    const long = 'x'.repeat(1_001)
    const edge = 'y'.repeat(1_000)
    const lines = seam.highlightCode(fake, `short\n${long}\n${edge}\n`, 'typescript')!
    expect(lines.map((l) => l.map((t) => t.text).join(''))).toEqual(['short', long, edge])
    expect(lines[0]![0]!.light).toBe('#cf222e')
    expect(lines[1]).toEqual([{ text: long }])
    expect(lines[2]![0]!.light).toBe('#cf222e')
  })

  it('quick_jobs_share_a_task', async () => {
    // Nested setTimeout(0) waits at least 4 ms after five levels: quick jobs
    // run together in one task, in order, rather than a timer each.
    const { seam } = await fresh()
    const timers = vi.spyOn(globalThis, 'setTimeout')
    const order: number[] = []
    const done = await Promise.all(Array.from({ length: 12 }, (_, i) => seam.queueHighlight(() => (order.push(i), i * 2))))
    expect(done).toEqual(Array.from({ length: 12 }, (_, i) => i * 2))
    expect(order).toEqual(Array.from({ length: 12 }, (_, i) => i))
    expect(timers).toHaveBeenCalledTimes(1)
    // A slow job ends its task: two jobs over the slice take two.
    timers.mockClear()
    const slow = () => {
      const until = performance.now() + seam.SLICE_MS + 2
      while (performance.now() < until);
    }
    await Promise.all([seam.queueHighlight(slow), seam.queueHighlight(slow)])
    expect(timers).toHaveBeenCalledTimes(2)
    // A job that throws rejects its own promise and doesn't stop the queue.
    const failed = seam.queueHighlight(() => {
      throw new Error('boom')
    })
    await expect(failed).rejects.toThrow('boom')
    expect(await seam.queueHighlight(() => 'after')).toBe('after')
    timers.mockRestore()
  })

  it('highlighter_starts_without_request_idle_callback', async () => {
    // Safari has no requestIdleCallback: the highlighter still starts, on a timer.
    const fake: Highlighter = {
      language: () => undefined,
      languageForPath: () => undefined,
      prepare: () => Promise.resolve(false),
      highlight: () => undefined,
    }
    for (const idle of [undefined, (cb: () => void) => setTimeout(cb, 0)]) {
      const { seam } = await fresh()
      vi.stubGlobal('requestIdleCallback', idle)
      seam.startWhenIdle(() => Promise.resolve(fake))
      expect(await seam.whenSettled(1_000)).toBe(fake)
      vi.unstubAllGlobals()
    }
  })
})
