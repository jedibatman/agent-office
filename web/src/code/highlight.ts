/**
 * The highlighter seam: code and a language in, lines of tokens with a light
 * and a dark colour out. Views reach highlighting only through this file.
 * The adapter behind it (today `shiki.ts`, the only file that imports Shiki)
 * is loaded lazily, at idle, so it is a chunk of its own; swapping the
 * highlighter rewrites only the adapter.
 *
 * The limits on what is coloured live here, so they hold whatever the adapter.
 */
import { type ShallowRef, shallowRef } from 'vue'

export interface Token {
  /** The token's text. A line's tokens join to exactly the line, without its line break. */
  readonly text: string
  /** `#rrggbb` in the light theme; absent for plain text. */
  readonly light?: string
  /** `#rrggbb` in the dark theme; absent for plain text. */
  readonly dark?: string
  /** Font style bits: 1 italic, 2 bold, 4 underline. */
  readonly style?: number
}

export type TokenLine = readonly Token[]

export interface Highlighter {
  /** The language id a fence word, block language or alias names, in any case; undefined if unknown. */
  language(name: string | undefined): string | undefined
  /** The language id for a file path, by its extension; undefined if unknown. */
  languageForPath(path: string): string | undefined
  /** Loads the language's grammar once; true when it can be highlighted, false if unknown or its load failed. Never rejects. */
  prepare(language: string): Promise<boolean>
  /** `code` split on "\n" into lines of tokens; undefined if the language is unknown, not prepared, or highlighting fails. Never throws. */
  highlight(code: string, language: string): TokenLine[] | undefined
}

export interface AdapterOptions {
  maxLineChars: number
}

export type Load = (options: AdapterOptions) => Promise<Highlighter>

export type HighlighterState = { status: 'loading' } | { status: 'ready'; highlighter: Highlighter } | { status: 'failed' }

/** Past these, code draws uncoloured: bytes as UTF-8 and lines per view, characters per line. */
export const LIMITS = { bytes: 65_536, lines: 2_000, lineChars: 1_000 } as const

const state = shallowRef<HighlighterState>({ status: 'loading' })

/** Reactive; views read it. */
export const highlighterState: Readonly<ShallowRef<HighlighterState>> = state

/** The Shiki adapter, in a chunk of its own. */
const loadAdapter: Load = async (options) => (await import('./shiki')).loadShiki(options)

let started = false
let settle: (h: Highlighter | undefined) => void = () => {}
/** Resolves once the highlighter is ready (with it) or failed (undefined); made before it starts, so waits begun earlier see the start. */
const settled = new Promise<Highlighter | undefined>((resolve) => (settle = resolve))

/** Marks the root element with the state, for tests to wait on. */
function mark(status: HighlighterState['status']): void {
  if (typeof document !== 'undefined') document.documentElement.setAttribute('data-ao-highlighter', status)
}

/**
 * Starts loading the engine and themes once (later calls do nothing); `load`
 * defaults to the Shiki adapter. Sets `data-ao-highlighter`.
 */
export function startHighlighter(load: Load = loadAdapter): void {
  if (started) return
  started = true
  mark('loading')
  void (async () => {
    try {
      const highlighter = await load({ maxLineChars: LIMITS.lineChars })
      state.value = { status: 'ready', highlighter }
      mark('ready')
      settle(highlighter)
    } catch (error) {
      console.error('Code highlighting is off: the highlighter failed to load.', error)
      state.value = { status: 'failed' }
      mark('failed')
      settle(undefined)
    }
  })()
}

const jobs: (() => void)[] = []
let pumping = false

/** How long one task runs jobs before it yields, in milliseconds. */
export const SLICE_MS = 8

/**
 * Schedules a task that runs queued jobs until SLICE_MS have passed (at least
 * one), then yields with `setTimeout(0)` and goes on in the next. Quick jobs
 * share a task, so many small views don't each pay the 4 ms that nested
 * timers wait after the fifth; a slow job ends its task. Timers, not a
 * MessageChannel, so other timers (the report's colour wait, Copy's note)
 * still run between tasks.
 */
function pump(): void {
  if (pumping || jobs.length === 0) return
  pumping = true
  setTimeout(() => {
    pumping = false
    const start = performance.now()
    do jobs.shift()?.()
    while (jobs.length > 0 && performance.now() - start < SLICE_MS)
    pump()
  }, 0)
}

/**
 * Runs `job` in a later task, after the jobs queued before it (design D21):
 * one view's `highlightCode`, or one diff file's `colourHunk`, with tasks
 * yielding every SLICE_MS, so a page of large code never colours in one long task. Resolves
 * with the job's value, rejects with what it throws. A view rechecks its run
 * after the await, since a newer run may have started meanwhile.
 */
export function queueHighlight<T>(job: () => T): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    jobs.push(() => {
      try {
        resolve(job())
      } catch (error) {
        reject(error)
      }
    })
    pump()
  })
}

/**
 * Starts the highlighter once the browser is idle, or within a second; where
 * there is no `requestIdleCallback` (Safari), on a timer instead.
 */
export function startWhenIdle(load: Load = loadAdapter): void {
  const start = () => startHighlighter(load)
  if (typeof requestIdleCallback === 'function') requestIdleCallback(start, { timeout: 1_000 })
  else setTimeout(start, 1)
}

/** `promise`'s value, or undefined after `ms`; the timer is cleared once either settles. */
export function withTimeout<T>(promise: Promise<T>, ms: number): Promise<T | undefined> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const expired = new Promise<undefined>((resolve) => (timer = setTimeout(() => resolve(undefined), ms)))
  return Promise.race([promise, expired]).finally(() => clearTimeout(timer))
}

/** Resolves with the highlighter when ready, undefined when failed or after `timeoutMs`, even if it hasn't started yet. */
export function whenSettled(timeoutMs: number): Promise<Highlighter | undefined> {
  return withTimeout(settled, timeoutMs)
}

/**
 * Resolves once the engine is settled and each named language, and the
 * language of each path's extension, is prepared or refused, or after
 * `timeoutMs`, whichever is first. Never rejects.
 */
export function whenReadyFor(languages: readonly string[], paths: readonly string[], timeoutMs: number): Promise<void> {
  const ready = (async () => {
    const h = await settled
    if (!h) return
    const ids = new Set<string>()
    for (const name of languages) {
      const id = h.language(name)
      if (id) ids.add(id)
    }
    for (const path of paths) {
      const id = h.languageForPath(path)
      if (id) ids.add(id)
    }
    await Promise.all([...ids].map((id) => h.prepare(id)))
  })().catch(() => undefined)
  return withTimeout(ready, timeoutMs).then(() => undefined)
}

const isLowSurrogate = (c: number) => c >= 0xdc00 && c <= 0xdfff

/** Whether `code` is over 65,536 bytes as UTF-8, without encoding it. */
function overBytes(code: string): boolean {
  // Each UTF-16 code unit is at most 3 bytes; at most 1 when every unit is ASCII.
  if (code.length > LIMITS.bytes) return true
  if (code.length * 3 <= LIMITS.bytes) return false
  let bytes = 0
  for (let i = 0; i < code.length; i++) {
    const c = code.charCodeAt(i)
    if (c < 0x80) bytes += 1
    else if (c < 0x800) bytes += 2
    else if (c >= 0xd800 && c <= 0xdbff && isLowSurrogate(code.charCodeAt(i + 1))) {
      // A surrogate pair is one 4-byte character.
      bytes += 4
      i++
    } else bytes += 3 // a lone surrogate encodes as U+FFFD, 3 bytes
    if (bytes > LIMITS.bytes) return true
  }
  return false
}

/**
 * Whether `code` has more than 2,000 lines, counted as design D9 counts them:
 * one per "\n" plus one, not counting a "\n" that ends the text.
 */
function overLines(code: string): boolean {
  let lines = 1
  for (let at = code.indexOf('\n'); at !== -1 && at < code.length - 1; at = code.indexOf('\n', at + 1)) {
    if (++lines > LIMITS.lines) return true
  }
  return false
}

/** Whether `code` is within the colouring caps of LIMITS' bytes and lines (a diff checks its whole patch). */
export function withinLimits(code: string): boolean {
  return !overBytes(code) && !overLines(code)
}

/** `line` as one plain token when it is over LIMITS' characters per line, whatever the adapter gave. */
function capLine(line: TokenLine): TokenLine {
  const text = line.map((t) => t.text).join('')
  return text.length > LIMITS.lineChars ? [{ text }] : line
}

/**
 * The seam's call: undefined (uncoloured) past LIMITS, else one line of
 * tokens per row of `splitLines` (`lines.ts`), a line over LIMITS' characters
 * plain. The adapter splits on every "\n", so for code ending in one it
 * gives an empty last line, which has no row and is dropped here.
 */
export function highlightCode(h: Highlighter, code: string, language: string): TokenLine[] | undefined {
  if (overBytes(code) || overLines(code)) return undefined
  try {
    const lines = h.highlight(code, language)?.map(capLine)
    if (!lines || !code.endsWith('\n')) return lines
    const last = lines.at(-1)
    return last && last.every((t) => t.text === '') ? lines.slice(0, -1) : undefined
  } catch {
    return undefined
  }
}
