import { describe, expect, it } from 'vitest'
import type { AnswerView } from '../types'
import { kindWord, madeBy, statusWord } from './status'

const answer = (over: Partial<AnswerView>): AnswerView => ({
  id: 'a1',
  page: 'p1',
  client_id: 'c1',
  version: 1,
  page_type: 'options',
  kind: 'answer',
  data: {},
  anchor: null,
  made_ms: 0,
  made_by_person: true,
  status: 'held',
  taken_ms: null,
  set_aside_ms: null,
  set_aside_reason: null,
  ...over,
})

describe('answer status', () => {
  it('status_words_per_answer_status', () => {
    expect(statusWord(answer({ status: 'held' }))).toBe('Held')
    expect(statusWord(answer({ status: 'claimed' }))).toBe('Delivering')
    expect(statusWord(answer({ status: 'taken', taken_ms: 1 }))).toBe('Taken')
    expect(statusWord(answer({ status: 'set_aside', set_aside_ms: 1, set_aside_reason: 'page closed' }))).toBe(
      'Set Aside: page closed',
    )
    // No reason, or a blank one: the word alone.
    expect(statusWord(answer({ status: 'set_aside', set_aside_reason: null }))).toBe('Set Aside')
    expect(statusWord(answer({ status: 'set_aside', set_aside_reason: '  ' }))).toBe('Set Aside')

    expect(kindWord('answer')).toBe('Answer')
    expect(kindWord('message')).toBe('Message')
    expect(kindWord('comment')).toBe('Comment')
    expect(madeBy(answer({ made_by_person: true }))).toBe('by you')
    expect(madeBy(answer({ made_by_person: false }))).toBe('by agent')
  })
})
