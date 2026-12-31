// Your earlier edits: draft texts you typed that a new version, a pre-fill or
// Restore moved out of the box. They are offered back, never sent, and kept
// in a local storage record of their own, so nothing that replaces or clears
// staged work can take them along (fix-lost-draft-edits D4).

export interface EarlierEdit {
  /** The version the edit was last on. */
  version: number
  text: string
  /** The client id of the last answer sent with it on offer: it goes once that answer is saved. */
  sent?: string
}

/**
 * Draft key to that draft's earlier edits, newest version first. Text typed on
 * a type the page has left is kept here too, under a key of its own
 * (`keptText.ts`).
 */
export type EarlierEdits = Record<string, EarlierEdit[]>

/** `held` with `added`: a text a draft already has is kept once, on the newer version, and an emptied box is no edit. */
export function withEdits(held: EarlierEdits, added: EarlierEdits): EarlierEdits {
  const out = new Map(Object.entries(held))
  for (const [key, edits] of Object.entries(added)) {
    let list = [...(out.get(key) ?? [])]
    for (const edit of edits) {
      const same = list.find((e) => e.text === edit.text)
      if (edit.text === '' || (same && same.version >= edit.version)) continue
      list = [edit, ...list.filter((e) => e !== same)]
    }
    // The sort is stable: of two edits to one version, the one added last comes first.
    if (list.length > 0) out.set(key, list.sort((a, b) => b.version - a.version))
  }
  return Object.fromEntries(out)
}

/** `held` without the texts in `gone`, and without drafts that leaves with none. */
export function withoutEdits(held: EarlierEdits, gone: EarlierEdits): EarlierEdits {
  const left = Object.entries(held).map(([key, edits]): [string, EarlierEdit[]] => {
    const texts = Object.hasOwn(gone, key) ? gone[key]!.map((e) => e.text) : []
    return [key, edits.filter((e) => !texts.includes(e.text))]
  })
  return Object.fromEntries(left.filter(([, edits]) => edits.length > 0))
}

/** `held` with the texts in `offered` marked as on offer in the answer sent as `clientId`. */
export function withSent(held: EarlierEdits, offered: EarlierEdits, clientId: string): EarlierEdits {
  const lists = Object.entries(held).map(([key, edits]): [string, EarlierEdit[]] => {
    const texts = Object.hasOwn(offered, key) ? offered[key]!.map((e) => e.text) : []
    return [key, edits.map((e) => (texts.includes(e.text) ? { ...e, sent: clientId } : e))]
  })
  return Object.fromEntries(lists)
}

/** `held` without the edits that were on offer in the saved answers `clientIds`. */
export function withoutSent(held: EarlierEdits, clientIds: string[]): EarlierEdits {
  const left = Object.entries(held).map(([key, edits]): [string, EarlierEdit[]] => [
    key,
    edits.filter((e) => e.sent === undefined || !clientIds.includes(e.sent)),
  ])
  return Object.fromEntries(left.filter(([, edits]) => edits.length > 0))
}

/** The storage key of a page's earlier edits. */
export const earlierKey = (pageId: string) => `ao:earlier:${pageId}`

const isObject = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v)
const isEdit = (v: unknown): v is EarlierEdit => isObject(v) && typeof v.version === 'number' && typeof v.text === 'string'

/** The record stored under a page's id, with the creation time of the page it is for. Anything unreadable is left out. */
function read(pageId: string): { created: number; edits: EarlierEdits } | undefined {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(earlierKey(pageId)) ?? 'null')
    if (!isObject(saved) || typeof saved.created !== 'number' || !isObject(saved.edits)) return undefined
    const lists = Object.entries(saved.edits).map(([key, v]): [string, EarlierEdit[]] => [
      key,
      Array.isArray(v) ? v.filter(isEdit) : [],
    ])
    return { created: saved.created, edits: Object.fromEntries(lists.filter(([, edits]) => edits.length > 0)) }
  } catch {
    return undefined
  }
}

/**
 * The earlier edits stored in this browser for the page created at
 * `created`; none for another page under the same id.
 */
export function loadEarlier(pageId: string, created: number): EarlierEdits {
  const saved = read(pageId)
  return saved?.created === created ? saved.edits : {}
}

/**
 * Stores the page's edits, unless the record is a newer page's, published
 * under the id since. Says whether it did.
 */
function save(pageId: string, created: number, edits: EarlierEdits): boolean {
  if ((read(pageId)?.created ?? created) > created) return false
  if (Object.keys(edits).length === 0) {
    clearEarlier(pageId)
    return true
  }
  try {
    localStorage.setItem(earlierKey(pageId), JSON.stringify({ created, edits }))
    return true
  } catch {
    // Storage is full or turned off: they stay on offer here, just not across a reload.
    return false
  }
}

/**
 * Adds to the stored edits, which another tab may have added to as well (D5),
 * by `merge`: kept text (`keptText.ts`) has a rule of its own. Says whether
 * they are stored: while they aren't, what they came from must not go.
 */
export function keepEarlier(pageId: string, created: number, added: EarlierEdits, merge = withEdits): boolean {
  return Object.keys(added).length === 0 || save(pageId, created, merge(loadEarlier(pageId, created), added))
}

/** Takes `gone` out of the stored edits, leaving any other tab's (D5). */
export function dropEarlier(pageId: string, created: number, gone: EarlierEdits): void {
  if (Object.keys(gone).length > 0) save(pageId, created, withoutEdits(loadEarlier(pageId, created), gone))
}

/** Marks the stored edits that are in `offered` as on offer in the answer sent as `clientId`. */
export function markSent(pageId: string, created: number, offered: EarlierEdits, clientId: string): void {
  if (Object.keys(offered).length > 0) save(pageId, created, withSent(loadEarlier(pageId, created), offered, clientId))
}

/** Takes out the stored edits that were on offer in the saved answers `clientIds` (pages never share a client id). */
export function dropSent(pageId: string, clientIds: string[]): void {
  const saved = read(pageId)
  if (saved) save(pageId, saved.created, withoutSent(saved.edits, clientIds))
}

export function clearEarlier(pageId: string): void {
  try {
    localStorage.removeItem(earlierKey(pageId))
  } catch {
    // Storage is turned off: there is nothing to clear.
  }
}
