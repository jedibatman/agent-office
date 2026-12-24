// Your earlier edits: draft texts you typed that a new version, a pre-fill or
// Restore moved out of the box. They are offered back, never sent, and kept
// in a local storage record of their own, so nothing that replaces or clears
// staged work can take them along (fix-lost-draft-edits D4).

export interface EarlierEdit {
  /** The version the edit was made on. */
  version: number
  text: string
}

/** Draft key to that draft's earlier edits, newest version first. */
export type EarlierEdits = Record<string, EarlierEdit[]>

/** `held` with `added`: a text a draft already has is kept once, and an emptied box is no edit. */
export function withEdits(held: EarlierEdits, added: EarlierEdits): EarlierEdits {
  const out = new Map(Object.entries(held))
  for (const [key, edits] of Object.entries(added)) {
    const list = [...(out.get(key) ?? [])]
    for (const edit of edits) if (edit.text !== '' && !list.some((e) => e.text === edit.text)) list.unshift(edit)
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

/** The storage key of a page's earlier edits. */
export const earlierKey = (pageId: string) => `ao:earlier:${pageId}`

const isObject = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v)
const isEdit = (v: unknown): v is EarlierEdit => isObject(v) && typeof v.version === 'number' && typeof v.text === 'string'

/**
 * The earlier edits stored in this browser for the page created at
 * `created`; none for an earlier page under the same id. Anything
 * unreadable in the record is left out.
 */
export function loadEarlier(pageId: string, created: number): EarlierEdits {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(earlierKey(pageId)) ?? 'null')
    if (!isObject(saved) || saved.created !== created || !isObject(saved.edits)) return {}
    const lists = Object.entries(saved.edits).map(([key, v]): [string, EarlierEdit[]] => [
      key,
      Array.isArray(v) ? v.filter(isEdit) : [],
    ])
    return Object.fromEntries(lists.filter(([, edits]) => edits.length > 0))
  } catch {
    return {}
  }
}

function save(pageId: string, created: number, edits: EarlierEdits): void {
  if (Object.keys(edits).length === 0) return clearEarlier(pageId)
  try {
    localStorage.setItem(earlierKey(pageId), JSON.stringify({ created, edits }))
  } catch {
    // Storage is full or turned off: they stay on offer here, just not across a reload.
  }
}

/** Adds to the stored edits, which another tab may have added to as well (D5). */
export function keepEarlier(pageId: string, created: number, added: EarlierEdits): void {
  if (Object.keys(added).length > 0) save(pageId, created, withEdits(loadEarlier(pageId, created), added))
}

/** Takes `gone` out of the stored edits, leaving any other tab's (D5). */
export function dropEarlier(pageId: string, created: number, gone: EarlierEdits): void {
  if (Object.keys(gone).length > 0) save(pageId, created, withoutEdits(loadEarlier(pageId, created), gone))
}

export function clearEarlier(pageId: string): void {
  try {
    localStorage.removeItem(earlierKey(pageId))
  } catch {
    // Storage is turned off: there is nothing to clear.
  }
}
