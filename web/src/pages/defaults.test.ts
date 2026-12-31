import { describe, expect, it } from 'vitest'
import { fingerprints } from '../answer/staged'
import {
  answerData,
  blocksData,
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
    // From before a card said what its buttons do, so it can still be deferred.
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
    // An older service sends no `rewriting`; a closed page is closed, whatever else is set.
    for (const absent of [{}, { rewriting: null }, { rewriting: false }, { rewriting: true, closed: true }]) {
      expect(questionState(absent), JSON.stringify(absent)).toMatchObject({ rewriting: false })
    }
    expect(questionState({ rewriting: true })).toMatchObject({ rewriting: true, closed: false })
    expect(checksState({ steps: null, order: null })).toMatchObject({ order: [], steps: {} })
    expect(workState({ items: null })).toMatchObject({ items: {} })
  })

  it('blocks_data_applies_defaults', () => {
    const o = [{ id: 'a', name: 'A' }, { id: 'b', name: 'B' }, { id: 'c', name: 'C' }]
    const data = blocksData({
      summary: 'S',
      blocks: [
        { type: 'text', body: 'Hi' },
        { type: 'choice', id: 'k', label: 'K', options: o },
        { type: 'multi', id: 'm', label: 'M', options: o },
        { type: 'field', id: 'f', label: 'F' },
        { type: 'number', id: 'n', label: 'N' },
        {
          type: 'group',
          title: 'G',
          blocks: [{ type: 'rows', id: 'r', label: 'R', columns: ['C'], rows: [{ id: 'x', cells: ['1', 2, null] }], choices: ['Keep'] }],
        },
        { type: 'callout', tone: 'warning', body: 'Careful' },
        { type: 'table', columns: ['A'], rows: [[1], ['t'], [null]] },
        { type: 'toggle', id: 't', label: 'T', showIf: { input: 'k', equals: 'a' } },
        { type: 'mystery', id: 'q' },
      ],
    })
    expect(data.allowNote).toBe(true)
    expect(data.summary).toBe('S')
    const [text, choice, multi, field, num, group, callout, table, toggle, ...rest] = data.blocks
    expect(rest).toEqual([])
    expect(text).toEqual({ type: 'text', body: 'Hi' })
    expect(choice).toMatchObject({ type: 'choice', other: false, optional: false })
    expect(multi).toMatchObject({ type: 'multi', min: 1, max: 3 })
    expect(field).toMatchObject({ type: 'field', maxLength: 4000, multiline: false })
    expect(num).toMatchObject({ type: 'number', control: 'box' })
    expect(group).toMatchObject({ type: 'group', title: 'G', folded: false })
    expect(group?.type === 'group' && group.blocks[0]).toMatchObject({ type: 'rows', note: false, rows: [{ id: 'x', cells: ['1', 2, null] }] })
    expect(callout).toMatchObject({ type: 'callout', tone: 'warning' })
    expect(table).toMatchObject({ type: 'table', rows: [[1], ['t'], [null]] })
    expect(toggle).toMatchObject({ type: 'toggle', showIf: { input: 'k', equals: 'a' } })

    // Given values win over the defaults.
    const set = blocksData({
      allowNote: false,
      blocks: [
        { type: 'choice', id: 'k', label: 'K', options: o, other: true, optional: true },
        { type: 'multi', id: 'm', label: 'M', options: o, min: 2, max: 2 },
        { type: 'field', id: 'f', label: 'F', maxLength: 10, multiline: true },
        { type: 'number', id: 'n', label: 'N', control: 'slider', min: 1, max: 5, default: 3 },
        { type: 'group', title: 'G', folded: true, blocks: [{ type: 'rows', id: 'r', label: 'R', columns: ['C'], rows: [], choices: ['Keep'], note: true }] },
      ],
    })
    expect(set.allowNote).toBe(false)
    expect(set.blocks[0]).toMatchObject({ other: true, optional: true })
    expect(set.blocks[1]).toMatchObject({ min: 2, max: 2 })
    expect(set.blocks[2]).toMatchObject({ maxLength: 10, multiline: true })
    expect(set.blocks[3]).toMatchObject({ control: 'slider', min: 1, max: 5, default: 3 })
    expect(set.blocks[4]).toMatchObject({ folded: true, blocks: [{ note: true }] })

    // A blocks page is a page you answer.
    expect(answerData('blocks', { blocks: [] })).toEqual({ blocks: [], allowNote: true })
  })

  it('defaults_keep_images_on_options_and_asks', () => {
    const images = [
      { asset: 'a'.repeat(64), alt: 'Before the change', label: 'Before' },
      { asset: 'b'.repeat(64), alt: 'After the change', label: 'After' },
    ]
    const one = [{ asset: 'c'.repeat(64), alt: 'Alone' }]
    const optionsOf = (list: unknown) => optionsData({ questions: [{ id: 'q', title: 'Q', options: [{ id: 'o', name: 'O', ...(list === undefined ? {} : { images: list }) }] }] })
    const asksOf = (list: unknown) => decisionsData({ asks: [{ id: 'a', name: 'A', change: 'x', ...(list === undefined ? {} : { images: list }) }] })
    for (const list of [images, one]) {
      expect(optionsOf(list).questions[0]?.options[0]?.images).toEqual(list)
      expect(asksOf(list).asks[0]?.images).toEqual(list)
      // Block inputs read their options the same way.
      const block = blocksData({ blocks: [{ type: 'choice', id: 'c', label: 'C', options: [{ id: 'o', name: 'O', images: list }] }] }).blocks[0]
      expect(block?.type === 'choice' ? block.options[0]?.images : undefined).toEqual(list)
    }
    // The service stores `images: null` as sent: it is no images, and no change from none.
    for (const none of [undefined, null]) {
      expect(optionsOf(none).questions[0]?.options[0]?.images).toBeUndefined()
      expect(asksOf(none).asks[0]?.images).toBeUndefined()
    }
    expect(fingerprints(optionsOf(null))).toEqual(fingerprints(optionsOf(undefined)))
    expect(fingerprints(asksOf(null))).toEqual(fingerprints(asksOf(undefined)))
    expect(fingerprints(optionsOf(images))).not.toEqual(fingerprints(optionsOf(one)))
  })

  it('defaults_keep_the_cover_on_options_and_asks', () => {
    const frame = (label: string, more: Record<string, unknown> = {}) => ({ asset: 'a'.repeat(64), alt: `${label} the change`, label, ...more })
    const optionsOf = (images: unknown[]) => optionsData({ questions: [{ id: 'q', title: 'Q', options: [{ id: 'o', name: 'O', images }] }] }).questions[0]?.options[0]?.images
    const asksOf = (images: unknown[]) => decisionsData({ asks: [{ id: 'a', name: 'A', change: 'x', images }] }).asks[0]?.images
    for (const read of [optionsOf, asksOf]) {
      expect(read([frame('Before'), frame('After', { cover: true })])?.map((f) => f.cover)).toEqual([undefined, true])
      // `false` says nothing, as leaving it out does, and nor does anything else.
      for (const cover of [false, null, 'true', 1]) expect(read([frame('Before', { cover })])?.[0]?.cover).toBeUndefined()
      expect(read([frame('Before', { cover: false })])).toEqual(read([frame('Before')]))
    }
  })

  it('defaults_read_an_image_block', () => {
    const images = [{ asset: 'a'.repeat(64), alt: 'Before the change', label: 'Before' }, { asset: 'b'.repeat(64), alt: 'After it', label: 'After' }]
    const [full, bare] = blocksData({
      blocks: [
        { type: 'image', id: 'shot', caption: 'The panel', images, showIf: { input: 'k', equals: 'a' } },
        { type: 'image', images: [images[0]], caption: null },
      ],
    }).blocks
    expect(full).toEqual({ type: 'image', id: 'shot', caption: 'The panel', images, showIf: { input: 'k', equals: 'a' } })
    expect(bare).toEqual({ type: 'image', images: [images[0]] })
  })

  it('asks_have_the_buttons_of_their_kind', () => {
    const [yesNo, named, plain, older] = decisionsData({
      asks: [
        { id: 'a', name: 'A', change: 'x', reason: 'Because.', ifRejected: 'It stays.' },
        {
          id: 'b',
          name: 'B',
          change: 'y',
          choices: [
            { name: 'Leave It Out', effect: 'It stays on 4.', recommended: true, why: 'Nothing needs 5.' },
            { name: 'Merge It', effect: 'It moves to 5.' },
          ],
        },
        { id: 'c', name: 'C', change: 'z', choices: ['Right', 'Wrong'] },
        { id: 'd', name: 'D', change: 'w', reason: 'Because.', ifRejected: null, choices: null },
      ],
    }).asks
    expect(yesNo).toMatchObject({ choices: ['Approve', 'Reject'], ifRejected: 'It stays.' })
    expect(yesNo?.named).toBeUndefined()
    // The buttons are the names, as a decision holds them.
    expect(named?.choices).toEqual(['Leave It Out', 'Merge It'])
    expect(named?.named).toEqual([
      { name: 'Leave It Out', effect: 'It stays on 4.', recommended: true, why: 'Nothing needs 5.' },
      { name: 'Merge It', effect: 'It moves to 5.', recommended: false },
    ])
    expect(plain?.choices).toEqual(['Right', 'Wrong'])
    expect(older?.choices).toEqual(['Approve', 'Reject', 'Defer'])
    for (const ask of [plain, older]) {
      expect(ask?.named).toBeUndefined()
      expect(ask?.ifRejected).toBeUndefined()
    }
  })

  it('drafts_keep_the_recommended_verdict', () => {
    const picks = (values: unknown[]) =>
      draftData({ drafts: values.map((recommend, i) => ({ id: `${i}`, target: 'T', name: 'N', text: 'x', recommend })) }).drafts.map((d) => d.recommend)
    expect(picks(['approve', 'skip', undefined, null, 'change'])).toEqual(['approve', 'skip', undefined, undefined, undefined])
  })

  it('older_asks_and_drafts_keep_their_fingerprints', () => {
    // Taken from the code before asks and drafts named the agent's pick. Unsent work is kept with
    // these, so an older page that hashed differently would drop it as Changed.
    const asks = decisionsData({
      asks: [
        { id: 'old', name: 'Delete the Volume', kind: 'Live Write', change: 'Delete it.', reason: 'Nothing mounts it.', risk: 'Data is lost.' },
        { id: 'bare', name: 'Post the Comment', change: 'Post it.' },
        { id: 'plain', name: 'Is It the Blue One?', change: 'The second cable.', choices: ['Right', 'Wrong'] },
      ],
    })
    expect(fingerprints(asks)).toEqual({ 'a:old': 'f45b770e', 'a:bare': '166535ea', 'a:plain': '5ab438c7' })
    const drafts = draftData({
      drafts: [
        { id: 'pr', target: 'PR', name: 'The PR', text: 'Words.', why: 'Opens it.' },
        { id: 'chat', target: 'Chat', name: 'Heads-Up', text: 'It drops today.', editable: false },
      ],
    })
    expect(fingerprints(drafts)).toEqual({ 'd:pr': '27591241', 'd:chat': '1b1db0a5' })
  })
})
