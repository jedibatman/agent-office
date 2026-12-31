// Carrying staged choices to a new version of the page. An item is `new` if
// its key wasn't there before and `changed` if its fingerprint differs; the
// fingerprints (and a blocks page's outline) are all the old version this
// needs, so a reload carries over the same way.

import { carryBlocks } from '../blocks/carry'
import { HEADER, PAGE } from '../pages/stage'
import type { Ask, Draft, Question } from '../pages/shapes'
import type { EarlierEdits } from './earlier'
import { fingerprints, fingerprintsAsListed, itemsOf } from './staged'
import type { Marks, PageData, Staged } from './types'

export interface Carried {
  staged: Staged
  marks: Marks
  /** Your edits of agent texts that have since changed, with the version `s` was on: offered back, never staged. */
  earlierEdits: EarlierEdits
}

/**
 * Moves `s` to version `toVersion` of the same type, with data `to` and the page's `title`.
 * A pick (an option, Other, a decision, a draft verdict) carries only if its
 * item is still there, unchanged, and still offers what was picked: a pick
 * on a changed item is cleared, so you pick again against the text on
 * screen. A plan's verdict is on the whole plan, so any new, changed or
 * removed section, question or header clears it. Notes are your own words
 * and stay while their item does. A draft edit carries only if the agent
 * text is still the one it started from; otherwise it becomes an earlier
 * edit. A blocks page's values follow the block rule (`carryBlocks`).
 */
export function carryOver(s: Staged, to: PageData, toVersion: number, title?: string): Carried {
  const prints = fingerprints(to, title)
  // Work saved before frames were sorted has these: it is unchanged if either matches.
  const listed = fingerprintsAsListed(to, title)
  const items = itemsOf(to, title)
  const marks: Marks = {}
  for (const [key, print] of Object.entries(prints)) {
    // A plan always had a header: work saved before it had a print sees it as changed.
    if (!Object.hasOwn(s.prints, key)) marks[key] = key === HEADER ? 'changed' : 'new'
    else if (s.prints[key] !== print && s.prints[key] !== listed[key]) marks[key] = 'changed'
  }
  const removed = Object.keys(s.prints).some((key) => !Object.hasOwn(prints, key))
  /** The item is there and unchanged, so a pick on it still means what it meant. */
  const same = (key: string) => Object.hasOwn(prints, key) && marks[key] === undefined
  const exists = (key: string) => Object.hasOwn(prints, key)

  const values: Record<string, string> = {}
  for (const [key, value] of Object.entries(s.values)) {
    if (!same(key)) continue
    const item = items.get(key)
    const offered = key.startsWith('q:')
      ? (item as Question).options.some((o) => o.id === value)
      : key.startsWith('a:') && (item as Ask).choices.includes(value)
    if (offered) values[key] = value
  }

  const other: Record<string, string> = {}
  for (const [key, text] of Object.entries(s.other)) {
    if (key.startsWith('q:') && same(key) && (items.get(key) as Question).other) other[key] = text
  }

  const notes: Record<string, string> = {}
  for (const [key, text] of Object.entries(s.notes)) {
    if (key === PAGE || exists(key)) notes[key] = text
  }

  const verdicts: Record<string, string> = {}
  for (const [key, verdict] of Object.entries(s.verdicts)) {
    const keep = key === PAGE ? Object.keys(marks).length === 0 && !removed : key.startsWith('d:') && same(key)
    if (keep) verdicts[key] = verdict
  }

  const drafts: Staged['drafts'] = {}
  const earlierEdits: EarlierEdits = {}
  for (const [key, edit] of Object.entries(s.drafts)) {
    const draft = items.get(key) as Draft | undefined
    // Typed back to the text it started from: no edit at all.
    // A draft that is gone or no longer editable can't take the edit back.
    if (!draft || !draft.editable || !key.startsWith('d:') || edit.text === edit.base) continue
    if (draft.text === edit.base) drafts[key] = edit
    else if (edit.text !== draft.text) earlierEdits[key] = [{ version: s.version, text: edit.text }]
  }

  const staged: Staged = { type: s.type, version: toVersion, prints, values, other, notes, verdicts, drafts }
  if ('blocks' in to) {
    const blocks = carryBlocks(s, to, marks)
    staged.inputs = blocks.inputs
    staged.outline = blocks.outline
    Object.assign(other, blocks.other)
    Object.assign(marks, blocks.marks)
  }
  // Still the same page: a later version is no reason to reload.
  if (s.created !== undefined) staged.created = s.created
  return {
    staged,
    marks,
    earlierEdits,
  }
}
