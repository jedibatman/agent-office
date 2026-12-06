import { describe, expect, it } from 'vitest'
import { questionState } from '../pages/defaults'
import type { AnswerView } from '../types'
import { earlierAnswer, isLocked, yourAnswer } from './submitted'

const answer = (id: string, fields: Partial<AnswerView> = {}): AnswerView => ({
  id,
  page: 'p1',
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
