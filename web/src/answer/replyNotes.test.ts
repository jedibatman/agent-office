import { describe, expect, it } from 'vitest'
import type { ReplyView } from '../types'
import { inViewEntry, markSeen, nextThread, readReplies, settle, waitingThreads } from './replyNotes'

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
})
