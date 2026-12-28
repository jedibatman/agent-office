// What the reply pill knows (add-message-replies D12, D18). Plain functions
// over `Notes`, each returning new notes. The tab's first read of a page
// knows every reply there and raises nothing. A reply that arrives later is
// a candidate until the page's observer first reports on its row: in view,
// it is seen, and so is its thread; out of view, it waits. A thread stops
// waiting once a reply in it comes into view or its Show is pressed. Show goes to the
// thread with the oldest waiting reply first. A reply to a report comment has
// no row of its own: `sightOf` says where it counts as seen (add-comment-popover D22).
// `pillOf` says what the pill shows, your Asks' wait and answers included
// (add-comments-everywhere D22).

import type { CommentThread } from '../comment/threads'
import type { ReplyView } from '../types'

export interface Notes {
  /** Every reply id read so far, in stored order (oldest first). */
  known: Set<string>
  /** New replies the observer hasn't reported on yet. */
  candidates: { thread: string; reply: string }[]
  /** New replies that were out of view when first reported, oldest first. */
  waiting: { thread: string; reply: string }[]
  /**
   * How many times new replies have been settled, in view or out: each one
   * is announced once, and nothing else (Show, a count going down) is.
   */
  arrivals: number
}

/** Records the replies of a read; `notes` undefined is the tab's first read of the page. */
export function readReplies(notes: Notes | undefined, replies: ReplyView[]): Notes {
  if (notes === undefined) return { known: new Set(replies.map((r) => r.id)), candidates: [], waiting: [], arrivals: 0 }
  const fresh = replies.filter((r) => !notes.known.has(r.id))
  if (fresh.length === 0) return notes
  return {
    known: new Set([...notes.known, ...fresh.map((r) => r.id)]),
    candidates: [...notes.candidates, ...fresh.map((r) => ({ thread: r.thread, reply: r.id }))],
    waiting: notes.waiting,
    arrivals: notes.arrivals,
  }
}

/**
 * The first read of a page this tab showed `before`, whose notes it kept: an
 * answer to one of your Asks (`asks` holds their threads) that you hadn't
 * read, or that came while you were away, waits for you
 * (add-comments-everywhere D22). Any other reply is known, as at any first read.
 */
export function joinAgain(before: Notes, replies: ReplyView[], asks: ReadonlySet<string>): Notes {
  const unread = new Set([...before.candidates, ...before.waiting].map((w) => w.reply))
  const missed = replies.filter((r) => asks.has(r.thread) && (unread.has(r.id) || !before.known.has(r.id)))
  return { ...readReplies(undefined, replies), waiting: missed.map((r) => ({ thread: r.thread, reply: r.id })) }
}

/**
 * Moves each candidate the observer has reported on: out of view
 * (`inView` false) it waits; in view (true) it is seen, and its thread
 * stops waiting. One not reported on yet (`undefined`) stays a candidate.
 */
export function settle(notes: Notes, inView: (reply: string) => boolean | undefined): Notes {
  if (notes.candidates.length === 0) return notes
  const candidates: Notes['candidates'] = []
  const seenThreads = new Set<string>()
  let waiting = [...notes.waiting]
  for (const c of notes.candidates) {
    const seen = inView(c.reply)
    if (seen === undefined) candidates.push(c)
    else if (seen) seenThreads.add(c.thread)
    else waiting.push(c)
  }
  waiting = waiting.filter((w) => !seenThreads.has(w.thread))
  // Oldest first, whatever order the observer reported in.
  const order = new Map([...notes.known].map((id, i) => [id, i]))
  waiting.sort((a, b) => (order.get(a.reply) ?? 0) - (order.get(b.reply) ?? 0))
  const arrived = candidates.length < notes.candidates.length
  return { known: notes.known, candidates, waiting, arrivals: notes.arrivals + (arrived ? 1 : 0) }
}

/**
 * Whether a reply is in view, for `settle` (add-comment-popover D22): its own
 * row's last sighting (`replyRows`, a message thread's reply); else, for a
 * reply that shows only in a comment's card, true while its thread's card is
 * open (`open`) and it can be read there (`readable`,
 * rewriting-state-and-sent-threads D8), or its thread's index row's last
 * sighting (`threadRows`); undefined while none of these is known. An Ask's
 * answer (`asks` holds its thread) is seen in its open card alone: its row in
 * view is no sight of it (add-comments-everywhere D22).
 */
export function sightOf(
  reply: string,
  threadOf: (reply: string) => string | undefined,
  replyRows: ReadonlyMap<string, boolean>,
  threadRows: ReadonlyMap<string, boolean>,
  open: ReadonlySet<string>,
  asks: ReadonlySet<string> = new Set(),
  readable: (reply: string) => boolean = () => false,
): boolean | undefined {
  const own = replyRows.get(reply)
  if (own !== undefined) return own
  const thread = threadOf(reply)
  if (thread === undefined) return undefined
  const read = open.has(thread) && readable(reply)
  return read || asks.has(thread) ? read : threadRows.get(thread)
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

/** What the pill says: your Asks wait, the agent answered them, or it replied to something else too. */
export type Pill = { kind: 'none' } | { kind: 'waiting' | 'answered' | 'replied'; count: number }

const NO_PILL: Pill = { kind: 'none' }

/** Whether a thread is an Ask of yours: an agent's own waits for nobody. */
export const isYourAsk = (t: CommentThread): boolean => t.ask && t.byPerson

/** What the pill says, and the threads it says it of. */
function stateOf(notes: Notes | undefined, threads: readonly CommentThread[], hidden: boolean): { kind: Pill['kind']; ids: string[] } {
  if (notes === undefined) return { kind: 'none', ids: [] }
  const asks = threads.filter(isYourAsk)
  const unseen = waitingThreads(notes)
  if (unseen.some((id) => !asks.some((t) => t.id === id))) return { kind: 'replied', ids: unseen }
  if (hidden) return { kind: 'none', ids: [] }
  if (unseen.length > 0) return { kind: 'answered', ids: unseen }
  const awaited = asks.filter((t) => t.awaiting).map((t) => t.id)
  return { kind: awaited.length > 0 ? 'waiting' : 'none', ids: awaited }
}

/**
 * What the pill shows (add-comments-everywhere D22): replies you haven't seen
 * first, "answered" when they are all to your Asks, else "replied"; then your
 * Asks that await the agent. `hidden` (Hide was pressed) puts away only the
 * two that are about your Asks.
 */
export function pillOf(notes: Notes | undefined, threads: readonly CommentThread[], hidden: boolean): Pill {
  const { kind, ids } = stateOf(notes, threads, hidden)
  return kind === 'none' ? NO_PILL : { kind, count: ids.length }
}

/** The threads the pill stands for: replies oldest first, or the awaited Asks in the order made. */
export function pillThreads(notes: Notes | undefined, threads: readonly CommentThread[], hidden: boolean): string[] {
  return stateOf(notes, threads, hidden).ids
}

/** What the in-view rule needs of an `IntersectionObserverEntry`. */
export interface Sighting {
  isIntersecting: boolean
  intersectionRatio: number
  intersectionRect: { height: number }
  rootBounds: { height: number } | null
}

/**
 * In view: at least half the row is in the window, or the row covers at
 * least half the window's height (a long reply can't be half visible).
 * `windowHeight` stands in when the entry has no root bounds.
 */
export function inViewEntry(entry: Sighting, windowHeight = 0): boolean {
  if (!entry.isIntersecting) return false
  const height = entry.rootBounds?.height ?? windowHeight
  return entry.intersectionRatio >= 0.5 || (height > 0 && entry.intersectionRect.height >= height / 2)
}
