import { describe, expect, it } from 'vitest'
import { decisionsData, draftData, optionsData, planData } from '../pages/defaults'
import { pick, pickOther, setDraftText, setNote, setVerdict } from '../pages/stage'
import { carryOver } from './carry'
import { fresh } from './staged'
import type { Staged } from './types'

const q = (id: string, title: string, options: string[], extra: Record<string, unknown> = {}) => ({
  id,
  title,
  options: options.map((o) => ({ id: o, name: o.toUpperCase() })),
  ...extra,
})

const options = (...questions: unknown[]) => optionsData({ questions })

describe('carry-over', () => {
  it('marks_new_and_changed_items', () => {
    const v1 = options(q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws', 'gcp']))
    const v2 = options(q('db', 'Database', ['pg', 'my']), q('host', 'Where to host?', ['aws', 'gcp']), q('cache', 'Cache', ['redis']))
    const out = carryOver(fresh('options', v1, 1), v2, 2)
    expect(out.marks).toEqual({ 'q:host': 'changed', 'q:cache': 'new' })
    expect(out.staged.version).toBe(2)
    // The fingerprints are now the new version's, so the next carry-over compares against it.
    expect(out.staged.prints).toEqual(fresh('options', v2, 2).prints)
    expect(carryOver(out.staged, v2, 3).marks).toEqual({})

    // Sections, asks and drafts are items too.
    const p1 = planData({ sections: [{ heading: 'One', body: 'a' }], questions: [] })
    const p2 = planData({ sections: [{ heading: 'One', body: 'b' }, { heading: 'Two', body: 'c' }], questions: [] })
    expect(carryOver(fresh('plan', p1, 1), p2, 2).marks).toEqual({ 's:0': 'changed', 's:1': 'new' })
    const d1 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c' }] })
    const d2 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c2' }, { id: 'y', name: 'Y', change: 'c' }] })
    expect(carryOver(fresh('decisions', d1, 1), d2, 2).marks).toEqual({ 'a:x': 'changed', 'a:y': 'new' })
  })

  it('carries_picks_whose_ids_exist', () => {
    const v1 = optionsData({ summary: 'First', questions: [q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws'])] })
    const v2 = optionsData({ summary: 'Second', questions: [q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws'])] })
    let s = fresh('options', v1, 1)
    s = pick(s, 'q:db', 'my')
    s = pickOther(s, 'q:host')
    s = setNote(s, 'page', 'A note')
    const out = carryOver(s, v2, 2)
    expect(out.marks).toEqual({})
    expect(out.staged.values).toEqual({ 'q:db': 'my' })
    expect(out.staged.other).toEqual({ 'q:host': '' })
    expect(out.staged.notes).toEqual({ page: 'A note' })

    // A decision carries when its ask and choice are still there.
    const a1 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c' }] })
    let d = fresh('decisions', a1, 1)
    d = pick(d, 'a:x', 'Reject')
    d = setNote(d, 'a:x', 'Not now')
    const kept = carryOver(d, decisionsData({ summary: 'New', asks: [{ id: 'x', name: 'X', change: 'c' }] }), 2)
    expect(kept.staged.values).toEqual({ 'a:x': 'Reject' })
    expect(kept.staged.notes).toEqual({ 'a:x': 'Not now' })
  })

  const yesNo = { id: 'x', name: 'X', change: 'c', reason: 'r', ifRejected: 'It stays.' }
  const choices = [{ name: 'Go', effect: 'It goes.', recommended: true, why: 'Ready.' }, { name: 'Wait', effect: 'It waits.' }]
  const named = { id: 'y', name: 'Y', change: 'c', choices }

  it('picks_on_both_kinds_of_ask_carry_and_clear', () => {
    let s = pick(fresh('decisions', decisionsData({ asks: [yesNo, named] }), 1), 'a:x', 'Approve')
    s = pick(s, 'a:y', 'Wait')
    const same = carryOver(s, decisionsData({ summary: 'New', asks: [yesNo, named] }), 2)
    expect(same.marks).toEqual({})
    expect(same.staged.values).toEqual({ 'a:x': 'Approve', 'a:y': 'Wait' })

    // What a button does is what you picked: with other words you pick again.
    const reworded = decisionsData({
      asks: [{ ...yesNo, ifRejected: 'It goes too.' }, { ...named, choices: [choices[0], { name: 'Wait', effect: 'It waits a week.' }] }],
    })
    const cleared = carryOver(s, reworded, 2)
    expect(cleared.marks).toEqual({ 'a:x': 'changed', 'a:y': 'changed' })
    expect(cleared.staged.values).toEqual({})
    // So is a recommendation that moved, on an ask or a draft.
    const moved = decisionsData({ asks: [yesNo, { ...named, choices: [{ name: 'Go', effect: 'It goes.' }, { ...choices[1], recommended: true, why: 'Not ready.' }] }] })
    expect(carryOver(s, moved, 2).marks).toEqual({ 'a:y': 'changed' })
    // A card of the other kind asks again; your note stays.
    const swapped = carryOver(setNote(s, 'a:x', 'Why now?'), decisionsData({ asks: [{ ...named, id: 'x' }, { ...yesNo, id: 'y' }] }), 2)
    expect(swapped.marks).toEqual({ 'a:x': 'changed', 'a:y': 'changed' })
    expect(swapped.staged.values).toEqual({})
    expect(swapped.staged.notes).toEqual({ 'a:x': 'Why now?' })
    const draft = (recommend: string) => draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 't', why: 'w', recommend }] })
    const verdict = setVerdict(fresh('draft', draft('approve'), 1), 'd:pr', 'approve')
    expect(carryOver(verdict, draft('approve'), 2).staged.verdicts).toEqual({ 'd:pr': 'approve' })
    expect(carryOver(verdict, draft('skip'), 2).staged.verdicts).toEqual({})
  })

  it('an_older_asks_unsent_pick_survives_the_update', () => {
    // As the code before the update left it in the browser: the prints are that code's own.
    const kept: Staged = {
      type: 'decisions',
      version: 1,
      prints: { 'a:old': 'f45b770e', 'a:plain': '5ab438c7' },
      values: { 'a:old': 'Defer', 'a:plain': 'Wrong' },
      other: {},
      notes: {},
      verdicts: {},
      drafts: {},
    }
    const asks = [
      { id: 'old', name: 'Delete the Volume', kind: 'Live Write', change: 'Delete it.', reason: 'Nothing mounts it.', risk: 'Data is lost.' },
      { id: 'plain', name: 'Is It the Blue One?', change: 'The second cable.', choices: ['Right', 'Wrong'] },
    ]
    const out = carryOver(kept, decisionsData({ summary: 'A new version.', asks }), 2)
    expect(out.marks).toEqual({})
    expect(out.staged.values).toEqual({ 'a:old': 'Defer', 'a:plain': 'Wrong' })
  })

  it('drops_picks_whose_option_is_gone', () => {
    const v1 = options(q('db', 'Database', ['pg', 'my']), q('gone', 'Gone', ['a']))
    const v2 = options(q('db', 'Database', ['pg']))
    let s = fresh('options', v1, 1)
    s = pick(s, 'q:db', 'my')
    s = pick(s, 'q:gone', 'a')
    s = setNote(s, 'q:gone', 'orphan')
    const out = carryOver(s, v2, 2)
    expect(out.staged.values).toEqual({})
    expect(out.staged.notes).toEqual({})
    // A saved pick naming an option no version lists is dropped even when the item matches.
    const stray = { ...fresh('options', v2, 1), values: { 'q:db': 'nope' }, other: { 'q:missing': 'x' } }
    expect(carryOver(stray, v2, 2).staged.values).toEqual({})
    expect(carryOver(stray, v2, 2).staged.other).toEqual({})
    // So is a decision whose choice is no longer offered.
    const a1 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c', choices: ['Go', 'Stop'] }] })
    const a2 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c', choices: ['Go'] }] })
    expect(carryOver(pick(fresh('decisions', a1, 1), 'a:x', 'Stop'), a2, 2).staged.values).toEqual({})
    // With the ask unchanged (same fingerprint), only the offered check drops a choice it doesn't list.
    const strayChoice = { ...fresh('decisions', a2, 1), values: { 'a:x': 'Stop' } }
    expect(carryOver(strayChoice, a2, 2).marks).toEqual({})
    expect(carryOver(strayChoice, a2, 2).staged.values).toEqual({})
    expect(carryOver({ ...strayChoice, values: { 'a:x': 'Go' } }, a2, 2).staged.values).toEqual({ 'a:x': 'Go' })
  })

  it('clears_picks_on_changed_items', () => {
    const v1 = options(q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws']))
    // Same ids, reworded: the picks are cleared so you pick again against the new text.
    const v2 = options(q('db', 'Which database?', ['pg', 'my']), q('host', 'Where?', ['aws']))
    let s = fresh('options', v1, 1)
    s = pick(s, 'q:db', 'pg')
    s = pickOther(s, 'q:host')
    const out = carryOver(s, v2, 2)
    expect(out.staged.values).toEqual({})
    expect(out.staged.other).toEqual({})
    expect(out.marks).toEqual({ 'q:db': 'changed', 'q:host': 'changed' })

    const a1 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c' }] })
    const a2 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c, and more' }] })
    let d = pick(fresh('decisions', a1, 1), 'a:x', 'Approve')
    d = setNote(d, 'a:x', 'Keep my words')
    const asked = carryOver(d, a2, 2)
    expect(asked.staged.values).toEqual({})
    // Your own text stays: only picks are cleared.
    expect(asked.staged.notes).toEqual({ 'a:x': 'Keep my words' })

    // A plan verdict approves the whole plan: any changed, new or removed item clears it.
    const p1 = planData({ sections: [{ heading: 'One', body: 'a' }], questions: [] })
    const p2 = planData({ sections: [{ heading: 'One', body: 'b' }], questions: [] })
    const approved = setNote(setVerdict(fresh('plan', p1, 1), 'page', 'approve'), 'page', 'ok')
    expect(carryOver(approved, p2, 2).staged.verdicts).toEqual({})
    expect(carryOver(approved, p2, 2).staged.notes).toEqual({ page: 'ok' })
    // So does a change to the summary alone: an approval never covers text you haven't seen.
    const summaryOnly = carryOver(approved, planData({ summary: 'x', sections: [{ heading: 'One', body: 'a' }] }), 2)
    expect(summaryOnly.staged.verdicts).toEqual({})
    expect(summaryOnly.marks).toEqual({ 'p:summary': 'changed' })
    expect(summaryOnly.staged.notes).toEqual({ page: 'ok' })
    expect(carryOver(approved, planData({ sections: [] }), 2).staged.verdicts).toEqual({})
  })

  it('plan_header_change_clears_verdict', () => {
    const body = { summary: 'Why.', item: { name: 'PR 1', url: 'https://example.com/1' }, sections: [{ heading: 'One', body: 'a' }] }
    const approved = setVerdict(fresh('plan', planData(body), 1, 'The Plan'), 'page', 'approve')
    // The same header and body: the verdict stands.
    expect(carryOver(approved, planData(body), 2, 'The Plan').staged.verdicts).toEqual({ page: 'approve' })
    expect(carryOver(approved, planData(body), 2, 'The Plan').marks).toEqual({})
    // A new title or item is a change to what you approved.
    for (const [to, title] of [
      [planData(body), 'Another Plan'],
      [planData({ ...body, item: { name: 'PR 2', url: 'https://example.com/2' } }), 'The Plan'],
    ] as const) {
      const out = carryOver(approved, to, 2, title)
      expect(out.marks).toEqual({ 'p:summary': 'changed' })
      expect(out.staged.verdicts).toEqual({})
    }
    // Work saved before the header had a print: the header counts as changed, so the verdict is cleared.
    const { 'p:summary': _header, ...older } = approved.prints
    const before = carryOver({ ...approved, prints: older }, planData(body), 2, 'The Plan')
    expect(before.marks).toEqual({ 'p:summary': 'changed' })
    expect(before.staged.verdicts).toEqual({})
    // Other page types have no header print: no pick covers the whole page.
    const o1 = optionsData({ summary: 'One', questions: [q('db', 'Database', ['pg'])] })
    const o2 = optionsData({ summary: 'Two', questions: [q('db', 'Database', ['pg'])] })
    expect(carryOver(fresh('options', o1, 1, 'A'), o2, 2, 'B').marks).toEqual({})
  })

  it('draft_edit_carries_only_if_agent_text_unchanged', () => {
    const d1 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v1' }, { id: 'n', target: 'S', name: 'N', text: 'x' }] })
    // Another draft changed; this one's agent text didn't.
    const d2 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v1' }, { id: 'n', target: 'S', name: 'N', text: 'y' }] })
    let s = fresh('draft', d1, 1)
    s = setDraftText(s, 'd:pr', 'My edit', 'Agent v1')
    s = setVerdict(s, 'd:pr', 'approve')
    const out = carryOver(s, d2, 2)
    expect(out.staged.drafts).toEqual({ 'd:pr': { text: 'My edit', base: 'Agent v1' } })
    expect(out.staged.verdicts).toEqual({ 'd:pr': 'approve' })
    expect(out.earlierEdits).toEqual({})

    // Typed and then put back to the agent's text is no edit: nothing to carry or restore.
    const d3 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v2' }] })
    const undone = setDraftText(fresh('draft', d1, 1), 'd:pr', 'Agent v1', 'Agent v1')
    const back = carryOver(undone, d3, 2)
    expect(back.staged.drafts).toEqual({})
    expect(back.earlierEdits).toEqual({})
  })

  it('changed_draft_text_clears_verdict_even_unedited', () => {
    const d1 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v1' }] })
    const d2 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v2' }] })
    let s = setVerdict(fresh('draft', d1, 1), 'd:pr', 'approve')
    s = setNote(s, 'd:pr', 'note')
    const out = carryOver(s, d2, 2)
    expect(out.staged.verdicts).toEqual({})
    expect(out.marks).toEqual({ 'd:pr': 'changed' })
    expect(out.staged.drafts).toEqual({})
    expect(out.earlierEdits).toEqual({})
  })

  it('changed_draft_edit_goes_to_earlier_edits', () => {
    const d1 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v1' }] })
    const d2 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v2' }] })
    let s = setDraftText(fresh('draft', d1, 1), 'd:pr', 'My edit', 'Agent v1')
    s = setVerdict(s, 'd:pr', 'approve')
    const out = carryOver(s, d2, 2)
    expect(out.staged.drafts).toEqual({})
    expect(out.staged.verdicts).toEqual({})
    expect(out.earlierEdits).toEqual({ 'd:pr': [{ version: 1, text: 'My edit' }] })
    // A draft that is gone takes its edit with it.
    expect(carryOver(s, draftData({ drafts: [] }), 2).earlierEdits).toEqual({})
  })

  it('drops_edit_when_draft_becomes_non_editable', () => {
    const d1 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v1' }] })
    const d2 = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR', text: 'Agent v1', editable: false }] })
    const s = setDraftText(fresh('draft', d1, 1), 'd:pr', 'My edit', 'Agent v1')
    const out = carryOver(s, d2, 2)
    // Its agent text is unchanged, but it can no longer be edited: the edit can't be staged or restored.
    expect(out.staged.drafts).toEqual({})
    expect(out.earlierEdits).toEqual({})
  })

  it('carry_matches_items_by_id_not_words', () => {
    const v1 = options(q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws', 'gcp']))
    // Database again word for word under a new id, and Host's id kept with new words.
    const v2 = options(q('database', 'Database', ['pg', 'my']), q('host', 'Where to host?', ['aws', 'gcp']))
    let s = fresh('options', v1, 1)
    s = pick(s, 'q:db', 'my')
    s = pick(s, 'q:host', 'gcp')
    const out = carryOver(s, v2, 2)
    expect(out.staged.values).toEqual({})
    expect(out.marks).toEqual({ 'q:database': 'new', 'q:host': 'changed' })
    // The same id and the same content carry, whatever else moved.
    const v3 = options(q('host', 'Where to host?', ['aws', 'gcp']), q('database', 'Database', ['pg', 'my']))
    expect(carryOver(pick(out.staged, 'q:database', 'pg'), v3, 3).staged.values).toEqual({ 'q:database': 'pg' })
  })

  it('carry_over_keeps_created', () => {
    const v1 = options(q('db', 'Database', ['pg', 'my']))
    const v2 = options(q('db', 'Database', ['pg', 'my', 'lite']))
    // The page's creation time stays with the work, so a later version doesn't look like another page.
    expect(carryOver(fresh('options', v1, 1, undefined, 42), v2, 2).staged.created).toBe(42)
    expect(carryOver(fresh('options', v1, 1), v2, 2).staged.created).toBeUndefined()
  })

  it('carry_over_keeps_the_type', () => {
    const v1 = options(q('db', 'Database', ['pg', 'my']))
    expect(carryOver(pick(fresh('options', v1, 1), 'q:db', 'pg'), v1, 2).staged.type).toBe('options')
    // A plan with the same question: the type is the work's own, never read off the data.
    const plan = planData({ sections: [], questions: [q('db', 'Database', ['pg', 'my'])] })
    expect(carryOver(fresh('plan', plan, 1), plan, 2).staged.type).toBe('plan')
  })
})
