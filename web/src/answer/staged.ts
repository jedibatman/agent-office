// What you have staged on a page, kept in local storage until it is sent,
// and the fingerprints that let a later version say what changed.

import { HEADER, askKey, draftKey, questionKey, sectionKey } from '../pages/stage'
import type { PageData, Staged } from './types'

/**
 * Every item of a page by key: questions `q:`, asks `a:`, drafts `d:`, plan
 * sections `s:`, and a plan's header `p:summary` (`title`, the page's title,
 * with the data's `item` and `summary`), since a plan's verdict covers the
 * whole plan. Other types' headers are no item: no pick there covers the
 * whole page.
 */
export function itemsOf(data: PageData, title?: string): Map<string, unknown> {
  const items = new Map<string, unknown>()
  if ('sections' in data) items.set(HEADER, { title, item: data.item, summary: data.summary })
  if ('questions' in data) for (const q of data.questions) items.set(questionKey(q.id), q)
  if ('asks' in data) for (const a of data.asks) items.set(askKey(a.id), a)
  if ('drafts' in data) for (const d of data.drafts) items.set(draftKey(d.id), d)
  if ('sections' in data) data.sections.forEach((s, i) => items.set(sectionKey(i), s))
  return items
}

/** JSON with every object's keys sorted, so equal items give equal text. */
export function sortedJson(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map((v) => (v === undefined ? 'null' : sortedJson(v))).join(',')}]`
  if (value !== null && typeof value === 'object') {
    const fields = Object.keys(value)
      .filter((k) => (value as Record<string, unknown>)[k] !== undefined)
      .sort()
      .map((k) => `${JSON.stringify(k)}:${sortedJson((value as Record<string, unknown>)[k])}`)
    return `{${fields.join(',')}}`
  }
  return JSON.stringify(value)
}

/** 32-bit FNV-1a of the UTF-8 bytes of `text`, as 8 hex digits. */
function fnv1a(text: string): string {
  let hash = 0x811c9dc5
  for (const byte of new TextEncoder().encode(text)) {
    hash ^= byte
    hash = Math.imul(hash, 0x01000193)
  }
  return (hash >>> 0).toString(16).padStart(8, '0')
}

/** Each item's fingerprint: FNV-1a of its JSON with keys sorted. */
export function fingerprints(data: PageData, title?: string): Record<string, string> {
  const prints: Record<string, string> = {}
  for (const [key, item] of itemsOf(data, title)) prints[key] = fnv1a(sortedJson(item))
  return prints
}

/** Nothing staged yet, on `version` of a page with `data` and `title`, created at `created`. */
export function fresh(data: PageData, version: number, title?: string, created?: number): Staged {
  const s: Staged = { version, prints: fingerprints(data, title), values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }
  if (created !== undefined) s.created = created
  return s
}

/** Whether anything is staged: a pick, Other, a note, a verdict or an edit. */
export function hasChoices(s: Staged): boolean {
  return [s.values, s.other, s.notes, s.verdicts, s.drafts].some((m) => Object.keys(m).length > 0)
}

/** What a person staged, without the bookkeeping: equal work gives equal text. */
const workOf = (s: Staged) =>
  sortedJson({ version: s.version, values: s.values, other: s.other, notes: s.notes, verdicts: s.verdicts, drafts: s.drafts })

/**
 * The client id to submit `s` with. When `kept` (the page's stored staged
 * work) is the same work on the same version and an answer of it is already
 * on its way, from this tab or another, that answer's id, so the service's
 * dedupe stores one answer; otherwise a new one from `mint`.
 */
export function clientIdFor(kept: Staged | undefined, s: Staged, mint: () => string): string {
  return kept?.sending !== undefined && workOf(kept) === workOf(s) ? kept.sending : mint()
}

/** `s` with no answer on its way: what any change to the staged work gives. */
export function notSending(s: Staged): Staged {
  if (s.sending === undefined) return s
  const rest = { ...s }
  delete rest.sending
  return rest
}

/** `s` as work of yours: no longer what a pre-fill picked. */
export function notPrefilled(s: Staged): Staged {
  if (s.prefilledFrom === undefined) return s
  const rest = { ...s }
  delete rest.prefilledFrom
  return rest
}

/** The storage key of a page's staged work. */
export const stagedKey = (pageId: string) => `ao:staged:${pageId}`

const isObject = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v)
const isStrings = (v: unknown): v is Record<string, string> =>
  isObject(v) && Object.values(v).every((x) => typeof x === 'string')
const isEdits = (v: unknown): v is Record<string, { text: string; base: string }> =>
  isObject(v) && Object.values(v).every((e) => isObject(e) && typeof e.text === 'string' && typeof e.base === 'string')

/** What is stored for a page, if anything readable, whichever page it was made on. */
function readStaged(pageId: string): Staged | undefined {
  let saved: unknown
  try {
    saved = JSON.parse(localStorage.getItem(stagedKey(pageId)) ?? 'null')
  } catch {
    return undefined
  }
  if (!isObject(saved) || typeof saved.version !== 'number') return undefined
  const { prints, values, other, notes, verdicts, drafts } = saved
  if (!isStrings(prints) || !isStrings(values) || !isStrings(other) || !isStrings(notes) || !isStrings(verdicts)) {
    return undefined
  }
  if (!isEdits(drafts)) return undefined
  if (saved.created !== undefined && typeof saved.created !== 'number') return undefined
  const kept: Staged = { version: saved.version, prints, values, other, notes, verdicts, drafts }
  if (typeof saved.created === 'number') kept.created = saved.created
  if (typeof saved.sending === 'string') kept.sending = saved.sending
  if (typeof saved.prefilledFrom === 'number') kept.prefilledFrom = saved.prefilledFrom
  return kept
}

/**
 * What was staged in this browser on the page created at `created`, if
 * anything readable was saved. Work from an earlier page with the same id
 * (deleted, then published again) is not this page's and is not returned:
 * a tab that sees the page gone, or starts this page afresh, clears it, and
 * otherwise the next save replaces it. Work saved without a creation time
 * counts as this page's.
 */
export function loadStaged(pageId: string, created: number): Staged | undefined {
  const kept = readStaged(pageId)
  if (kept?.created !== undefined && kept.created !== created) return undefined
  return kept
}

/** Keeps `s` for this page, so a reload or a crash doesn't lose it. */
export function saveStaged(pageId: string, s: Staged): void {
  try {
    localStorage.setItem(stagedKey(pageId), JSON.stringify(s))
  } catch {
    // Storage is full or turned off: the choices stay on screen, just not across a reload.
  }
}

/** Lets go of `clientId` in the page's stored staged work: its answer was refused. */
export function releaseClientId(pageId: string, clientId: string): void {
  const kept = readStaged(pageId)
  if (kept?.sending === clientId) saveStaged(pageId, notSending(kept))
}

export function clearStaged(pageId: string): void {
  try {
    localStorage.removeItem(stagedKey(pageId))
  } catch {
    // Storage is turned off: there is nothing to clear.
  }
}
