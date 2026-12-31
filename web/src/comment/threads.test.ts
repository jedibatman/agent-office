import { describe, expect, it } from 'vitest'
import type { OutItem } from '../answer/outbox'
import type { AnswerView, ReplyView } from '../types'
import { type CommentState, type CommentThread, commentThreads, indexOrder, stateWord, threadWord } from './threads'

const anchor = (start: number, quote = 'Text') => ({ start, end: start + quote.length, quote })

const comment = (id: string, made_ms: number, over: Partial<AnswerView> = {}): AnswerView => ({
  id,
  page: 'p1',
  client_id: `c-${id}`,
  version: 1,
  page_type: 'options',
  kind: 'comment',
  data: { text: `text ${id}` },
  anchor: anchor(0),
  made_ms,
  made_by_person: true,
  status: 'taken',
  taken_ms: made_ms + 1,
  set_aside_ms: null,
  set_aside_reason: null,
  ...over,
})

const back = (id: string, thread: string, made_ms: number, over: Partial<AnswerView> = {}): AnswerView =>
  comment(id, made_ms, { kind: 'message', data: { text: `back ${id}`, thread }, anchor: null, ...over })

const reply = (id: string, to: string, thread: string, made_ms: number): ReplyView => ({ id, to, thread, text: id, made_ms })

const out = (clientId: string, state: OutItem['state'], over: Partial<OutItem> = {}): OutItem => ({
  clientId,
  pageId: 'p1',
  body: { version: 1, kind: 'comment', client_id: clientId, data: { text: `out ${clientId}` }, anchor: anchor(0) },
  state,
  ...over,
})

const byId = (threads: CommentThread[]) => new Map(threads.map((t) => [t.id, t]))

/** The one thread built, failing the test if there isn't exactly one. */
function only(threads: CommentThread[]): CommentThread {
  expect(threads).toHaveLength(1)
  return threads[0] as CommentThread
}

describe('comments', () => {
  it('comment_states_follow_the_newest_entry', () => {
    const answers = [
      comment('held', 10, { status: 'held', taken_ms: null }),
      comment('claimed', 20, { status: 'claimed', taken_ms: null }),
      comment('taken', 30),
      comment('aside', 40, { status: 'set_aside', set_aside_ms: 41, set_aside_reason: ' Not mine ' }),
      comment('replied', 50),
      comment('again', 60),
      back('again-back', 'again', 80, { status: 'held', taken_ms: null }),
    ]
    const replies = [reply('r1', 'replied', 'replied', 55), reply('r2', 'again', 'again', 70)]
    const outbox = [out('sending', 'sending'), out('refused', 'failed', { code: 'version_gone' })]
    const threads = byId(commentThreads(answers, replies, outbox))

    const expected: [string, CommentState, boolean][] = [
      ['out:sending', { kind: 'not_delivered' }, true],
      ['held', { kind: 'not_delivered' }, true],
      ['claimed', { kind: 'not_delivered' }, true],
      ['taken', { kind: 'taken' }, true],
      ['aside', { kind: 'set_aside', reason: 'Not mine' }, false],
      ['out:refused', { kind: 'not_sent', code: 'version_gone', clientId: 'refused' }, false],
      ['replied', { kind: 'replied' }, false],
      ['again', { kind: 'not_delivered' }, true],
    ]
    expect(threads.size).toBe(expected.length)
    for (const [id, state, awaiting] of expected) {
      const t = threads.get(id)
      expect(t, id).toBeDefined()
      expect(t?.state, id).toEqual(state)
      expect(t?.awaiting, id).toBe(awaiting)
    }
    expect(threads.get('replied')?.hasReply).toBe(true)
    expect(threads.get('again')?.hasReply).toBe(true)
    expect(threads.get('taken')?.hasReply).toBe(false)
    // A waiting retry is Not Delivered too; a set-aside with no reason has none.
    const more = byId(
      commentThreads([comment('bare', 1, { status: 'set_aside', set_aside_reason: '  ' })], [], [out('retry', 'waiting')]),
    )
    expect(more.get('out:retry')?.state).toEqual({ kind: 'not_delivered' })
    expect(more.get('bare')?.state).toEqual({ kind: 'set_aside' })
    // A refusal without a code still says why it wasn't sent.
    expect(only(commentThreads([], [], [out('nocode', 'failed')])).state).toEqual({
      kind: 'not_sent',
      code: 'error',
      clientId: 'nocode',
    })
    // Messages and their threads are not comment threads.
    expect(commentThreads([back('m', 'none', 1), comment('msg', 2, { kind: 'message', anchor: null })], [], [])).toEqual([])
  })

  it('pending_comment_is_a_thread_until_listed', () => {
    const pending = out('c1', 'sending', {
      body: { version: 2, kind: 'comment', client_id: 'c1', data: { text: 'why?' }, anchor: anchor(7, 'quote') },
    })
    const alone = only(commentThreads([], [], [pending]))
    expect(alone).toMatchObject({
      id: 'out:c1',
      clientId: 'c1',
      version: 2,
      anchor: anchor(7, 'quote'),
      state: { kind: 'not_delivered' },
      awaiting: true,
      hasReply: false,
    })
    expect(alone.entries).toEqual([{ kind: 'comment', id: 'out:c1', text: 'why?', madeMs: Number.POSITIVE_INFINITY, state: { kind: 'not_delivered' } }])

    // Once the service lists it, the stored comment takes its place: one thread, with the stored id.
    const stored = comment('a1', 100, { client_id: 'c1', version: 2, data: { text: 'why?' }, anchor: anchor(7, 'quote'), status: 'held' })
    const threads = commentThreads([stored], [], [pending])
    const listed = only(threads)
    expect(listed).toMatchObject({ id: 'a1', clientId: 'c1', version: 2, state: { kind: 'not_delivered' } })
    expect(listed.entries.map((e) => e.id)).toEqual(['a1'])

    // Outbox messages that aren't reply-backs to a comment, and Submits, add nothing.
    const message = out('m1', 'sending', { body: { version: 1, kind: 'message', client_id: 'm1', data: { text: 'hi' } } })
    const submit = out('s1', 'sending', { body: { version: 1, kind: 'answer', client_id: 's1', data: {} } })
    expect(commentThreads([], [], [message, submit])).toEqual([])
  })

  it('reply_back_makes_a_thread_await_again', () => {
    const answers = [comment('c', 10)]
    const replies = [reply('r', 'c', 'c', 20)]
    const replied = only(commentThreads(answers, replies, []))
    expect(replied.state).toEqual({ kind: 'replied' })
    expect(replied.awaiting).toBe(false)

    // Your reply-back, still in the outbox: the thread awaits the agent again, with its delivery state.
    const pendingBack = out('b1', 'sending', { body: { version: 1, kind: 'message', client_id: 'b1', data: { text: 'and?', thread: 'c' } } })
    const sending = only(commentThreads(answers, replies, [pendingBack]))
    expect(sending.state).toEqual({ kind: 'not_delivered' })
    expect(sending.awaiting).toBe(true)
    expect(sending.entries.map((e) => [e.kind, e.id])).toEqual([
      ['comment', 'c'],
      ['reply', 'r'],
      ['reply_back', 'out:b1'],
    ])
    // Two still in the outbox come last, in the order sent.
    const secondBack = out('b2', 'waiting', { body: { version: 1, kind: 'message', client_id: 'b2', data: { text: 'also', thread: 'c' } } })
    const two = only(commentThreads(answers, replies, [pendingBack, secondBack]))
    expect(two.entries.map((e) => e.id)).toEqual(['c', 'r', 'out:b1', 'out:b2'])
    expect(two.state).toEqual({ kind: 'not_delivered' })

    // Refused: Not Sent, with the reply-back's client id for Dismiss; not awaiting.
    const refused = only(commentThreads(answers, replies, [{ ...pendingBack, state: 'failed', code: 'too_long' }]))
    expect(refused.state).toEqual({ kind: 'not_sent', code: 'too_long', clientId: 'b1' })
    expect(refused.awaiting).toBe(false)

    // Listed and taken: Taken, still awaiting; the stored reply-back replaces the outbox one.
    const stored = back('b', 'c', 30, { client_id: 'b1' })
    const taken = only(commentThreads([...answers, stored], replies, [pendingBack]))
    expect(taken.state).toEqual({ kind: 'taken' })
    expect(taken.awaiting).toBe(true)
    expect(taken.entries.map((e) => e.id)).toEqual(['c', 'r', 'b'])

    // The agent answers the reply-back: Replied again.
    const again = only(commentThreads([...answers, stored], [...replies, reply('r2', 'b', 'c', 40)], []))
    expect(again.state).toEqual({ kind: 'replied' })
    expect(again.awaiting).toBe(false)
  })

  it('refused_reply_leaves_the_comment_awaiting', () => {
    // The comment itself was sent, so the agent still has it, whatever became of your later words.
    const back1 = out('b1', 'failed', {
      code: 'too_long',
      body: { version: 1, kind: 'message', client_id: 'b1', data: { text: 'and?', thread: 'c' } },
    })
    const t = only(commentThreads([comment('c', 10)], [], [back1]))
    expect(t.state).toEqual({ kind: 'not_sent', code: 'too_long', clientId: 'b1' })
    expect(t.awaiting).toBe(true)
    // Not once it was set aside.
    expect(only(commentThreads([comment('c', 10, { status: 'set_aside' })], [], [back1])).awaiting).toBe(false)
  })

  it('card_entries_are_in_time_order', () => {
    const answers = [
      comment('c', 10),
      // At the same millisecond as the agent's second reply: yours comes first.
      back('b', 'c', 30, { status: 'held', taken_ms: null }),
    ]
    // Stored out of time order.
    const replies = [reply('r2', 'b', 'c', 30), reply('r1', 'c', 'c', 20)]
    const t = only(commentThreads(answers, replies, []))
    expect(t.entries).toEqual([
      { kind: 'comment', id: 'c', text: 'text c', madeMs: 10, state: { kind: 'taken' } },
      { kind: 'reply', id: 'r1', text: 'r1', madeMs: 20 },
      { kind: 'reply_back', id: 'b', text: 'back b', madeMs: 30, state: { kind: 'not_delivered' } },
      { kind: 'reply', id: 'r2', text: 'r2', madeMs: 30 },
    ])
    expect(t.state).toEqual({ kind: 'replied' })
  })

  it('index_order_follows_the_report_then_older_versions', () => {
    // Shown at version 3; made in the order: last paragraph, version 1, first paragraph, version 2.
    const threads = commentThreads(
      [
        comment('last', 10, { version: 3, anchor: anchor(100) }),
        comment('v1', 20, { version: 1 }),
        comment('first', 30, { version: 3, anchor: anchor(0) }),
        comment('v2', 40, { version: 2 }),
      ],
      [],
      [],
    )
    const located = new Map([
      ['last', 100],
      ['first', 0],
    ])
    expect(indexOrder(threads, 3, located).map((t) => t.id)).toEqual(['first', 'last', 'v2', 'v1'])

    // Within one older version, oldest first; a comment on the version shown whose text isn't found
    // goes with the rest, under its version; one still in the outbox comes last in its version.
    const more = commentThreads(
      [comment('v1-late', 50, { version: 1 }), comment('v1-early', 5, { version: 1 }), comment('lost', 60, { version: 3 })],
      [],
      [out('new', 'sending', { body: { version: 1, kind: 'comment', client_id: 'new', data: { text: 'x' }, anchor: anchor(0) } })],
    )
    expect(indexOrder(more, 3, new Map()).map((t) => t.id)).toEqual(['lost', 'v1-early', 'v1-late', 'out:new'])
    // A comment made on another version that sits on the one shown takes its place there (add-comments-everywhere D4).
    expect(indexOrder(threads, 3, new Map([['v1', 0]])).map((t) => t.id)).toEqual(['v1', 'last', 'first', 'v2'])
  })

  it('state_words_match_the_design', () => {
    expect(stateWord({ kind: 'not_delivered' })).toBe('Not Delivered')
    expect(stateWord({ kind: 'taken' })).toBe('Taken')
    expect(stateWord({ kind: 'replied' })).toBe('Replied')
    expect(stateWord({ kind: 'set_aside' })).toBe('Set Aside')
    expect(stateWord({ kind: 'set_aside', reason: 'Not mine' })).toBe('Set Aside: Not mine')
    expect(stateWord({ kind: 'not_sent', code: 'version_gone', clientId: 'c1' })).toBe('Not Sent (version_gone)')
  })

  it('thread_words_name_a_refused_reply_and_the_wait', () => {
    const refused = out('b1', 'failed', {
      code: 'version_gone',
      body: { version: 1, kind: 'message', client_id: 'b1', data: { text: 'and?', thread: 'c' } },
    })
    const words = (...of: Parameters<typeof commentThreads>) => threadWord(only(commentThreads(...of)))
    // The agent still has the comment: both are said.
    expect(words([comment('c', 10)], [], [refused])).toBe('Reply Not Sent (version_gone), waiting for the agent')
    // It has answered or set it aside, or the comment itself was refused: nothing waits.
    expect(words([comment('c', 10)], [reply('r', 'c', 'c', 20)], [refused])).toBe('Not Sent (version_gone)')
    expect(words([comment('c', 10, { status: 'set_aside' })], [], [refused])).toBe('Not Sent (version_gone)')
    expect(words([], [], [out('c1', 'failed', { code: 'version_gone' })])).toBe('Not Sent (version_gone)')
    // Any other state in its own words.
    expect(words([comment('c', 10)], [], [])).toBe('Taken')
  })
})
