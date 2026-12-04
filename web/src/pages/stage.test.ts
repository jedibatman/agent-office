import { describe, expect, it } from 'vitest'
import type { Staged } from '../answer/types'
import { resetDraft, setDraftText } from './stage'

const blank: Staged = { version: 1, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }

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
