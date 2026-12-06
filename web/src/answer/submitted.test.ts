import { describe, expect, it } from 'vitest'
import { decisionsData, draftData, optionsData, planData, questionState } from '../pages/defaults'
import { pick, pickOther, setDraftText, setNote, setOther, setVerdict } from '../pages/stage'
import type { AnswerView } from '../types'
import { buildAnswer } from './payloads'
import { fresh } from './staged'
import { answerLines, earlierAnswer, isLocked, prefill, readAnswer, sameAsAnswer, yourAnswer } from './submitted'
import type { PageData, Staged } from './types'

const q = (id: string, title: string, options: string[], extra: Record<string, unknown> = {}) => ({
  id,
  title,
  options: options.map((o) => ({ id: o, name: o.toUpperCase() })),
  ...extra,
})

const OPTIONS = optionsData({
  questions: [
    q('db', 'Database', ['pg', 'my'], { other: false }),
    q('host', 'Host', ['aws']),
    q('cache', 'Cache', ['redis'], { optional: true }),
  ],
})
const DECISIONS = decisionsData({
  allowPartial: true,
  asks: [
    { id: 'x', name: 'Delete X', change: 'c' },
    { id: 'y', name: 'Post Y', change: 'c', choices: ['Go', 'Stop'] },
  ],
})
const PLAN = planData({
  sections: [{ heading: 'One', body: 'b', questions: ['gate'] }],
  questions: [q('gate', 'Gate', ['ing', 'app'])],
})
const DRAFT = draftData({
  drafts: [
    { id: 'pr', target: 'PR', name: 'PR Text', text: 'Agent text' },
    { id: 'sl', target: 'Slack', name: 'Slack Text', text: 'Hi' },
    { id: 'fx', target: 'Mail', name: 'Fixed', text: 'Fixed text', editable: false },
  ],
  questions: [q('mode', 'Mode', ['ready', 'draft'])],
})

/** The payload `s` builds, failing the test if it doesn't build. */
function payloadOf(type: Parameters<typeof buildAnswer>[0], data: PageData, s: Staged): unknown {
  const built = buildAnswer(type, data, s)
  if (!built.ok) throw new Error(built.problem)
  return built.payload
}

const answer = (id: string, fields: Partial<AnswerView> = {}): AnswerView => ({
  id,
  page: 'p1',
  client_id: `c-${id}`,
  version: 1,
  kind: 'answer',
  data: {},
  anchor: null,
  made_ms: 1,
  made_by_person: true,
  status: 'held',
  taken_ms: null,
  set_aside_ms: null,
  set_aside_reason: null,
  ...fields,
})

describe('your answer', () => {
  it('your_answer_ignores_agents_messages_and_other_versions', () => {
    const answers = [
      answer('old', { made_ms: 10 }),
      answer('mine', { made_ms: 20, status: 'set_aside' }),
      answer('agent', { made_ms: 30, made_by_person: false }),
      answer('message', { made_ms: 40, kind: 'message' }),
      answer('comment', { made_ms: 50, kind: 'comment' }),
      answer('next', { made_ms: 60, version: 2 }),
    ]
    // The latest person-made answer to the version, whatever its status.
    expect(yourAnswer(answers, 1)?.id).toBe('mine')
    expect(yourAnswer(answers, 2)?.id).toBe('next')
    expect(yourAnswer(answers, 3)).toBeUndefined()
    expect(yourAnswer([answer('agent', { made_by_person: false })], 1)).toBeUndefined()
    // By time made, not by list order.
    expect(yourAnswer([answer('late', { made_ms: 9 }), answer('early', { made_ms: 5 })], 1)?.id).toBe('late')
  })

  it('earlier_answer_takes_the_latest_earlier_version', () => {
    const answers = [
      answer('v1', { version: 1, made_ms: 10 }),
      answer('v2', { version: 2, made_ms: 20, status: 'taken' }),
      answer('v2-agent', { version: 2, made_ms: 25, made_by_person: false }),
      answer('v2-message', { version: 2, made_ms: 26, kind: 'message' }),
      answer('v3', { version: 3, made_ms: 30 }),
    ]
    expect(earlierAnswer(answers, 3)?.id).toBe('v2')
    // Never the version shown or a later one.
    expect(earlierAnswer(answers, 2)?.id).toBe('v1')
    expect(earlierAnswer(answers, 1)).toBeUndefined()
    expect(earlierAnswer(answers, 9)?.id).toBe('v3')
    // The latest by time made, whatever its status: a set-aside answer still says what you chose.
    const aside = [answer('v1', { version: 1, made_ms: 50, status: 'set_aside' }), answer('v2', { version: 2, made_ms: 40 })]
    expect(earlierAnswer(aside, 3)?.id).toBe('v1')
  })

  it('lock_ends_on_result_close_set_aside_or_changing', () => {
    const held = answer('a')
    const open = { answer: held, changing: false, closed: false, state: questionState({}) }
    expect(isLocked(open)).toBe(true)
    expect(isLocked({ ...open, answer: answer('a', { status: 'claimed' }) })).toBe(true)
    expect(isLocked({ ...open, answer: answer('a', { status: 'taken' }) })).toBe(true)
    // A status alone is no reply.
    expect(isLocked({ ...open, state: questionState({ status: 'Working on it' }) })).toBe(true)

    expect(isLocked({ ...open, answer: undefined })).toBe(false)
    expect(isLocked({ ...open, answer: answer('a', { status: 'set_aside' }) })).toBe(false)
    expect(isLocked({ ...open, changing: true })).toBe(false)
    expect(isLocked({ ...open, closed: true })).toBe(false)
    expect(isLocked({ ...open, state: questionState({ result: { heading: 'Done' } }) })).toBe(false)
  })
})

describe('reading an answer back', () => {
  it('read_answer_round_trips_every_type', () => {
    const cases: [Parameters<typeof buildAnswer>[0], PageData, Staged][] = [
      ['options', OPTIONS, setNote(setOther(pick(fresh(OPTIONS, 2), 'q:db', 'my'), 'q:host', ' eu '), 'page', 'Thanks')],
      // A partial decision with a note on one ask.
      ['decisions', DECISIONS, setNote(pick(fresh(DECISIONS, 2), 'a:y', 'Stop'), 'a:y', 'Not yet')],
      ['plan', PLAN, setNote(setVerdict(setOther(fresh(PLAN, 2), 'q:gate', 'Both'), 'page', 'changes'), 'page', 'Split it')],
      ['plan', PLAN, setVerdict(pick(fresh(PLAN, 2), 'q:gate', 'app'), 'page', 'approve')],
      [
        'draft',
        DRAFT,
        [
          (s: Staged) => setDraftText(s, 'd:pr', 'My edit', 'Agent text'),
          (s: Staged) => setVerdict(s, 'd:pr', 'approve'),
          (s: Staged) => setVerdict(s, 'd:sl', 'change'),
          (s: Staged) => setNote(s, 'd:sl', 'Shorter'),
          (s: Staged) => setVerdict(s, 'd:fx', 'skip'),
          (s: Staged) => pickOther(s, 'q:mode'),
          (s: Staged) => setOther(s, 'q:mode', 'Later'),
        ].reduce((s, f) => f(s), fresh(DRAFT, 2)),
      ],
    ]
    for (const [type, data, staged] of cases) {
      const sent = payloadOf(type, data, staged)
      const back = readAnswer(type, data, sent, 2, 'Title', 7)
      expect(back, type).toBeDefined()
      expect(payloadOf(type, data, back!), type).toEqual(sent)
      // Form state for the version answered, of the page it was made on.
      expect(back!.version).toBe(2)
      expect(back!.created).toBe(7)
      expect(back!.prints).toEqual(fresh(data, 2, 'Title').prints)
    }

    // What the form shows: the picks, Other text and notes as sent.
    const options = readAnswer('options', OPTIONS, { answers: { db: 'my' }, other: { host: 'eu' }, note: 'Hi' }, 1)!
    expect([options.values, options.other, options.notes]).toEqual([{ 'q:db': 'my' }, { 'q:host': 'eu' }, { page: 'Hi' }])
    const decided = readAnswer('decisions', DECISIONS, { decisions: { y: { choice: 'Go', note: 'Now' } } }, 1)!
    expect([decided.values, decided.notes]).toEqual([{ 'a:y': 'Go' }, { 'a:y': 'Now' }])
    const planned = readAnswer('plan', PLAN, { answers: { gate: 'ing' }, verdict: 'approve' }, 1)!
    expect([planned.values, planned.verdicts, planned.notes]).toEqual([{ 'q:gate': 'ing' }, { page: 'approve' }, {}])
    // An edited draft starts from the agent's text of the version answered.
    const drafted = readAnswer('draft', DRAFT, { drafts: { pr: { verdict: 'approve', edited: true, text: 'Mine' } } }, 1)!
    expect(drafted.drafts).toEqual({ 'd:pr': { text: 'Mine', base: 'Agent text' } })
    expect(drafted.verdicts).toEqual({ 'd:pr': 'approve' })
    expect(drafted.created).toBeUndefined()
    // A page note on a page that takes none has no box to show it in.
    const noNote = optionsData({ allowNote: false, questions: [q('db', 'Database', ['pg'])] })
    expect(readAnswer('options', noNote, { answers: { db: 'pg' }, note: 'Hi' }, 1)!.notes).toEqual({})
  })

  it('read_answer_ignores_unreadable_data', () => {
    // Not an answer of the type: nothing to show.
    const notOptions = [null, 'text', 3, [], { text: 'A message' }, { answers: 'db' }, { answers: { db: 1 } }, { answers: {}, note: 4 }]
    for (const raw of notOptions) {
      expect(readAnswer('options', OPTIONS, raw, 1), JSON.stringify(raw)).toBeUndefined()
    }
    expect(readAnswer('options', OPTIONS, { answers: {}, other: { host: true } }, 1)).toBeUndefined()
    const notDecisions = [
      {},
      { decisions: [] },
      { decisions: { x: 'Approve' } },
      { decisions: { x: { note: 'n' } } },
      { decisions: { x: { choice: 'Approve', note: 1 } } },
    ]
    for (const raw of notDecisions) {
      expect(readAnswer('decisions', DECISIONS, raw, 1), JSON.stringify(raw)).toBeUndefined()
    }
    for (const raw of [{ answers: {} }, { answers: {}, verdict: 'maybe' }, { verdict: 'approve' }]) {
      expect(readAnswer('plan', PLAN, raw, 1), JSON.stringify(raw)).toBeUndefined()
    }
    const notDrafts = [
      {},
      { drafts: { pr: { verdict: 'ship' } } },
      { drafts: { pr: { verdict: 'approve', text: 3 } } },
      { drafts: { pr: { verdict: 'approve', edited: 'yes' } } },
      { answers: 'x', drafts: {} },
    ]
    for (const raw of notDrafts) {
      expect(readAnswer('draft', DRAFT, raw, 1), JSON.stringify(raw)).toBeUndefined()
    }
    // A page that takes no answer has none to read.
    expect(readAnswer('report', OPTIONS, { answers: {} }, 1)).toBeUndefined()

    // Items and picks this version doesn't offer (here Other on a question without it) are left off
    // the form; the rest still reads.
    const strayPicks = { answers: { db: 'lite', gone: 'a', host: 'aws' }, other: { db: 'x', gone: 'y' } }
    const stray = readAnswer('options', OPTIONS, strayPicks, 1)!
    expect([stray.values, stray.other]).toEqual([{ 'q:host': 'aws' }, {}])
    const strayAsks = { decisions: { y: { choice: 'Approve' }, z: { choice: 'Go', note: 'n' } } }
    const strayAsk = readAnswer('decisions', DECISIONS, strayAsks, 1)!
    expect([strayAsk.values, strayAsk.notes]).toEqual([{}, {}])
    // An edit of a draft that can't be edited, or that is the agent's text, is no edit.
    const noEdits = {
      drafts: { fx: { verdict: 'approve', edited: true, text: 'x' }, sl: { verdict: 'approve', edited: false, text: 'Hi' } },
    }
    const fixed = readAnswer('draft', DRAFT, noEdits, 1)!
    expect(fixed.drafts).toEqual({})
    expect(fixed.verdicts).toEqual({ 'd:fx': 'approve', 'd:sl': 'approve' })
    // Text the payload doesn't mark as edited is no edit either.
    const unmarked = { drafts: { pr: { verdict: 'approve', text: 'Mine' }, sl: { verdict: 'approve', edited: false, text: 'Hey' } } }
    expect(readAnswer('draft', DRAFT, unmarked, 1)!.drafts).toEqual({})
  })
})

describe('starting a new version from your answer', () => {
  it('prefill_carries_only_compatible_items', () => {
    // Options: an unchanged pick and the page note carry; a question whose options changed doesn't.
    const o1 = optionsData({ questions: [q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws', 'gcp']), q('ci', 'CI', ['gh', 'gl'])] })
    const o2 = optionsData({ questions: [q('db', 'Database', ['pg', 'my']), q('host', 'Host', ['aws', 'gcp', 'az']), q('ci', 'CI', ['gh'])] })
    const sent = { answers: { db: 'my', host: 'gcp', ci: 'gl' }, note: 'Thanks' }
    const out = prefill('options', o1, { version: 1, data: sent }, o2, 3, 'Title', 7)!
    expect(out.staged.values).toEqual({ 'q:db': 'my' })
    expect(out.staged.notes).toEqual({ page: 'Thanks' })
    expect(out.marks).toEqual({ 'q:host': 'changed', 'q:ci': 'changed' })
    // The work is on the version shown, of the same page, with that version's prints.
    expect([out.staged.version, out.staged.created]).toEqual([3, 7])
    expect(out.staged.prints).toEqual(fresh(o2, 3, 'Title').prints)
    // A removed option leaves its question changed, so nothing carries, and the page note goes with the picks.
    const none = prefill('options', o1, { version: 1, data: { answers: { host: 'gcp', ci: 'gl' }, note: 'Thanks' } }, o2, 2)!
    expect(none.staged.values).toEqual({})
    expect(none.staged.notes).toEqual({})
    expect(none.marks).toEqual({ 'q:host': 'changed', 'q:ci': 'changed' })

    // Decisions: a note stays only with its unchanged ask.
    const d1 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c' }, { id: 'y', name: 'Y', change: 'c' }] })
    const d2 = decisionsData({ asks: [{ id: 'x', name: 'X', change: 'c' }, { id: 'y', name: 'Y', change: 'c, and more' }] })
    const decided = { decisions: { x: { choice: 'Reject', note: 'Not now' }, y: { choice: 'Defer', note: 'Later' } } }
    const asks = prefill('decisions', d1, { version: 1, data: decided }, d2, 2)!
    expect(asks.staged.values).toEqual({ 'a:x': 'Reject' })
    expect(asks.staged.notes).toEqual({ 'a:x': 'Not now' })

    // Plan: a changed section clears the verdict; an unchanged question's pick carries, and the page note with it.
    const p1 = planData({ sections: [{ heading: 'One', body: 'a' }], questions: [q('gate', 'Gate', ['ing', 'app'])] })
    const p2 = planData({ sections: [{ heading: 'One', body: 'b' }], questions: [q('gate', 'Gate', ['ing', 'app'])] })
    const reviewed = { answers: { gate: 'app' }, verdict: 'changes', note: 'Split it' }
    const plan = prefill('plan', p1, { version: 1, data: reviewed }, p2, 2, 'Plan')!
    expect(plan.staged.verdicts).toEqual({})
    expect(plan.staged.values).toEqual({ 'q:gate': 'app' })
    expect(plan.staged.notes).toEqual({ page: 'Split it' })
    expect(plan.marks).toEqual({ 's:0': 'changed' })
    // The same plan: the verdict carries too.
    expect(prefill('plan', p1, { version: 1, data: reviewed }, p1, 2, 'Plan')!.staged.verdicts).toEqual({ page: 'changes' })

    // Draft: changed agent text clears its verdict and note, and your edit is offered back; an unchanged draft carries.
    const r1 = draftData({
      drafts: [
        { id: 'pr', target: 'PR', name: 'PR', text: 'Agent v1' },
        { id: 'sl', target: 'Slack', name: 'Slack', text: 'Hi' },
      ],
    })
    const r2 = draftData({
      drafts: [
        { id: 'pr', target: 'PR', name: 'PR', text: 'Agent v2' },
        { id: 'sl', target: 'Slack', name: 'Slack', text: 'Hi' },
      ],
    })
    const drafts = {
      drafts: {
        pr: { verdict: 'change', edited: true, text: 'My edit', note: 'Tighter' },
        sl: { verdict: 'change', edited: false, note: 'Warmer' },
      },
    }
    const draft = prefill('draft', r1, { version: 1, data: drafts }, r2, 2)!
    expect(draft.staged.verdicts).toEqual({ 'd:sl': 'change' })
    expect(draft.staged.notes).toEqual({ 'd:sl': 'Warmer' })
    expect(draft.staged.drafts).toEqual({})
    expect(draft.earlierEdits).toEqual({ 'd:pr': 'My edit' })
    // The same agent text: the edit carries as staged work.
    const same = prefill('draft', r1, { version: 1, data: drafts }, r1, 2)!
    expect(same.staged.drafts).toEqual({ 'd:pr': { text: 'My edit', base: 'Agent v1' } })
  })

  it('prefill_of_unreadable_answer_is_undefined', () => {
    const o1 = optionsData({ questions: [q('db', 'Database', ['pg'])] })
    expect(prefill('options', o1, { version: 1, data: { text: 'A message' } }, o1, 2)).toBeUndefined()
    expect(prefill('options', o1, { version: 1, data: null }, o1, 2)).toBeUndefined()
    expect(prefill('checks', o1, { version: 1, data: { answers: {} } }, o1, 2)).toBeUndefined()
  })
})

describe('comparing and summarising an answer', () => {
  it('same_as_answer_compares_payloads', () => {
    const staged = setNote(pick(pick(fresh(OPTIONS, 1), 'q:db', 'my'), 'q:host', 'aws'), 'page', 'Thanks')
    const sent = payloadOf('options', OPTIONS, staged)
    expect(sameAsAnswer('options', OPTIONS, staged, sent)).toBe(true)
    // Key order and a stored copy's round trip through JSON make no difference.
    expect(sameAsAnswer('options', OPTIONS, staged, { note: 'Thanks', answers: { host: 'aws', db: 'my' } })).toBe(true)
    expect(sameAsAnswer('options', OPTIONS, staged, JSON.parse(JSON.stringify(sent)))).toBe(true)
    // What the payload trims or leaves out is no change: blank space round a note, an unsent note box.
    expect(sameAsAnswer('options', OPTIONS, setNote(staged, 'page', ' Thanks  '), sent)).toBe(true)
    // Any change to what would be sent is.
    expect(sameAsAnswer('options', OPTIONS, pick(staged, 'q:db', 'pg'), sent)).toBe(false)
    expect(sameAsAnswer('options', OPTIONS, setNote(staged, 'page', 'Thank you'), sent)).toBe(false)
    expect(sameAsAnswer('options', OPTIONS, pickOther(staged, 'q:cache'), sent)).toBe(false)
    // Work that can't be sent never equals an answer.
    expect(sameAsAnswer('options', OPTIONS, fresh(OPTIONS, 1), { answers: {} })).toBe(false)
    // Read back, an answer equals itself, for every type.
    const plan = setVerdict(pick(fresh(PLAN, 1), 'q:gate', 'app'), 'page', 'approve')
    const planSent = payloadOf('plan', PLAN, plan)
    expect(sameAsAnswer('plan', PLAN, readAnswer('plan', PLAN, planSent, 1)!, planSent)).toBe(true)
    expect(sameAsAnswer('plan', PLAN, setVerdict(plan, 'page', 'changes'), planSent)).toBe(false)
  })

  it('answer_lines_name_items_and_cut_long_text', () => {
    // Options: question and option names from the version shown, Other text, then the note.
    expect(answerLines('options', OPTIONS, { answers: { db: 'my' }, other: { host: 'eu' }, note: 'Thanks' })).toEqual([
      'Database: MY',
      'Host: Other, "eu"',
      'Note: Thanks',
    ])
    // An item or option the version shown doesn't have is named by its id, after the ones it has.
    expect(answerLines('options', OPTIONS, { answers: { gone: 'a', cache: 'lite', db: 'pg' } })).toEqual([
      'Database: PG',
      'Cache: lite',
      'gone: a',
    ])
    // Decisions, with a note when there is one.
    const decided = { decisions: { y: { choice: 'Go', note: 'Now' }, x: { choice: 'Reject' } } }
    expect(answerLines('decisions', DECISIONS, decided)).toEqual(['Delete X: Reject', 'Post Y: Go · Now'])
    // Plan: questions, the verdict, then the note.
    expect(answerLines('plan', PLAN, { answers: { gate: 'app' }, verdict: 'approve' })).toEqual(['Gate: APP', 'Verdict: Approve Plan'])
    expect(answerLines('plan', PLAN, { answers: {}, other: { gate: 'Both' }, verdict: 'changes', note: 'Split it' })).toEqual([
      'Gate: Other, "Both"',
      'Verdict: Request Changes',
      'Note: Split it',
    ])
    // Draft: questions, then each draft's verdict.
    const reviewed = {
      answers: { mode: 'ready' },
      drafts: {
        pr: { verdict: 'approve', edited: true, text: 'Mine' },
        sl: { verdict: 'change', edited: false, note: 'Shorter' },
        fx: { verdict: 'skip', edited: false },
        old: { verdict: 'approve', edited: false },
      },
    }
    expect(answerLines('draft', DRAFT, reviewed)).toEqual([
      'Mode: READY',
      'PR Text: Approve, edited',
      'Slack Text: Change · Shorter',
      'Fixed: Skip',
      'old: Approve',
    ])

    // Each line is cut to 200 characters as seen, with an ellipsis, never splitting a character.
    const long = 'é'.repeat(100) + '😀'.repeat(150)
    const [cut] = answerLines('options', OPTIONS, { answers: {}, note: long })
    expect(Array.from(cut!)).toHaveLength(200)
    expect(cut!.endsWith('😀…')).toBe(true)
    expect(answerLines('options', OPTIONS, { answers: {}, note: 'x'.repeat(194) })[0]).toHaveLength(200)
    // A character made of several code points counts once and is never split at the cut.
    const family = '👨‍👩‍👧'
    const [whole] = answerLines('options', OPTIONS, { answers: {}, note: 'x'.repeat(192) + family + 'tail' })
    expect(whole).toBe(`Note: ${'x'.repeat(192)}${family}…`)
    // A note or Other text written over several lines reads as one line, so each item keeps its own line.
    const multi = { answers: {}, other: { host: 'eu\n  west' }, note: 'First line  \n\n  second\r\nthird' }
    expect(answerLines('options', OPTIONS, multi)).toEqual(['Host: Other, "eu west"', 'Note: First line second third'])
    // Text stays as written: never read as markup.
    expect(answerLines('options', OPTIONS, { answers: {}, other: { host: '<b>*hi*</b>' } })).toEqual(['Host: Other, "<b>*hi*</b>"'])

    // With no version data to name them from, items are named by their ids.
    expect(answerLines('options', undefined, { answers: { db: 'my' }, other: { host: 'eu' }, note: 'Thanks' })).toEqual([
      'db: my',
      'host: Other, "eu"',
      'Note: Thanks',
    ])
    expect(answerLines('decisions', undefined, decided)).toEqual(['y: Go · Now', 'x: Reject'])
    expect(answerLines('draft', undefined, { drafts: { pr: { verdict: 'skip' } } })).toEqual(['pr: Skip'])
    // Data that isn't an answer of the type has no lines.
    expect(answerLines('options', OPTIONS, { text: 'A message' })).toEqual([])
    expect(answerLines('report', OPTIONS, { answers: {} })).toEqual([])
  })
})
