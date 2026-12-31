import { describe, expect, it } from 'vitest'
import { commentThreads } from '../comment/threads'
import type { AnswerView, ReplyView } from '../types'
import type { OutItem } from './outbox'
import { type Notes, inViewEntry, joinAgain, markSeen, nextThread, pillOf, pillThreads, readReplies, settle, sightOf, waitingThreads } from './replyNotes'

const reply = (id: string, thread: string, made_ms: number): ReplyView => ({ id, to: thread, thread, text: id, made_ms })

/** In view: the replies named. Not in view: every other one. */
const inViewOnly =
  (...ids: string[]) =>
  (id: string) =>
    ids.includes(id)

describe('reply notes', () => {
  it('new_replies_out_of_view_raise_the_pill', () => {
    // The first read: everything already there is known, and nothing waits.
    const first = [reply('r1', 't1', 1), reply('r2', 't2', 2)]
    let notes = settle(readReplies(undefined, first), inViewOnly())
    expect(waitingThreads(notes)).toEqual([])
    expect(nextThread(notes)).toBeUndefined()

    // A new reply in a thread out of view: the pill, for one thread.
    const second = [...first, reply('r3', 't1', 3)]
    notes = settle(readReplies(notes, second), inViewOnly())
    expect(waitingThreads(notes)).toEqual(['t1'])

    // New replies in two more threads, one of them in view: two threads, oldest first.
    const third = [...second, reply('r4', 't3', 4), reply('r5', 't4', 5)]
    notes = settle(readReplies(notes, third), inViewOnly('r5'))
    expect(waitingThreads(notes)).toEqual(['t1', 't3'])
    expect(nextThread(notes)).toBe('t1')

    // Reading the same replies again changes nothing.
    expect(waitingThreads(settle(readReplies(notes, third), inViewOnly()))).toEqual(['t1', 't3'])
  })

  it('show_goes_oldest_first_and_clears', () => {
    let notes = readReplies(undefined, [reply('old', 'a', 1)])
    // A reply known at the first read never waits, even out of view.
    notes = settle(notes, inViewOnly())
    expect(notes.waiting).toEqual([])
    expect(notes.candidates).toEqual([])

    const later = [reply('old', 'a', 1), reply('n1', 'b', 2), reply('n2', 'c', 3), reply('n3', 'b', 4), reply('n4', 'd', 5)]
    notes = readReplies(notes, later)
    expect(notes.candidates.map((c) => c.reply)).toEqual(['n1', 'n2', 'n3', 'n4'])
    // The observer has reported on n2 and n4 only: n1 and n3 stay candidates; n4, in view, is seen.
    const reported = new Map([
      ['n2', false],
      ['n4', true],
    ])
    notes = settle(notes, (id) => reported.get(id))
    expect(notes.candidates.map((c) => c.reply)).toEqual(['n1', 'n3'])
    expect(waitingThreads(notes)).toEqual(['c'])
    // Then n1 and n3 out of view: b's reply is older than c's, so b comes first.
    notes = settle(notes, inViewOnly())
    expect(notes.candidates).toEqual([])
    expect(waitingThreads(notes)).toEqual(['b', 'c'])

    // Show goes oldest first; marking a thread seen drops every reply waiting in it.
    expect(nextThread(notes)).toBe('b')
    notes = markSeen(notes, 'b')
    expect(notes.waiting).toEqual([{ thread: 'c', reply: 'n2' }])
    expect(nextThread(notes)).toBe('c')
    notes = markSeen(notes, 'c')
    expect(waitingThreads(notes)).toEqual([])
    expect(nextThread(notes)).toBeUndefined()
  })

  it('new_reply_in_view_clears_its_waiting_thread', () => {
    // t1 waits with an older reply out of view.
    let notes = settle(readReplies(undefined, []), inViewOnly())
    notes = settle(readReplies(notes, [reply('r1', 't1', 1), reply('r2', 't2', 2)]), inViewOnly())
    expect(waitingThreads(notes)).toEqual(['t1', 't2'])
    // A newer reply in t1 arrives in view: t1 is seen; t2 still waits.
    notes = settle(readReplies(notes, [reply('r1', 't1', 1), reply('r2', 't2', 2), reply('r3', 't1', 3)]), inViewOnly('r3'))
    expect(waitingThreads(notes)).toEqual(['t2'])
    expect(notes.candidates).toEqual([])
  })

  it('in_view_rule_half_the_row_or_half_the_window', () => {
    const entry = (isIntersecting: boolean, intersectionRatio: number, seen: number, windowHeight: number | null) => ({
      isIntersecting,
      intersectionRatio,
      intersectionRect: { height: seen },
      rootBounds: windowHeight === null ? null : { height: windowHeight },
    })
    // Half the row or more in the window.
    expect(inViewEntry(entry(true, 0.5, 20, 600))).toBe(true)
    expect(inViewEntry(entry(true, 1, 40, 600))).toBe(true)
    expect(inViewEntry(entry(true, 0.49, 19, 600))).toBe(false)
    // A long row less than half shown, but covering half the window or more.
    expect(inViewEntry(entry(true, 0.3, 300, 600))).toBe(true)
    expect(inViewEntry(entry(true, 0.3, 299, 600))).toBe(false)
    // Not intersecting at all.
    expect(inViewEntry(entry(false, 0, 0, 600))).toBe(false)
    // No root bounds: the window's height given instead.
    expect(inViewEntry(entry(true, 0.2, 250, null), 500)).toBe(true)
    expect(inViewEntry(entry(true, 0.2, 249, null), 500)).toBe(false)
  })

  it('each_arrival_is_announced_once', () => {
    // The first read announces nothing.
    let notes = settle(readReplies(undefined, [reply('old', 'a', 1)]), inViewOnly())
    expect(notes.arrivals).toBe(0)
    // Two new replies settled together, one in view and one out: one arrival.
    const two = [reply('old', 'a', 1), reply('n1', 'b', 2), reply('n2', 'c', 3)]
    notes = settle(readReplies(notes, two), inViewOnly('n1'))
    expect(notes.arrivals).toBe(1)
    // A new reply not reported on yet is no arrival; reported in view, it is one, pill or not.
    const three = [...two, reply('n3', 'd', 4)]
    notes = settle(readReplies(notes, three), () => undefined)
    expect(notes.arrivals).toBe(1)
    notes = settle(notes, inViewOnly('n3'))
    expect(notes.arrivals).toBe(2)
    // Reading again, Show and replies coming into view announce nothing more.
    notes = settle(readReplies(notes, three), inViewOnly())
    notes = markSeen(notes, 'c')
    expect(notes.arrivals).toBe(2)
  })
  it('comment_thread_sight_comes_from_its_index_row', () => {
    // m1 is a message reply with a row of its own; c1 and c2 answer comments, whose replies
    // show in cards only, so their sighting is their index row's (add-comment-popover D22).
    const threadOf = (id: string) => ({ m1: 'm', c1: 'a', c2: 'b', c3: 'c' })[id]
    const replyRows = new Map([['m1', false]])
    const threadRows = new Map([
      ['a', true],
      ['b', false],
      ['m', true],
    ])
    const none = new Set<string>()
    // A reply's own row wins, even over its thread's.
    expect(sightOf('m1', threadOf, replyRows, threadRows, none)).toBe(false)
    // No row of its own: its thread row's sighting, in view or out.
    expect(sightOf('c1', threadOf, replyRows, threadRows, none)).toBe(true)
    expect(sightOf('c2', threadOf, replyRows, threadRows, none)).toBe(false)
    // Neither a row sighting nor an open card: not known yet.
    expect(sightOf('c3', threadOf, replyRows, threadRows, none)).toBeUndefined()
    expect(sightOf('nobody', threadOf, replyRows, threadRows, none)).toBeUndefined()
  })

  it('reply_to_an_already_observed_index_row_settles_at_once', () => {
    // The index rows were observed before any reply: a's out of view, b's in view. A reply to a
    // comment adds no row, so no observer report follows; settling at once with the recorded
    // sightings decides it.
    const threadOf = (id: string) => ({ ra: 'a', rb: 'b' })[id]
    const threadRows = new Map([
      ['a', false],
      ['b', true],
    ])
    const sight = (id: string) => sightOf(id, threadOf, new Map(), threadRows, new Set())

    let out = readReplies(undefined, [])
    out = settle(readReplies(out, [reply('ra', 'a', 1)]), sight)
    expect(out.candidates).toEqual([])
    expect(waitingThreads(out)).toEqual(['a'])

    let seen = readReplies(undefined, [])
    seen = settle(readReplies(seen, [reply('rb', 'b', 1)]), sight)
    expect(seen.candidates).toEqual([])
    expect(waitingThreads(seen)).toEqual([])
    expect(seen.arrivals).toBe(1)
  })

  it('ask_reply_is_seen_only_by_its_card', () => {
    // An Ask's row in view is no sight of its answer; its open card is, while the answer in it can
    // be read (add-comments-everywhere D22).
    const threadOf = (id: string) => ({ ra: 'ask', rc: 'comment' })[id]
    const inSight = new Map([
      ['ask', true],
      ['comment', true],
    ])
    const asks = new Set(['ask'])
    const onlyIn = (seen: string) => (id: string) => id === seen
    expect(sightOf('ra', threadOf, new Map(), inSight, new Set(), asks, onlyIn('ra'))).toBe(false)
    expect(sightOf('ra', threadOf, new Map(), inSight, new Set(['ask']), asks, onlyIn('ra'))).toBe(true)
    expect(sightOf('ra', threadOf, new Map(), inSight, new Set(['ask']), asks, onlyIn('another'))).toBe(false)
    // Any other comment's row is.
    expect(sightOf('rc', threadOf, new Map(), inSight, new Set(), asks)).toBe(true)
    // Known at once, before any row has been watched.
    expect(sightOf('ra', threadOf, new Map(), new Map(), new Set(), asks)).toBe(false)
  })
})

describe('a reply in an open card', () => {
  it('sight_of_a_reply_in_an_open_card', () => {
    // For every comment, an open card counts only while the reply in it can be read
    // (rewriting-state-and-sent-threads D8).
    const threadOf = (id: string) => ({ ra: 'a', rb: 'b', rc: 'c' })[id]
    const threadRows = new Map([
      ['a', false],
      ['b', true],
    ])
    const open = new Set(['a', 'b', 'c'])
    const sight = (id: string, readable: boolean) => sightOf(id, threadOf, new Map(), threadRows, open, new Set(), () => readable)
    expect(sight('ra', true)).toBe(true)
    expect(sight('ra', false)).toBe(false)
    // Its index row in view still counts, whatever the card shows.
    expect(sight('rb', false)).toBe(true)
    // No row reported on yet: only the card can tell, and only that it is seen.
    expect(sight('rc', true)).toBe(true)
    expect(sight('rc', false)).toBeUndefined()
    // Readable means nothing in a card that isn't open.
    expect(sightOf('ra', threadOf, new Map(), threadRows, new Set(), new Set(), () => true)).toBe(false)
  })
})

describe('a page left and opened again', () => {
  it('unread_answers_to_asks_outlast_leaving_the_page', () => {
    const before = [reply('read', 'ask', 1), reply('unread', 'ask', 2), reply('plain', 'comment', 3)]
    let notes = settle(readReplies(readReplies(undefined, before.slice(0, 1)), before), () => false)
    expect(waitingThreads(notes)).toEqual(['ask', 'comment'])
    // While you were away: an answer to another Ask, and a reply to a message.
    const now = [...before, reply('away', 'other', 4), reply('note', 'message', 5)]
    notes = joinAgain(notes, now, new Set(['ask', 'other']))
    expect(notes.waiting.map((w) => w.reply)).toEqual(['unread', 'away'])
    expect([...notes.known]).toEqual(now.map((r) => r.id))
    // Only what comes from here on is announced.
    expect(notes).toMatchObject({ candidates: [], arrivals: 0 })
    // One not settled when you left is unread too.
    const early = readReplies(readReplies(undefined, []), [reply('r', 'ask', 1)])
    expect(waitingThreads(joinAgain(early, [reply('r', 'ask', 1)], new Set(['ask'])))).toEqual(['ask'])
  })
})

describe('the Ask pill', () => {
  const anchor = { start: 0, end: 4, quote: 'Text' }
  const stored = (id: string, over: Partial<AnswerView> = {}): AnswerView => ({
    id,
    page: 'p1',
    client_id: `c-${id}`,
    version: 1,
    page_type: 'options',
    kind: 'comment',
    data: { text: id, ask: true },
    anchor,
    made_ms: 1,
    made_by_person: true,
    status: 'held',
    taken_ms: null,
    set_aside_ms: null,
    set_aside_reason: null,
    ...over,
  })
  const sent = (clientId: string, state: OutItem['state'], code?: string): OutItem => ({
    clientId,
    pageId: 'p1',
    body: { version: 1, kind: 'comment', client_id: clientId, data: { text: clientId, ask: true }, anchor },
    state,
    code,
  })
  /** Notes with every one of `unseen` arrived out of view, after a first read with nothing. */
  const notesWith = (...unseen: ReplyView[]): Notes => settle(readReplies(readReplies(undefined, []), unseen), () => false)
  const NONE = { kind: 'none' }

  it('ask_pill_states', () => {
    const plain = stored('plain', { data: { text: 'plain' } })
    const aside = stored('aside', { status: 'set_aside', set_aside_ms: 2, set_aside_reason: 'The run was stopped' })
    const pill = (answers: AnswerView[], replies: ReplyView[] = [], unseen = replies, hidden = false) =>
      pillOf(notesWith(...unseen), commentThreads(answers, replies, []), hidden)

    // The requirement's cases, in its order.
    expect(pill([stored('a')])).toEqual({ kind: 'waiting', count: 1 })
    expect(pill([stored('a'), stored('b')])).toEqual({ kind: 'waiting', count: 2 })
    expect(pill([plain])).toEqual(NONE)
    expect(pill([stored('a'), stored('b')], [reply('r', 'a', 2)])).toEqual({ kind: 'answered', count: 1 })
    expect(pill([stored('a')], [reply('r', 'a', 2), reply('m', 'message', 3)])).toEqual({ kind: 'replied', count: 2 })
    expect(pill([aside])).toEqual(NONE)

    // Answered in two threads; an Ask with a plain comment; replies to plain comments alone.
    expect(pill([stored('a'), stored('b')], [reply('r', 'a', 2), reply('s', 'b', 3)])).toEqual({ kind: 'answered', count: 2 })
    expect(pill([stored('a'), plain], [reply('r', 'a', 2), reply('s', 'plain', 3)])).toEqual({ kind: 'replied', count: 2 })
    expect(pill([stored('a'), plain], [reply('s', 'plain', 3)])).toEqual({ kind: 'replied', count: 1 })
    // An answer you have seen stops the wait; the other Ask still waits.
    expect(pill([stored('a')], [reply('r', 'a', 2)], [])).toEqual(NONE)
    expect(pill([stored('a'), stored('b')], [reply('r', 'a', 2)], [])).toEqual({ kind: 'waiting', count: 1 })
    // Your message in an answered Ask's thread waits again, and one in a plain comment's doesn't.
    const back = (thread: string) => stored('back', { kind: 'message', data: { text: 'And?', thread }, anchor: null, made_ms: 9 })
    expect(pill([stored('a'), back('a')], [reply('r', 'a', 2)], [])).toEqual({ kind: 'waiting', count: 1 })
    expect(pill([plain, back('plain')], [reply('r', 'plain', 2)], [])).toEqual(NONE)
    // An agent's own Ask waits for nobody.
    expect(pill([stored('a', { made_by_person: false })])).toEqual(NONE)
    // Nothing is known before the page's first read.
    expect(pillOf(undefined, commentThreads([stored('a')], [], []), false)).toEqual(NONE)
  })

  it('ask_pill_waits_from_sent_to_answered', () => {
    const pill = (answers: AnswerView[], outbox: OutItem[] = []) => pillOf(notesWith(), commentThreads(answers, [], outbox), false)
    const waiting = { kind: 'waiting', count: 1 }
    // On its way, waiting to be tried again, held, claimed, taken: not answered yet.
    expect(pill([], [sent('x', 'sending')])).toEqual(waiting)
    expect(pill([], [sent('x', 'waiting')])).toEqual(waiting)
    // Stored and still in the outbox: one Ask, not two.
    expect(pill([stored('x', { client_id: 'x' })], [sent('x', 'sending')])).toEqual(waiting)
    for (const status of ['held', 'claimed', 'taken'] as const) expect(pill([stored('x', { status })]), status).toEqual(waiting)
    // Refused: nobody will answer it.
    expect(pill([], [sent('x', 'failed', 'version_gone')])).toEqual(NONE)
  })

  it('hide_puts_away_both_ask_forms_alone', () => {
    const threads = commentThreads([stored('a'), stored('b')], [reply('r', 'a', 2)], [])
    expect(pillOf(notesWith(), threads, true)).toEqual(NONE)
    expect(pillOf(notesWith(reply('r', 'a', 2)), threads, true)).toEqual(NONE)
    // A reply to something else is not an Ask's: Hide has no say in it.
    expect(pillOf(notesWith(reply('m', 'message', 2)), threads, true)).toEqual({ kind: 'replied', count: 1 })
  })

  it('pill_threads_are_those_it_counts', () => {
    const threads = commentThreads([stored('a'), stored('b'), stored('c')], [], [])
    expect(pillThreads(notesWith(), threads, false)).toEqual(['a', 'b', 'c'])
    expect(pillThreads(notesWith(reply('r', 'b', 2)), threads, false)).toEqual(['b'])
    expect(pillThreads(notesWith(), threads, true)).toEqual([])
  })
})
