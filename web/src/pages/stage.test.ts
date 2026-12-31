import { describe, expect, it } from 'vitest'
import type { Staged } from '../answer/types'
import { dropInput, pickInputOther, resetDraft, setDraftText, setInput, setInputOther, setMulti, setRowChoice, setRowNote } from './stage'

const blank: Staged = { type: 'options', version: 1, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }

describe('staging drafts', () => {
  it('draft_edit_is_staged_on_first_input_only', () => {
    const typed = setDraftText(blank, 'd:pr', 'New text', 'Agent text')
    expect(typed.drafts['d:pr']).toEqual({ text: 'New text', base: 'Agent text' })
    expect(blank.drafts).toEqual({})
    // The base stays the agent text the edit started from.
    expect(setDraftText(typed, 'd:pr', 'Newer', 'Changed agent text').drafts['d:pr']).toEqual({
      text: 'Newer',
      base: 'Agent text',
    })
    expect(resetDraft(typed, 'd:pr').drafts).toEqual({})
  })
})

describe('staging block inputs', () => {
  const OPTIONS = ['a', 'b', 'c'] as const

  it('multi_keeps_options_in_listed_order', () => {
    const c = setMulti(blank, 'i:tags', OPTIONS, 'c', true)
    const ca = setMulti(c, 'i:tags', OPTIONS, 'a', true)
    expect(ca.inputs?.['i:tags']).toEqual(['a', 'c'])
    // Unticked and ticked again: the same array as before.
    const again = setMulti(setMulti(ca, 'i:tags', OPTIONS, 'a', false), 'i:tags', OPTIONS, 'a', true)
    expect(again.inputs?.['i:tags']).toEqual(['a', 'c'])
    // The last one unticked leaves nothing staged.
    const none = setMulti(setMulti(c, 'i:tags', OPTIONS, 'c', false), 'i:tags', OPTIONS, 'b', false)
    expect(none.inputs).toEqual({})
  })

  it('row_notes_are_never_null', () => {
    const picked = setRowChoice(blank, 'i:rows', 'r1', 'Keep')
    const noted = setRowNote(picked, 'i:rows', 'r1', 'Because')
    expect(noted.inputs?.['i:rows']).toEqual({ r1: { choice: 'Keep', note: 'Because' } })
    // A note cleared is left out, never null.
    expect(setRowNote(noted, 'i:rows', 'r1', '').inputs?.['i:rows']).toEqual({ r1: { choice: 'Keep' } })
    // The choice keeps the note.
    expect(setRowChoice(noted, 'i:rows', 'r1', 'Drop').inputs?.['i:rows']).toEqual({ r1: { choice: 'Drop', note: 'Because' } })
    // A note on a row not picked yet waits for its pick; cleared again, the row goes.
    const early = setRowNote(blank, 'i:rows', 'r2', 'Later')
    expect(early.inputs?.['i:rows']).toEqual({ r2: { choice: '', note: 'Later' } })
    expect(setRowNote(early, 'i:rows', 'r2', '').inputs).toEqual({})
    // A note of spaces only is blank too.
    expect(setRowNote(blank, 'i:rows', 'r3', '   ').inputs).toEqual({})
    expect(setRowNote(noted, 'i:rows', 'r1', ' \n ').inputs?.['i:rows']).toEqual({ r1: { choice: 'Keep' } })
    const all = [picked, noted, early, setRowNote(noted, 'i:rows', 'r1', '')]
    for (const s of all) expect(JSON.stringify(s.inputs)).not.toContain('null')
  })

  it('other_and_values_replace_each_other', () => {
    const picked = setInput(blank, 'i:keep', 'a')
    const other = pickInputOther(picked, 'i:keep')
    expect(other.inputs).toEqual({})
    expect(other.other).toEqual({ 'i:keep': '' })
    expect(setInputOther(other, 'i:keep', 'Neither').other).toEqual({ 'i:keep': 'Neither' })
    expect(setInput(other, 'i:keep', 'b').other).toEqual({})
    expect(dropInput(picked, 'i:keep').inputs).toEqual({})
    // Dropped, Other text goes too.
    expect(dropInput(other, 'i:keep').other).toEqual({})
  })
})
