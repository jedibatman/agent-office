// Pure updates to `Staged`: each returns a new object for the `stage` event,
// leaving the one it was given unchanged.

import type { Staged } from '../answer/types'
import type { BlockValue } from './shapes'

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
