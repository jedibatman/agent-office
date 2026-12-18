// Threads in Answers and Messages (add-message-replies D6, D11). A thread
// starts at a person-made message or comment that names no thread itself;
// the agent's replies and the person's reply-backs (messages whose `data`
// names the thread) follow it in time order, the person's entry first at
// the same millisecond. Everything else is a row of its own: Submits,
// agent-made messages, and a reply-back whose first entry isn't listed.

import type { AnswerView, ReplyView } from '../types'
import { sentText } from './status'

export type ThreadEntry = { kind: 'reply'; reply: ReplyView } | { kind: 'reply_back'; answer: AnswerView }

export interface Thread {
  first: AnswerView
  entries: ThreadEntry[]
}

export type AnswerRow = { kind: 'answer'; answer: AnswerView } | { kind: 'thread'; thread: Thread }

/** The thread a person-made message names in its `data`, if any. */
function namedThread(a: AnswerView): string | undefined {
  if (a.kind !== 'message' || !a.made_by_person || typeof a.data !== 'object' || a.data === null) return undefined
  const thread = (a.data as { thread?: unknown }).thread
  return typeof thread === 'string' ? thread : undefined
}

/** Whether `a` can start a thread: a person-made message or comment that is not itself a reply-back. */
function canStart(a: AnswerView): boolean {
  return a.made_by_person && (a.kind === 'message' || a.kind === 'comment') && namedThread(a) === undefined
}

/** Oldest first; stable, so a tie keeps the order given. */
const byTime = <T extends { made_ms: number }>(items: T[]): T[] => [...items].sort((a, b) => a.made_ms - b.made_ms)

const entryTime = (e: ThreadEntry) => (e.kind === 'reply' ? e.reply.made_ms : e.answer.made_ms)

/**
 * The page's answers and replies as rows, oldest first by each row's first
 * entry. A reply whose thread isn't listed has nowhere to show and is left
 * out (the service keeps every thread's first entry, add-message-replies D3).
 */
export function groupThreads(answers: AnswerView[], replies: ReplyView[]): AnswerRow[] {
  const starts = new Map(answers.filter(canStart).map((a) => [a.id, a]))
  const entries = new Map<string, ThreadEntry[]>()
  const add = (thread: string, entry: ThreadEntry) => entries.set(thread, [...(entries.get(thread) ?? []), entry])
  for (const a of answers) {
    const thread = namedThread(a)
    if (thread !== undefined && starts.has(thread)) add(thread, { kind: 'reply_back', answer: a })
  }
  for (const r of replies) if (starts.has(r.thread)) add(r.thread, { kind: 'reply', reply: r })

  const rows: AnswerRow[] = []
  for (const a of byTime(answers)) {
    const thread = namedThread(a)
    if (thread !== undefined && starts.has(thread)) continue
    const own = entries.get(a.id)
    if (own === undefined) {
      rows.push({ kind: 'answer', answer: a })
      continue
    }
    // Reply-backs were added before replies, so a stable sort puts the person's entry first on a tie.
    const sorted = [...own].sort((x, y) => entryTime(x) - entryTime(y))
    rows.push({ kind: 'thread', thread: { first: a, entries: sorted } })
  }
  return rows
}

/**
 * Rows split for Answers and Messages (add-comment-popover D8): a row whose
 * answer, or whose thread's first entry, is a comment goes to `comments`,
 * reply-backs and all; every other row stays in `messages`. Order is kept.
 */
export function splitComments(rows: AnswerRow[]): { comments: AnswerRow[]; messages: AnswerRow[] } {
  const comments: AnswerRow[] = []
  const messages: AnswerRow[] = []
  for (const row of rows) {
    const first = row.kind === 'answer' ? row.answer : row.thread.first
    ;(first.kind === 'comment' ? comments : messages).push(row)
  }
  return { comments, messages }
}

/** The Replying To chip's quote: the first 80 code points of `text`, with "…" when cut. */
export function chipQuote(text: string): string {
  const points = Array.from(text)
  return points.length > 80 ? `${points.slice(0, 80).join('')}…` : text
}

/** The chip's quote for a thread's first entry. */
export function threadQuote(first: AnswerView): string {
  return chipQuote(sentText(first) ?? '')
}

/** The id of a thread's element on the page, from its first entry's id. */
export function threadDomId(first: string): string {
  return `thread-${first}`
}
