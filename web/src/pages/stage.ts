// Pure updates to `Staged`: each returns a new object for the `stage` event,
// leaving the one it was given unchanged.

import type { Staged } from '../answer/types'
import type { BlockValue, RowPick } from './shapes'

/** The note and verdict key for the page as a whole. */
export const PAGE = 'page'

/** The item key of a plan's header: its title, item and summary. */
export const HEADER = 'p:summary'

export const questionKey = (id: string) => `q:${id}`
export const askKey = (id: string) => `a:${id}`
export const draftKey = (id: string) => `d:${id}`
export const sectionKey = (index: number) => `s:${index}`
export const inputKey = (id: string) => `i:${id}`

function without<T>(map: Record<string, T>, key: string): Record<string, T> {
  const next = { ...map }
  delete next[key]
  return next
}

/** Picks an option or a choice; for a question, drops any Other answer. */
export function pick(s: Staged, key: string, value: string): Staged {
  return { ...s, values: { ...s.values, [key]: value }, other: without(s.other, key) }
}

/** Picks Other on a question, keeping any text already typed. */
export function pickOther(s: Staged, key: string): Staged {
  return { ...s, values: without(s.values, key), other: { ...s.other, [key]: s.other[key] ?? '' } }
}

export function setOther(s: Staged, key: string, text: string): Staged {
  return { ...s, values: without(s.values, key), other: { ...s.other, [key]: text } }
}

export function setNote(s: Staged, key: string, text: string): Staged {
  return { ...s, notes: { ...s.notes, [key]: text } }
}

export function setVerdict(s: Staged, key: string, verdict: string): Staged {
  return { ...s, verdicts: { ...s.verdicts, [key]: verdict } }
}

/**
 * Stages a draft's text as typed. The first keystroke creates the entry, with
 * `base` the agent text it started from; later ones keep that base.
 */
export function setDraftText(s: Staged, key: string, text: string, agentText: string): Staged {
  const base = s.drafts[key]?.base ?? agentText
  return { ...s, drafts: { ...s.drafts, [key]: { text, base } } }
}

/** Drops the edit: the draft is the agent's text again. */
export function resetDraft(s: Staged, key: string): Staged {
  return { ...s, drafts: without(s.drafts, key) }
}

/** Stages a block input's value; for a choice, drops any Other answer. */
export function setInput(s: Staged, key: string, value: BlockValue): Staged {
  return { ...s, inputs: { ...s.inputs, [key]: value }, other: without(s.other, key) }
}

/** Leaves a block input blank: staged as `null`, so its default doesn't come back. */
export function clearInput(s: Staged, key: string): Staged {
  return setInput(s, key, null)
}

/**
 * Takes a block input's staged value and Other text away: an input with no
 * default reads as never touched.
 */
export function dropInput(s: Staged, key: string): Staged {
  return { ...s, inputs: without(s.inputs ?? {}, key), other: without(s.other, key) }
}

/** Picks Other on a block choice, keeping any text already typed; its option goes. */
export function pickInputOther(s: Staged, key: string): Staged {
  return { ...s, inputs: without(s.inputs ?? {}, key), other: { ...s.other, [key]: s.other[key] ?? '' } }
}

/** Stages a block choice's Other text; its option goes. */
export function setInputOther(s: Staged, key: string, text: string): Staged {
  return { ...s, inputs: without(s.inputs ?? {}, key), other: { ...s.other, [key]: text } }
}

/**
 * Ticks or unticks option `id` of a `multi` whose options are `listed`. The
 * picks stay in the listed order, so ticking one again gives the same value;
 * none left takes the value away.
 */
export function setMulti(s: Staged, key: string, listed: readonly string[], id: string, on: boolean): Staged {
  const now = s.inputs?.[key]
  const picked = new Set(Array.isArray(now) ? now : [])
  if (on) picked.add(id)
  else picked.delete(id)
  const next = listed.filter((o) => picked.has(o))
  return next.length === 0 ? dropInput(s, key) : setInput(s, key, next)
}

/**
 * The row picks staged for a `rows` input, as entries. Row ids are the
 * agent's own, so picks are never set by bracket assignment: a row named
 * `__proto__` would set the object's prototype instead of a key.
 */
function rowPicks(s: Staged, key: string): [string, RowPick][] {
  const now = s.inputs?.[key]
  return now !== null && typeof now === 'object' && !Array.isArray(now) ? Object.entries(now) : []
}

/** `picks` with `row` set to `pick` in place (or added last), or taken out when `pick` is undefined, staged on `key`. */
function withRow(s: Staged, key: string, picks: [string, RowPick][], row: string, pick: RowPick | undefined): Staged {
  const at = picks.findIndex(([id]) => id === row)
  const next = picks.filter(([id]) => id !== row)
  if (pick !== undefined) next.splice(at === -1 ? next.length : at, 0, [row, pick])
  // fromEntries defines own keys, so any row id is just a key.
  return next.length === 0 ? dropInput(s, key) : setInput(s, key, Object.fromEntries(next))
}

const pickOf = (picks: [string, RowPick][], row: string) => picks.find(([id]) => id === row)?.[1]

/** Picks `choice` for `row` of a `rows` input, keeping the row's note. */
export function setRowChoice(s: Staged, key: string, row: string, choice: string): Staged {
  const picks = rowPicks(s, key)
  const note = pickOf(picks, row)?.note
  return withRow(s, key, picks, row, note === undefined ? { choice } : { choice, note })
}

/**
 * Stages `note` for `row` of a `rows` input. A blank note (spaces only
 * too) is left out, never `null`; a note on a row not picked yet waits with an empty choice, and a
 * row left with neither goes, as does the value once no row is left.
 */
export function setRowNote(s: Staged, key: string, row: string, note: string): Staged {
  const picks = rowPicks(s, key)
  const choice = pickOf(picks, row)?.choice ?? ''
  const pick = note.trim() !== '' ? { choice, note } : choice !== '' ? { choice } : undefined
  return withRow(s, key, picks, row, pick)
}

/** Takes `row`'s pick and note away from a `rows` input; the value goes once no row is left. */
export function clearRow(s: Staged, key: string, row: string): Staged {
  return withRow(s, key, rowPicks(s, key), row, undefined)
}
