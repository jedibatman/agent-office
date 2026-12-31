import { describe, expect, it } from 'vitest'
import type { AnswerView, ReplyView } from '../types'
import { type AnswerRow, chipQuote, groupThreads, splitComments, threadDomId } from './threads'

const answer = (id: string, made_ms: number, over: Partial<AnswerView> = {}): AnswerView => ({
  id,
  page: 'p1',
  client_id: `c-${id}`,
  version: 1,
  page_type: 'options',
  kind: 'message',
  data: { text: id },
  anchor: null,
  made_ms,
  made_by_person: true,
  status: 'taken',
  taken_ms: made_ms + 1,
  set_aside_ms: null,
  set_aside_reason: null,
  ...over,
})

const reply = (id: string, to: string, thread: string, made_ms: number): ReplyView => ({ id, to, thread, text: id, made_ms })

/** Each row as a short string: an answer's id, or a thread's first id and its entries' ids. */
function shape(rows: AnswerRow[]): (string | [string, string[]])[] {
  return rows.map((r) =>
    r.kind === 'answer'
      ? r.answer.id
      : [r.thread.first.id, r.thread.entries.map((e) => (e.kind === 'reply' ? `reply:${e.reply.id}` : `back:${e.answer.id}`))],
  )
}

describe('threads', () => {
  it('threads_group_replies_under_their_message', () => {
    const answers = [
      // Stored out of time order: rows still come oldest first.
      answer('m2', 20),
      answer('m1', 10),
      answer('submit', 5, { kind: 'answer', data: {} }),
      // A reply-back in m1's thread, made at the same millisecond as the agent's second reply.
      answer('back1', 40, { data: { text: 'more', thread: 'm1' } }),
      // An agent-made message: never a thread, even with a reply aimed at it.
      answer('agentmsg', 50, { made_by_person: false }),
      // A reply-back whose thread is not in the list.
      answer('orphan', 60, { data: { text: 'lost', thread: 'gone' } }),
      // A report comment with a reply.
      answer('c1', 70, { kind: 'comment', data: { text: 'why?' }, anchor: { start: 0, end: 4, quote: 'Text' } }),
    ]
    const replies = [
      reply('r1', 'm1', 'm1', 30),
      // At the same millisecond as back1: the person's entry comes first.
      reply('r2', 'back1', 'm1', 40),
      reply('r3', 'c1', 'c1', 80),
      // Aimed at a Submit and at an agent-made message: neither becomes a thread.
      reply('r4', 'submit', 'submit', 90),
      reply('r5', 'agentmsg', 'agentmsg', 91),
    ]
    expect(shape(groupThreads(answers, replies))).toEqual([
      'submit',
      ['m1', ['reply:r1', 'back:back1', 'reply:r2']],
      'm2',
      'agentmsg',
      'orphan',
      ['c1', ['reply:r3']],
    ])

    // No replies: the plain list, oldest first, reply-back or not.
    expect(shape(groupThreads(answers.slice(0, 3), []))).toEqual(['submit', 'm1', 'm2'])
    // Ties keep the stored order: two replies at one millisecond stay as stored.
    const tied = groupThreads([answer('m', 1)], [reply('b', 'm', 'm', 5), reply('a', 'm', 'm', 5)])
    expect(shape(tied)).toEqual([['m', ['reply:b', 'reply:a']]])
  })

  it('comment_threads_leave_the_message_rows', () => {
    const quoted = { kind: 'comment' as const, anchor: { start: 0, end: 4, quote: 'Text' } }
    const answers = [
      answer('c1', 10, { ...quoted, data: { text: 'alone' } }),
      answer('c2', 20, { ...quoted, data: { text: 'asked' } }),
      answer('m1', 30),
      // A reply-back in c2's thread.
      answer('back2', 50, { data: { text: 'and?', thread: 'c2' } }),
    ]
    const replies = [reply('r1', 'c2', 'c2', 40), reply('r2', 'm1', 'm1', 45)]
    const { comments, messages } = splitComments(groupThreads(answers, replies))
    expect(shape(comments)).toEqual(['c1', ['c2', ['reply:r1', 'back:back2']]])
    expect(shape(messages)).toEqual([['m1', ['reply:r2']]])
    // Without comments, every row stays a message row.
    expect(splitComments(groupThreads(answers.slice(2, 3), []))).toEqual({ comments: [], messages: groupThreads(answers.slice(2, 3), []) })
  })

  it('chip_quote_cuts_at_80_code_points', () => {
    const eighty = 'a'.repeat(80)
    expect(chipQuote(eighty)).toBe(eighty)
    expect(chipQuote(`${eighty}b`)).toBe(`${eighty}…`)
    expect(chipQuote('short')).toBe('short')
    // Code points, not UTF-16 units: 80 emoji are kept whole, and the 81st is cut.
    const smiles = '😀'.repeat(80)
    expect(chipQuote(smiles)).toBe(smiles)
    expect(chipQuote(`${smiles}😀`)).toBe(`${smiles}…`)
    // A surrogate pair across the cut is never split.
    expect(chipQuote(`${'a'.repeat(79)}😀😀`)).toBe(`${'a'.repeat(79)}😀…`)
  })

  it('thread_dom_id_is_stable', () => {
    expect(threadDomId('01ARZ3NDEKTSV4RRFFQ69G5FAV')).toBe('thread-01ARZ3NDEKTSV4RRFFQ69G5FAV')
  })
})
