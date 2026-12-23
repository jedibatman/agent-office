// A page's comment threads, as its highlights, cards and Comments index
// draw them (add-comment-popover D6, D8, D9, D23). A thread is a comment with
// the agent's replies and your reply-backs, in time order, stored or still in
// the outbox. Its state follows its newest entry: an agent reply makes it
// Replied; otherwise it takes your newest entry's delivery state, from what
// the browser already knows (the answer's status, or the outbox item's).
// A refused reply-back makes it Not Sent, while the agent may still have the
// comment to answer: `awaiting` says so.

import type { OutItem } from '../answer/outbox'
import { sentText } from '../answer/status'
import { groupThreads } from '../answer/threads'
import type { AnswerView, ReplyView } from '../types'
import { type Anchor, type Place, readAnchor } from './anchor'

export type CommentState =
  | { kind: 'not_delivered' }
  | { kind: 'taken' }
  | { kind: 'replied' }
  | { kind: 'set_aside'; reason?: string }
  | { kind: 'not_sent'; code: string; clientId: string }

export interface CommentEntry {
  kind: 'comment' | 'reply' | 'reply_back'
  id: string
  text: string
  /** When it was stored; `Infinity` while it is only in the outbox, so it sorts after everything stored. */
  madeMs: number
  /** Absent on agent replies. */
  state?: CommentState
}

export interface CommentThread {
  /** The stored comment's id, or `out:<client id>` while it is only in the outbox. */
  id: string
  clientId: string
  version: number
  anchor: Anchor
  entries: CommentEntry[]
  state: CommentState
  awaiting: boolean
  hasReply: boolean
  /** Whether it asks: it wants an answer here, and nothing changed (add-comments-everywhere D2). */
  ask: boolean
  /** Whether you made it, not an agent. */
  byPerson: boolean
}

/** Whether a reply-back can join it: a comment of yours, once stored (add-comments-everywhere D13). */
export const takesReply = (t: CommentThread): boolean => t.byPerson && Number.isFinite(t.entries[0]?.madeMs)

/**
 * Where a thread sits on the version shown, for the Comments index: `Place`'s
 * kinds (`anchor.ts`), and `folded` for one with a place inside a folded group.
 */
export type Sits = Place['kind'] | 'folded'

/** What the Comments index and the reply pill need of a page's comments (D8, D22). */
export interface CommentsShown {
  /** Every comment thread on the page, stored or on its way. */
  threads: CommentThread[]
  /** Where each thread sits on the version shown, whichever it was made on: those with a place first, in page order (add-comments-everywhere D17). */
  places: ReadonlyMap<string, Sits>
  /** The threads a card shows now, hover or pinned. */
  open: ReadonlySet<string>
  /** Whether the page has been drawn, a report's body included, so `places` says what is found on it; until then a thread that looks Outdated may not be. */
  ready: boolean
}

/** Held and claimed answers are Not Delivered; taken is Taken; set aside keeps its reason. */
function storedState(a: AnswerView): CommentState {
  switch (a.status) {
    case 'held':
    case 'claimed':
      return { kind: 'not_delivered' }
    case 'taken':
      return { kind: 'taken' }
    case 'set_aside': {
      const reason = a.set_aside_reason?.trim()
      return reason ? { kind: 'set_aside', reason } : { kind: 'set_aside' }
    }
  }
}

/** Sending and waiting to retry are Not Delivered; given up on is Not Sent with the refusal's code. */
function outState(item: OutItem): CommentState {
  if (item.state === 'failed') return { kind: 'not_sent', code: item.code ?? 'error', clientId: item.clientId }
  return { kind: 'not_delivered' }
}

/** Whether a comment's data says it is an Ask. */
const asks = (data: unknown) => typeof data === 'object' && data !== null && (data as { ask?: unknown }).ask === true

/** The text an outbox body carries, and the thread it names, if any. */
function outData(item: OutItem): { text: string; thread?: string } {
  const data = item.body.data
  if (typeof data !== 'object' || data === null) return { text: '' }
  const { text, thread } = data as { text?: unknown; thread?: unknown }
  return { text: typeof text === 'string' ? text : '', thread: typeof thread === 'string' ? thread : undefined }
}

/**
 * A thread from its entries, the comment first: its state from the newest;
 * awaiting while the newest that wasn't refused is Not Delivered or Taken,
 * since a refused reply-back leaves the agent what you sent before it.
 */
function thread(
  of: Pick<CommentThread, 'id' | 'clientId' | 'version' | 'anchor' | 'ask' | 'byPerson'>,
  entries: [CommentEntry, ...CommentEntry[]],
): CommentThread {
  const newest = entries.at(-1) ?? entries[0]
  const sent = entries.findLast((e) => e.state?.kind !== 'not_sent')?.state?.kind
  const state: CommentState = newest.kind === 'reply' ? { kind: 'replied' } : (newest.state ?? { kind: 'not_delivered' })
  return {
    ...of,
    entries,
    state,
    awaiting: sent === 'not_delivered' || sent === 'taken',
    hasReply: entries.some((e) => e.kind === 'reply'),
  }
}

/** Every comment on the page, stored or in the outbox, with its entries, state and whether it awaits the agent. */
export function commentThreads(answers: AnswerView[], replies: ReplyView[], outbox: OutItem[]): CommentThread[] {
  // An outbox item the service already lists is that answer now (D23); only the rest are pending.
  const listed = new Set(answers.map((a) => a.client_id))
  const pending = outbox.filter((i) => !listed.has(i.clientId))

  const threads: CommentThread[] = []
  for (const row of groupThreads(answers, replies)) {
    const first = row.kind === 'answer' ? row.answer : row.thread.first
    // The service refuses a comment without an anchor, so one that can't be read is never stored.
    const anchor = first.kind === 'comment' ? readAnchor(first.anchor) : undefined
    if (anchor === undefined) continue
    const entries: [CommentEntry, ...CommentEntry[]] = [
      { kind: 'comment', id: first.id, text: sentText(first) ?? '', madeMs: first.made_ms, state: storedState(first) },
    ]
    for (const e of row.kind === 'thread' ? row.thread.entries : []) {
      if (e.kind === 'reply') entries.push({ kind: 'reply', id: e.reply.id, text: e.reply.text, madeMs: e.reply.made_ms })
      else
        entries.push({
          kind: 'reply_back',
          id: e.answer.id,
          text: sentText(e.answer) ?? '',
          madeMs: e.answer.made_ms,
          state: storedState(e.answer),
        })
    }
    // Your reply-backs still in the outbox come last, in the order sent.
    for (const item of pending) {
      const data = outData(item)
      if (item.body.kind !== 'message' || data.thread !== first.id) continue
      entries.push({
        kind: 'reply_back',
        id: `out:${item.clientId}`,
        text: data.text,
        madeMs: Number.POSITIVE_INFINITY,
        state: outState(item),
      })
    }
    const { id, client_id: clientId, version, made_by_person: byPerson } = first
    threads.push(thread({ id, clientId, version, anchor, ask: asks(first.data), byPerson }, entries))
  }

  for (const item of pending) {
    const anchor = item.body.kind === 'comment' ? readAnchor(item.body.anchor) : undefined
    if (anchor === undefined) continue
    const id = `out:${item.clientId}`
    const entry: CommentEntry = {
      kind: 'comment',
      id,
      text: outData(item).text,
      madeMs: Number.POSITIVE_INFINITY,
      state: outState(item),
    }
    const { clientId, body } = item
    threads.push(thread({ id, clientId, version: body.version, anchor, ask: asks(body.data), byPerson: true }, [entry]))
  }
  return threads
}

/**
 * Index order (D8; add-comments-everywhere D4): the comments that sit on the
 * version shown, whose place `located` holds, in page order; then the rest,
 * those made on the version shown first, then by version, newest first, and
 * oldest first within one. Ties keep the order given.
 */
export function indexOrder(threads: CommentThread[], shown: number, located: ReadonlyMap<string, number>): CommentThread[] {
  const placed: { thread: CommentThread; start: number }[] = []
  const rest: CommentThread[] = []
  for (const t of threads) {
    const start = located.get(t.id)
    if (start === undefined) rest.push(t)
    else placed.push({ thread: t, start })
  }
  placed.sort((a, b) => a.start - b.start)
  // Two outbox entries are both Infinity; their difference is NaN, which `sort` takes as a tie.
  const made = (t: CommentThread) => t.entries[0]?.madeMs ?? Number.POSITIVE_INFINITY
  const elsewhere = (t: CommentThread) => (t.version === shown ? 0 : 1)
  rest.sort((a, b) => elsewhere(a) - elsewhere(b) || b.version - a.version || made(a) - made(b))
  return [...placed.map((x) => x.thread), ...rest]
}

/** The words for a state: Not Delivered, Taken, Replied, Set Aside (with its reason), Not Sent (code). */
export function stateWord(state: CommentState): string {
  switch (state.kind) {
    case 'not_delivered':
      return 'Not Delivered'
    case 'taken':
      return 'Taken'
    case 'replied':
      return 'Replied'
    case 'set_aside':
      return state.reason ? `Set Aside: ${state.reason}` : 'Set Aside'
    case 'not_sent':
      return `Not Sent (${state.code})`
  }
}

/**
 * The words for a thread, on its marker and its index row: its state's, but
 * both things when your reply was refused while the agent still has the
 * comment to answer.
 */
export function threadWord(t: Pick<CommentThread, 'state' | 'awaiting'>): string {
  const word = stateWord(t.state)
  return t.state.kind === 'not_sent' && t.awaiting ? `Reply ${word}, waiting for the agent` : word
}
