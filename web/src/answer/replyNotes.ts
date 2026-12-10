// What the reply pill knows (add-message-replies D12, D18). Plain functions
// over `Notes`, each returning new notes. The tab's first read of a page
// knows every reply there and raises nothing. A reply that arrives later is
// a candidate until the page's observer first reports on its row: in view,
// it is seen; out of view, it waits. A thread stops waiting once one of its
// waiting replies comes into view or its Show is pressed. Show goes to the
// thread with the oldest waiting reply first.

import type { ReplyView } from '../types'

export interface Notes {
  /** Every reply id read so far, in stored order (oldest first). */
  known: Set<string>
  /** New replies the observer hasn't reported on yet. */
  candidates: { thread: string; reply: string }[]
  /** New replies that were out of view when first reported, oldest first. */
  waiting: { thread: string; reply: string }[]
}

/** Records the replies of a read; `notes` undefined is the tab's first read of the page. */
export function readReplies(notes: Notes | undefined, replies: ReplyView[]): Notes {
  if (notes === undefined) return { known: new Set(replies.map((r) => r.id)), candidates: [], waiting: [] }
  const fresh = replies.filter((r) => !notes.known.has(r.id))
  if (fresh.length === 0) return notes
  return {
    known: new Set([...notes.known, ...fresh.map((r) => r.id)]),
    candidates: [...notes.candidates, ...fresh.map((r) => ({ thread: r.thread, reply: r.id }))],
    waiting: notes.waiting,
  }
}

/**
 * Moves each candidate the observer has reported on: out of view
 * (`inView` false) it waits, in view (true) it is seen. One not reported
 * on yet (`undefined`) stays a candidate.
 */
export function settle(notes: Notes, inView: (reply: string) => boolean | undefined): Notes {
  if (notes.candidates.length === 0) return notes
  const candidates: Notes['candidates'] = []
  const waiting = [...notes.waiting]
  for (const c of notes.candidates) {
    const seen = inView(c.reply)
    if (seen === undefined) candidates.push(c)
    else if (!seen) waiting.push(c)
  }
  // Oldest first, whatever order the observer reported in.
  const order = new Map([...notes.known].map((id, i) => [id, i]))
  waiting.sort((a, b) => (order.get(a.reply) ?? 0) - (order.get(b.reply) ?? 0))
  return { known: notes.known, candidates, waiting }
}

/** Drops every waiting reply in `thread`. */
export function markSeen(notes: Notes, thread: string): Notes {
  if (!notes.waiting.some((w) => w.thread === thread)) return notes
  return { ...notes, waiting: notes.waiting.filter((w) => w.thread !== thread) }
}

/** The waiting threads, each once, by their oldest waiting reply. */
export function waitingThreads(notes: Notes): string[] {
  return [...new Set(notes.waiting.map((w) => w.thread))]
}

/** The thread Show goes to: the one with the oldest waiting reply. */
export function nextThread(notes: Notes): string | undefined {
  return notes.waiting[0]?.thread
}
