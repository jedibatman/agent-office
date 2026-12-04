import { describe, expect, it } from 'vitest'
import {
  checksState,
  decisionsData,
  draftData,
  draftIsMarkdown,
  draftLength,
  optionsData,
  planData,
  questionState,
  submitLabel,
  workData,
  workState,
} from './defaults'

describe('it-pages defaults', () => {
  it('applies_it_pages_defaults', () => {
    const options = optionsData({
      questions: [{ id: 'q', title: 'Q', options: [{ id: 'a', name: 'A' }] }],
    })
    expect(options.allowNote).toBe(true)
    expect(options.questions[0]).toMatchObject({ other: true, optional: false })
    expect(options.questions[0]?.options[0]).toMatchObject({ pros: [], cons: [], recommended: false })
    expect(optionsData({ questions: [], allowNote: false }).allowNote).toBe(false)
    expect(
      optionsData({ questions: [{ id: 'q', title: 'Q', other: false, optional: true, options: [] }] }).questions[0],
    ).toMatchObject({ other: false, optional: true })

    const decisions = decisionsData({
      asks: [
        { id: 'a', name: 'A', change: 'x' },
        { id: 'b', name: 'B', change: 'y', choices: ['Go', 'Stop'] },
      ],
    })
    expect(decisions.asks[0]?.choices).toEqual(['Approve', 'Reject', 'Defer'])
    expect(decisions.asks[1]?.choices).toEqual(['Go', 'Stop'])
    expect(decisions.allowPartial).toBe(false)

    const plan = planData({ sections: [{ heading: 'H', body: 'B' }], questions: [] })
    expect(plan.sections[0]?.questions).toEqual([])

    const work = workData({})
    expect(work).toMatchObject({ doneDays: 14, staleHours: 48 })
    expect(workData({ doneDays: 3, staleHours: 6 })).toMatchObject({ doneDays: 3, staleHours: 6 })

    const draft = draftData({ drafts: [{ id: 'd', target: 'T', name: 'N', text: 'x' }] })
    expect(draft.questions).toEqual([])
    expect(draft.drafts[0]?.editable).toBe(true)
    // Kit rule: Markdown when asked, or when not editable and not refused.
    expect(draftIsMarkdown({ editable: true })).toBe(false)
    expect(draftIsMarkdown({ editable: true, markdown: true })).toBe(true)
    expect(draftIsMarkdown({ editable: false })).toBe(true)
    expect(draftIsMarkdown({ editable: false, markdown: false })).toBe(false)

    // Kit rule: a draft's limit counts UTF-16 code units.
    expect(draftLength('abc')).toBe(3)
    expect(draftLength('\u{1F600}é')).toBe(3)

    expect(submitLabel('options', {})).toBe('Submit Decisions')
    expect(submitLabel('decisions', {})).toBe('Submit Decisions')
    expect(submitLabel('plan', {})).toBe('Submit Review')
    expect(submitLabel('draft', {})).toBe('Submit Review')
    expect(submitLabel('plan', { submitLabel: 'Ship It' })).toBe('Ship It')

    // Absent and null state fields read as their defaults.
    expect(questionState({})).toMatchObject({ closed: false })
    expect(questionState({ closed: null, status: null })).toMatchObject({ closed: false, status: undefined })
    expect(checksState({ steps: null, order: null })).toMatchObject({ order: [], steps: {} })
    expect(workState({ items: null })).toMatchObject({ items: {} })
  })
})
