import { describe, expect, it } from 'vitest'
import { blocksData, decisionsData, draftData, optionsData, planData } from '../pages/defaults'
import { pick, pickOther, setDraftText, setNote, setOther, setVerdict } from '../pages/stage'
import { buildAnswer } from './payloads'
import { fresh } from './staged'
import type { Staged } from './types'

const q = (id: string, title: string, options: string[], extra: Record<string, unknown> = {}) => ({
  id,
  title,
  options: options.map((o) => ({ id: o, name: o.toUpperCase() })),
  ...extra,
})

const OPTIONS = optionsData({ questions: [q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws'], { optional: true })] })
const DECISIONS = decisionsData({
  asks: [
    { id: 'x', name: 'Delete X', change: 'c' },
    { id: 'y', name: 'Post Y', change: 'c', choices: ['Go', 'Stop'] },
  ],
})
const PLAN = planData({ sections: [{ heading: 'One', body: 'b', questions: ['gate'] }], questions: [q('gate', 'Gate', ['ing', 'app'])] })
const DRAFT = draftData({
  drafts: [
    { id: 'pr', target: 'PR', name: 'PR Text', text: 'Agent text', limit: 12 },
    { id: 'sl', target: 'Slack', name: 'Slack Text', text: 'Hi' },
  ],
  questions: [q('mode', 'Mode', ['ready', 'draft'])],
})

describe('answer payloads', () => {
  it('builds_options_payload', () => {
    let s = fresh('options', OPTIONS, 3)
    s = pick(s, 'q:db', 'my')
    s = setNote(s, 'page', '  Thanks  ')
    expect(buildAnswer('options', OPTIONS, s)).toEqual({ ok: true, payload: { answers: { db: 'my' }, note: 'Thanks' } })
    // An optional question may stay unanswered; a blank note is left out.
    s = setNote(s, 'page', '   ')
    expect(buildAnswer('options', OPTIONS, s)).toEqual({ ok: true, payload: { answers: { db: 'my' } } })
  })

  it('builds_decisions_payload', () => {
    let s = fresh('decisions', DECISIONS, 1)
    s = pick(s, 'a:x', 'Reject')
    s = setNote(s, 'a:x', 'Not yet')
    s = pick(s, 'a:y', 'Go')
    s = setNote(s, 'a:y', ' ')
    expect(buildAnswer('decisions', DECISIONS, s)).toEqual({
      ok: true,
      payload: { decisions: { x: { choice: 'Reject', note: 'Not yet' }, y: { choice: 'Go' } } },
    })
  })

  it('decision_holds_the_text_of_its_button', () => {
    const data = decisionsData({
      asks: [
        { id: 'x', name: 'Delete X', change: 'c', reason: 'r', ifRejected: 'It stays.' },
        { id: 'y', name: 'Post Y', change: 'c', choices: [{ name: 'Post It', effect: 'It shows.' }, { name: 'Ask Me Friday', effect: 'It waits.' }] },
      ],
    })
    const s = pick(pick(fresh('decisions', data, 1), 'a:x', 'Reject'), 'a:y', 'Ask Me Friday')
    expect(buildAnswer('decisions', data, s)).toEqual({
      ok: true,
      payload: { decisions: { x: { choice: 'Reject' }, y: { choice: 'Ask Me Friday' } } },
    })
    // Neither kind can be deferred, nor takes the other's buttons.
    for (const [key, name, choice] of [['a:x', 'Delete X', 'Defer'], ['a:y', 'Post Y', 'Approve']] as const) {
      expect(buildAnswer('decisions', data, pick(s, key, choice))).toEqual({ ok: false, problem: `Decide “${name}” first.` })
    }
  })

  it('builds_plan_payload', () => {
    let s = fresh('plan', PLAN, 2)
    s = pick(s, 'q:gate', 'app')
    s = setVerdict(s, 'page', 'approve')
    expect(buildAnswer('plan', PLAN, s)).toEqual({ ok: true, payload: { answers: { gate: 'app' }, verdict: 'approve' } })
    s = setVerdict(s, 'page', 'changes')
    s = setNote(s, 'page', 'Split step one')
    expect(buildAnswer('plan', PLAN, s)).toEqual({
      ok: true,
      payload: { answers: { gate: 'app' }, verdict: 'changes', note: 'Split step one' },
    })
  })

  it('builds_draft_payload', () => {
    let s = fresh('draft', DRAFT, 1)
    s = pick(s, 'q:mode', 'ready')
    s = setDraftText(s, 'd:pr', 'Edited', 'Agent text')
    s = setVerdict(s, 'd:pr', 'approve')
    s = setVerdict(s, 'd:sl', 'change')
    s = setNote(s, 'd:sl', ' Warmer ')
    expect(buildAnswer('draft', DRAFT, s)).toEqual({
      ok: true,
      payload: {
        answers: { mode: 'ready' },
        drafts: {
          pr: { verdict: 'approve', edited: true, text: 'Edited' },
          sl: { verdict: 'change', edited: false, note: 'Warmer' },
        },
      },
    })
    // Typed back to exactly the agent's text: not edited, and no text sent.
    s = setDraftText(s, 'd:pr', 'Agent text', 'Agent text')
    const back = buildAnswer('draft', DRAFT, s)
    expect(back.ok && (back.payload as { drafts: Record<string, unknown> }).drafts.pr).toEqual({ verdict: 'approve', edited: false })
    // A note staged under Change and then left for Skip is not sent.
    s = setVerdict(s, 'd:sl', 'skip')
    const skipped = buildAnswer('draft', DRAFT, s)
    expect(skipped.ok && (skipped.payload as { drafts: Record<string, unknown> }).drafts.sl).toEqual({ verdict: 'skip', edited: false })
  })

  it('omits_note_when_allow_note_false', () => {
    const noNote = optionsData({ questions: [q('db', 'Database', ['pg'])], allowNote: false })
    let s = pick(fresh('options', noNote, 1), 'q:db', 'pg')
    s = setNote(s, 'page', 'left over')
    expect(buildAnswer('options', noNote, s)).toEqual({ ok: true, payload: { answers: { db: 'pg' } } })
  })

  it('requires_other_text', () => {
    let s = pickOther(fresh('options', OPTIONS, 1), 'q:db')
    expect(buildAnswer('options', OPTIONS, s)).toEqual({ ok: false, problem: 'Say what you want for “Database”.' })
    s = setOther(s, 'q:db', '   ')
    expect(buildAnswer('options', OPTIONS, s).ok).toBe(false)
    // An optional question with Other picked still needs its text.
    s = pickOther(pick(fresh('options', OPTIONS, 1), 'q:db', 'pg'), 'q:host')
    expect(buildAnswer('options', OPTIONS, s)).toEqual({ ok: false, problem: 'Say what you want for “Host”.' })
    // And an unanswered required question is named.
    expect(buildAnswer('options', OPTIONS, fresh('options', OPTIONS, 1))).toEqual({ ok: false, problem: 'Answer “Database” first.' })
  })

  it('other_answer_goes_only_in_other', () => {
    const s = setOther(fresh('options', OPTIONS, 1), 'q:db', '  SQLite  ')
    expect(buildAnswer('options', OPTIONS, s)).toEqual({ ok: true, payload: { answers: {}, other: { db: 'SQLite' } } })
    // On a plan too.
    const p = setVerdict(setOther(fresh('plan', PLAN, 1), 'q:gate', 'Both'), 'page', 'approve')
    expect(buildAnswer('plan', PLAN, p)).toEqual({ ok: true, payload: { answers: {}, other: { gate: 'Both' }, verdict: 'approve' } })
  })

  it('requires_note_on_request_changes', () => {
    let s = pick(fresh('plan', PLAN, 1), 'q:gate', 'ing')
    expect(buildAnswer('plan', PLAN, s)).toEqual({ ok: false, problem: 'Choose Approve Plan or Request Changes.' })
    s = setVerdict(s, 'page', 'changes')
    expect(buildAnswer('plan', PLAN, s)).toEqual({ ok: false, problem: 'Say what should change.' })
    s = setNote(s, 'page', '  ')
    expect(buildAnswer('plan', PLAN, s).ok).toBe(false)
  })

  it('requires_note_on_draft_change', () => {
    let s = pick(fresh('draft', DRAFT, 1), 'q:mode', 'ready')
    s = setVerdict(s, 'd:pr', 'skip')
    expect(buildAnswer('draft', DRAFT, s)).toEqual({ ok: false, problem: 'Approve, change or skip “Slack Text” first.' })
    s = setVerdict(s, 'd:sl', 'change')
    expect(buildAnswer('draft', DRAFT, s)).toEqual({ ok: false, problem: 'Say what should change in “Slack Text”.' })
  })

  it('refuses_approve_over_limit', () => {
    let s = pick(fresh('draft', DRAFT, 1), 'q:mode', 'ready')
    s = setVerdict(s, 'd:sl', 'skip')
    // 13 UTF-16 code units against a limit of 12 (the emoji counts as two, as the kit counts).
    s = setDraftText(s, 'd:pr', 'Eleven ch! 😀', 'Agent text')
    s = setVerdict(s, 'd:pr', 'approve')
    expect(buildAnswer('draft', DRAFT, s)).toEqual({ ok: false, problem: '“PR Text” is over its 12-character limit.' })
    // Skipping or asking for a change is fine over the limit.
    expect(buildAnswer('draft', DRAFT, setVerdict(s, 'd:pr', 'skip')).ok).toBe(true)
    expect(buildAnswer('draft', DRAFT, setDraftText(s, 'd:pr', 'Twelve chars', 'Agent text')).ok).toBe(true)
  })

  it('allow_partial_needs_one_decision', () => {
    expect(buildAnswer('decisions', DECISIONS, pick(fresh('decisions', DECISIONS, 1), 'a:x', 'Defer'))).toEqual({
      ok: false,
      problem: 'Decide “Post Y” first.',
    })
    const partial = decisionsData({ ...DECISIONS, allowPartial: true })
    expect(buildAnswer('decisions', partial, fresh('decisions', partial, 1))).toEqual({ ok: false, problem: 'Decide at least one first.' })
    expect(buildAnswer('decisions', partial, pick(fresh('decisions', partial, 1), 'a:x', 'Defer'))).toEqual({
      ok: true,
      payload: { decisions: { x: { choice: 'Defer' } } },
    })
  })

  it('refuses_answer_over_32_kib', () => {
    const s = setOther(fresh('options', OPTIONS, 1), 'q:db', 'x'.repeat(33 * 1024))
    expect(buildAnswer('options', OPTIONS, s)).toEqual({ ok: false, problem: 'Your answer is over the 32 KiB limit.' })
  })

  it('ignores_edit_on_non_editable_draft', () => {
    const fixed = draftData({ drafts: [{ id: 'pr', target: 'PR', name: 'PR Text', text: 'Agent text', editable: false, limit: 12 }] })
    // An edit staged before the agent made the draft fixed: the agent text is what you approve.
    let s = setDraftText(fresh('draft', fixed, 1), 'd:pr', 'An edit that is far too long', 'Agent text')
    s = setVerdict(s, 'd:pr', 'approve')
    expect(buildAnswer('draft', fixed, s)).toEqual({
      ok: true,
      payload: { drafts: { pr: { verdict: 'approve', edited: false } } },
    })
  })

  it('builds_block_answer_with_visible_values_only', () => {
    const opts = [
      { id: 'a', name: 'Run A' },
      { id: 'b', name: 'Run B' },
    ]
    const BLOCKS = blocksData({
      blocks: [
        { type: 'text', body: 'Pick.' },
        { type: 'choice', id: 'keep', label: 'Keep', options: opts, other: true },
        { type: 'toggle', id: 'more', label: 'More?', default: false },
        { type: 'number', id: 'epochs', label: 'Epochs', min: 1, max: 50, default: 10, showIf: { input: 'more', equals: true } },
        { type: 'field', id: 'why', label: 'Why', optional: true },
        { type: 'multi', id: 'tags', label: 'Tags', options: opts, optional: true },
        { type: 'number', id: 'budget', label: 'Budget', default: 5, optional: true },
        {
          type: 'rows',
          id: 'rows',
          label: 'Rows',
          columns: ['Step'],
          rows: [
            { id: 's1', cells: [1] },
            { id: 's2', cells: [2] },
          ],
          choices: ['Keep', 'Drop'],
          note: true,
          optional: true,
        },
      ],
    })
    const with_ = (inputs: Staged['inputs'], other: Record<string, string> = {}, note?: string): Staged => ({
      ...fresh('blocks', BLOCKS, 2),
      inputs,
      other,
      notes: note === undefined ? {} : { page: note },
    })

    // Hidden values and hidden defaults left out; visible defaults sent; blank left out.
    let s = with_({ 'i:keep': 'a', 'i:epochs': 30, 'i:why': '', 'i:tags': [] })
    expect(buildAnswer('blocks', BLOCKS, s)).toEqual({ ok: true, payload: { values: { keep: 'a', more: false, budget: 5 } } })

    // Revealed: the staged value is sent; a cleared optional default (null) is left out.
    s = with_({ 'i:keep': 'a', 'i:more': true, 'i:epochs': 30, 'i:budget': null, 'i:tags': ['b'] }, {}, '  Thanks  ')
    expect(buildAnswer('blocks', BLOCKS, s)).toEqual({
      ok: true,
      payload: { values: { keep: 'a', more: true, epochs: 30, tags: ['b'] }, note: 'Thanks' },
    })

    // A revealed default is sent as if you set it.
    s = with_({ 'i:keep': 'b', 'i:more': true })
    expect(buildAnswer('blocks', BLOCKS, s)).toEqual({ ok: true, payload: { values: { keep: 'b', more: true, epochs: 10, budget: 5 } } })

    // Other text goes in `other`, trimmed, never beside a value; row notes trimmed, blank ones left out.
    s = with_(
      { 'i:keep': 'a', 'i:rows': { s1: { choice: 'Keep', note: ' because ' }, s2: { choice: 'Drop', note: ' ' } } },
      { 'i:keep': '  Run C  ' },
    )
    expect(buildAnswer('blocks', BLOCKS, s)).toEqual({
      ok: true,
      payload: {
        values: { more: false, budget: 5, rows: { s1: { choice: 'Keep', note: 'because' }, s2: { choice: 'Drop' } } },
        other: { keep: 'Run C' },
      },
    })

    // The note only with allowNote.
    const noNote = blocksData({ ...BLOCKS, allowNote: false })
    expect(buildAnswer('blocks', noNote, with_({ 'i:keep': 'a' }, {}, 'left over'))).toEqual({
      ok: true,
      payload: { values: { keep: 'a', more: false, budget: 5 } },
    })

    // Other text staged on a choice that offers no Other is ignored: the option is sent, no `other`.
    const noOther = blocksData({ blocks: [{ type: 'choice', id: 'k', label: 'K', options: opts }] })
    expect(buildAnswer('blocks', noOther, { ...fresh('blocks', noOther, 1), inputs: { 'i:k': 'a' }, other: { 'i:k': 'x' } })).toEqual({
      ok: true,
      payload: { values: { k: 'a' } },
    })

    // A problem names the first input by its label, and nothing is built.
    expect(buildAnswer('blocks', BLOCKS, with_({}))).toEqual({ ok: false, problem: '“Keep”: Pick one, or say what you want.' })
    expect(buildAnswer('blocks', BLOCKS, with_({ 'i:keep': 'a', 'i:more': true, 'i:epochs': 60 }))).toEqual({
      ok: false,
      problem: '“Epochs”: Use a number from 1 to 50.',
    })
  })
})
