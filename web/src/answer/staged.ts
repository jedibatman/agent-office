// What you have staged on a page, kept in local storage until it is sent,
// and the fingerprints that let a later version say what changed.

import { blockItems, blockOutline } from '../blocks/items'
import type { BlockValue, ImageRef } from '../pages/shapes'
import { HEADER, askKey, draftKey, questionKey, sectionKey } from '../pages/stage'
import type { PageType } from '../types'
import { type EarlierEdits, dropEarlier, keepEarlier, loadEarlier, withoutEdits } from './earlier'
import { withKept } from './keptText'
import type { OutlineEntry, PageData, Staged, StoredStaged } from './types'

/**
 * Every item of a page by key: questions `q:`, asks `a:`, drafts `d:`, plan
 * sections `s:`, and a plan's header `p:summary` (`title`, the page's title,
 * with the data's `item` and `summary`), since a plan's verdict covers the
 * whole plan. Other types' headers are no item: no pick there covers the
 * whole page. A blocks page's items are its inputs `i:` and content `c:`
 * (`blocks/items.ts`).
 */
export function itemsOf(data: PageData, title?: string): Map<string, unknown> {
  if ('blocks' in data) return blockItems(data.blocks)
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

/** Frames by label, by code unit, so every browser sorts them alike; the labels of several frames differ. */
function byLabel(a: ImageRef, b: ImageRef): number {
  const [x, y] = [a.label ?? '', b.label ?? '']
  return x < y ? -1 : x > y ? 1 : 0
}

/**
 * `item` as its fingerprint covers it: the frames of its `images`, and of
 * its options', without `cover` and, when `sorted`, by label. Which frame is
 * shown first or on the card is no change to the item (add-cover-frame D5).
 */
function withFrames(item: unknown, sorted: boolean): unknown {
  const { images, options } = item as { images?: ImageRef[]; options?: { images?: ImageRef[] }[] }
  const framesOf = (list?: ImageRef[]) => {
    const frames = list?.map((frame) => ({ ...frame, cover: undefined }))
    return sorted ? frames?.sort(byLabel) : frames
  }
  return { ...(item as object), images: framesOf(images), options: options?.map((o) => ({ ...o, images: framesOf(o.images) })) }
}

function printsOf(data: PageData, title: string | undefined, sorted: boolean): Record<string, string> {
  const prints: Record<string, string> = {}
  for (const [key, item] of itemsOf(data, title)) prints[key] = fnv1a(sortedJson(withFrames(item, sorted)))
  return prints
}

/** Each item's fingerprint: FNV-1a of its JSON with keys sorted, and its frames in one order however they are listed. */
export function fingerprints(data: PageData, title?: string): Record<string, string> {
  return printsOf(data, title, true)
}

/**
 * The fingerprints as they were made before frames were sorted, in the order
 * listed: browsers still hold work with these. Only to compare with, never to store.
 */
export function fingerprintsAsListed(data: PageData, title?: string): Record<string, string> {
  return printsOf(data, title, false)
}

/** Nothing staged on `version` of a page of `type`, with no item known. */
export function nothingStaged(type: PageType, version: number): Staged {
  return { type, version, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }
}

/**
 * Nothing staged yet, on `version` of a page of `type` with `data` and
 * `title`, created at `created`. A blocks page's inputs start empty (defaults are
 * read in, never stored) with the page's outline.
 */
export function fresh(type: PageType, data: PageData, version: number, title?: string, created?: number): Staged {
  const s: Staged = { ...nothingStaged(type, version), prints: fingerprints(data, title) }
  if ('blocks' in data) {
    s.inputs = {}
    s.outline = blockOutline(data.blocks)
  }
  if (created !== undefined) s.created = created
  return s
}

/**
 * Whether anything is staged: a pick, Other, a note, a verdict, an edit or
 * a block value. A block input you cleared (`null`) counts: leaving a
 * default blank is a choice of yours, kept across a reload.
 */
export function hasChoices(s: Staged): boolean {
  return [s.values, s.other, s.notes, s.verdicts, s.drafts, s.inputs ?? {}].some((m) => Object.keys(m).length > 0)
}

/** What a person staged, without the bookkeeping: equal work gives equal text. */
const workOf = (s: Staged) =>
  sortedJson({
    type: s.type,
    version: s.version,
    values: s.values,
    other: s.other,
    notes: s.notes,
    verdicts: s.verdicts,
    drafts: s.drafts,
    // No block values and none staged are the same work.
    inputs: s.inputs !== undefined && Object.keys(s.inputs).length > 0 ? s.inputs : undefined,
  })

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
export function notSending<S extends StoredStaged>(s: S): S {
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

/** A row's pick: `choice` text and an optional `note`, nothing else. */
const isRowPick = (v: unknown) =>
  isObject(v) &&
  typeof v.choice === 'string' &&
  (v.note === undefined || typeof v.note === 'string') &&
  Object.keys(v).every((k) => k === 'choice' || k === 'note')

/** One of the shapes a block input's value takes (`BlockValue`). */
export function isBlockValue(v: unknown): v is BlockValue {
  if (v === null || typeof v === 'string' || typeof v === 'boolean') return true
  if (typeof v === 'number') return Number.isFinite(v)
  if (Array.isArray(v)) return v.every((x) => typeof x === 'string')
  return isObject(v) && Object.values(v).every(isRowPick)
}

/** The entries of `v` that are block values; undefined when `v` is no map at all. */
function blockValues(v: unknown): Record<string, BlockValue> | undefined {
  if (!isObject(v)) return undefined
  return Object.fromEntries(Object.entries(v).filter((e): e is [string, BlockValue] => isBlockValue(e[1])))
}

const isOutline = (v: unknown): v is OutlineEntry[] =>
  Array.isArray(v) && v.every((e) => isObject(e) && typeof e.key === 'string' && typeof e.parent === 'string')

/** What is stored for a page, if anything readable, whichever page it was made on. */
function readStaged(pageId: string): StoredStaged | undefined {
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
  if (saved.type !== undefined && typeof saved.type !== 'string') return undefined
  const kept: StoredStaged = { version: saved.version, prints, values, other, notes, verdicts, drafts }
  // A type this tab doesn't know is another type than the page's, which is all that matters of it.
  if (typeof saved.type === 'string') kept.type = saved.type as PageType
  if (typeof saved.created === 'number') kept.created = saved.created
  if (typeof saved.sending === 'string') kept.sending = saved.sending
  if (typeof saved.prefilledFrom === 'number') kept.prefilledFrom = saved.prefilledFrom
  // A value of another shape drops from the inputs, never the whole record.
  const inputs = blockValues(saved.inputs)
  if (inputs !== undefined) kept.inputs = inputs
  if (isOutline(saved.outline)) kept.outline = saved.outline.map(({ key, parent }) => ({ key, parent }))
  return kept
}

/**
 * What was staged in this browser on the page created at `created`, now of
 * `type`, if anything readable was saved. It may have been made on another
 * type, which it says; work saved without one counts as `type`. Work from an earlier page with the same id
 * (deleted, then published again) is not this page's and is not returned:
 * a tab that sees the page gone, or starts this page afresh, clears it, and
 * otherwise the next save replaces it. Work saved without a creation time
 * counts as this page's.
 */
export function loadStaged(pageId: string, created: number, type: PageType): Staged | undefined {
  const kept = readStaged(pageId)
  if (!kept || (kept.created !== undefined && kept.created !== created)) return undefined
  return { type, ...kept }
}

/** Keeps `s` for this page, so a reload or a crash doesn't lose it. */
function saveStaged(pageId: string, s: StoredStaged): void {
  try {
    localStorage.setItem(stagedKey(pageId), JSON.stringify(s))
  } catch {
    // Storage is full or turned off: the choices stay on screen, just not across a reload.
  }
}

/** The typed text of a piece of work, to list once it is taken apart. */
type TextsOf = (work: Staged) => EarlierEdits

/**
 * What this tab last kept of work on a type the page has left, while storage
 * held another tab's work on the newer type: by page, with the work it came
 * from.
 */
const lateText = new Map<string, { created: number; type: PageType; version: number; edits: EarlierEdits }>()

/**
 * Lets go of the late text of a page: the tab no longer holds the work it
 * came from, so it is kept text like any other, which no later write or
 * clear takes out.
 */
export function forgetLateText(pageId: string): void {
  lateText.delete(pageId)
}

/** Takes this tab's late text out of the kept text while `work` is still the work it came from. */
function takeBackLateText(pageId: string, created: number, work: Staged): void {
  const late = lateText.get(pageId)
  lateText.delete(pageId)
  if (late?.created === created && late.type === work.type && late.version === work.version) {
    dropEarlier(pageId, created, late.edits)
  }
}

/**
 * Whether `work` may write over the page's stored record, or clear it
 * (change-page-type D8). A record another tab made on another type is only
 * let go of if it is the older one, once its typed text is kept: with no room
 * for that, the record stays, and `work` is held in its tab only. A newer one
 * stays: this tab is the one behind, and only `late`, what it has typed, is
 * kept, in place of what it kept last.
 */
function mayReplace(pageId: string, created: number, work: Staged, texts: TextsOf, late: EarlierEdits): boolean {
  takeBackLateText(pageId, created, work)
  const kept = loadStaged(pageId, created, work.type)
  if (!kept || kept.type === work.type) return true
  if (kept.version <= work.version) return keepEarlier(pageId, created, texts(kept), withKept)
  // Only what wasn't kept already is this tab's to take back.
  const edits = withoutEdits(late, loadEarlier(pageId, created))
  if (keepEarlier(pageId, created, late, withKept)) {
    lateText.set(pageId, { created, type: work.type, version: work.version, edits })
  }
  return false
}

/**
 * Keeps `work` for the page created at `created`, unless storage holds work
 * on a type the page has gone to since (`mayReplace`). `texts` gives a piece
 * of work's typed text.
 */
export function writeStaged(pageId: string, created: number, work: Staged, texts: TextsOf): void {
  if (mayReplace(pageId, created, work, texts, texts(work))) saveStaged(pageId, work)
}

/** Clears the page's stored record, as `work`, which is nothing to keep, asks: by the same rule as `writeStaged`. */
export function clearStagedOf(pageId: string, created: number, work: Staged, texts: TextsOf): void {
  if (mayReplace(pageId, created, work, texts, {})) clearStaged(pageId)
}

/** Lets go of `clientId` in the page's stored staged work: its answer was refused. */
export function releaseClientId(pageId: string, clientId: string): void {
  const kept = readStaged(pageId)
  if (kept?.sending === clientId) saveStaged(pageId, notSending(kept))
}

/**
 * Clears the page's stored staged work while it is still the copy sent as
 * `clientId`: that answer was saved. Newer work, sent or not, from this tab
 * or another, stays.
 */
export function clearSent(pageId: string, clientId: string): void {
  if (readStaged(pageId)?.sending === clientId) clearStaged(pageId)
}

/** Clears the page's stored staged work, whatever it is: the page closed or went, or the work was saved. */
export function clearStaged(pageId: string): void {
  forgetLateText(pageId)
  try {
    localStorage.removeItem(stagedKey(pageId))
  } catch {
    // Storage is turned off: there is nothing to clear.
  }
}
