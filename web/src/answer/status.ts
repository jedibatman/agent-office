// The words a page's answer list and outbox lists use: each answer's kind,
// who made it, where it is on its way to the agent, and how far an unsent
// one has got.

import type { AnswerKind, AnswerView } from '../types'

const KINDS: Record<AnswerKind, string> = { answer: 'Answer', message: 'Message', comment: 'Comment' }

/** Answer, Message or Comment. */
export function kindWord(kind: AnswerKind): string {
  return KINDS[kind]
}

/** "by you" for a person-made answer (the browser), "by agent" otherwise. */
export function madeBy(a: Pick<AnswerView, 'made_by_person'>): string {
  return a.made_by_person ? 'by you' : 'by agent'
}

/** Held, Delivering (claimed by an agent, not yet taken), Taken, or Set Aside with its reason. */
export function statusWord(a: Pick<AnswerView, 'status' | 'set_aside_reason'>): string {
  switch (a.status) {
    case 'held':
      return 'Held'
    case 'claimed':
      return 'Delivering'
    case 'taken':
      return 'Taken'
    case 'set_aside': {
      const reason = a.set_aside_reason?.trim()
      return reason ? `Set Aside: ${reason}` : 'Set Aside'
    }
  }
}

/** A message's or comment's text, if its data has one. */
export function sentText(a: Pick<AnswerView, 'kind' | 'data'>): string | undefined {
  if (a.kind === 'answer' || typeof a.data !== 'object' || a.data === null) return undefined
  const text = (a.data as { text?: unknown }).text
  return typeof text === 'string' ? text : undefined
}

/** A comment's anchor quote, if it has one. */
export function commentQuote(a: Pick<AnswerView, 'kind' | 'anchor'>): string | undefined {
  if (a.kind !== 'comment' || typeof a.anchor !== 'object' || a.anchor === null) return undefined
  const quote = (a.anchor as { quote?: unknown }).quote
  return typeof quote === 'string' ? quote : undefined
}

/** An outbox item's state: on its first try, waiting to try again, or refused with its code. */
export function outboxWord(state: 'sending' | 'waiting' | 'failed', code?: string): string {
  if (state === 'sending') return 'Sending…'
  if (state === 'waiting') return 'Not sent yet'
  return `Not sent (${code ?? 'error'})`
}
