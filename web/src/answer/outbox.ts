// The outbox: answers, messages and comments on their way to the service.
// A network error or a 5xx keeps the item and tries again with the same
// body and client id, so the service's dedupe stores it once: after 1 s,
// doubling to 30 s, and at once when the event stream reconnects. A success
// or any 4xx ends it. In memory only, one outbox per tab.

import { type ComputedRef, type MaybeRefOrGetter, computed, reactive, toValue } from 'vue'
import { ApiError, api } from '../api'
import type { AnswerKind, PageType } from '../types'

/** `POST /api/pages/{id}/answers`. */
export interface SubmitBody {
  version: number
  kind: AnswerKind
  client_id: string
  data: unknown
  anchor?: unknown
}

export interface OutItem {
  clientId: string
  pageId: string
  body: SubmitBody
  /** The page's `created_ms` when an answer was sent: its reply is for that page, not another under the same id. */
  pageCreated?: number
  /** The page's type when an answer was sent: by the time of its reply the page may have another. */
  type?: PageType
  /** `sending` on the first try; `waiting` once a try has failed and another is due; `failed` after a 4xx. */
  state: 'sending' | 'waiting' | 'failed'
  /** The refusal's code, when `failed`. */
  code?: string
}

type Request = <T>(method: 'GET' | 'POST', path: string, body?: unknown) => Promise<T>

const FIRST_RETRY_MS = 1_000
const LONGEST_RETRY_MS = 30_000

interface Retry {
  wait: number
  timer?: ReturnType<typeof setTimeout>
  trying: boolean
  done: (result: { id: string } | ApiError) => void
}

function asApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error
  return new ApiError(0, 'network', error instanceof Error ? error.message : 'request failed')
}

/** An outbox over `request` (the real API, or a test's). */
export function createOutbox(request: Request) {
  const items = reactive<OutItem[]>([])
  const retries = new Map<string, Retry>()
  /** Each listed item's result, for a view that opens after it was sent. */
  const settled = new Map<string, Promise<{ id: string } | ApiError>>()

  const find = (clientId: string) => items.find((i) => i.clientId === clientId)

  async function attempt(clientId: string): Promise<void> {
    const item = find(clientId)
    const retry = retries.get(clientId)
    if (!item || !retry || retry.trying) return
    if (retry.timer !== undefined) clearTimeout(retry.timer)
    retry.timer = undefined
    retry.trying = true
    try {
      const reply = await request<{ id: string }>(
        'POST',
        `/api/pages/${encodeURIComponent(item.pageId)}/answers`,
        item.body,
      )
      retries.delete(clientId)
      forget(clientId)
      retry.done(reply)
    } catch (error) {
      const err = asApiError(error)
      retry.trying = false
      if (err.status === 0 || err.status >= 500) {
        item.state = 'waiting'
        const wait = retry.wait
        retry.wait = Math.min(wait * 2, LONGEST_RETRY_MS)
        retry.timer = setTimeout(() => void attempt(clientId), wait)
      } else {
        retries.delete(clientId)
        item.state = 'failed'
        item.code = err.code
        retry.done(err)
      }
    }
  }

  /**
   * Sends one answer, message or comment, trying again until the service
   * stores it or refuses it. Resolves to the answer id or the refusal.
   */
  function send(item: Omit<OutItem, 'state'>): Promise<{ id: string } | ApiError> {
    const result = new Promise<{ id: string } | ApiError>((done) => {
      items.push({ ...item, state: 'sending' })
      retries.set(item.clientId, { wait: FIRST_RETRY_MS, trying: false, done })
    })
    settled.set(item.clientId, result)
    void attempt(item.clientId)
    return result
  }

  /** The result of a listed item, as `send` resolves it; undefined once it is no longer listed. */
  function whenSettled(clientId: string): Promise<{ id: string } | ApiError> | undefined {
    return settled.get(clientId)
  }

  /** Tries every waiting item now: the event stream has just reconnected. */
  function retryNow(): void {
    for (const clientId of [...retries.keys()]) void attempt(clientId)
  }

  /** Drops a failed item once its refusal has been dealt with. Items still trying stay. */
  function forget(clientId: string): void {
    if (retries.has(clientId)) return
    settled.delete(clientId)
    const i = items.findIndex((x) => x.clientId === clientId)
    if (i >= 0) items.splice(i, 1)
  }

  /** Whether anything, of any page, is still on its way or was refused. */
  function hasItems(): boolean {
    return items.length > 0
  }

  /** This page's items, live. */
  function useOutbox(pageId: MaybeRefOrGetter<string>): ComputedRef<OutItem[]> {
    return computed(() => items.filter((i) => i.pageId === toValue(pageId)))
  }

  return { send, whenSettled, retryNow, forget, hasItems, useOutbox }
}

const outbox = createOutbox(api)

export const send = outbox.send
export const whenSettled = outbox.whenSettled
export const retryNow = outbox.retryNow
export const forget = outbox.forget
export const hasItems = outbox.hasItems
export const useOutbox = outbox.useOutbox

/**
 * The client ids of work this tab took apart when its page changed type
 * (change-page-type D13). The page can be back on the type it was sent on by
 * the time a refusal comes, in this view or a later one.
 */
const takenApart = new Set<string>()

export function noteTakenApart(clientId: string): void {
  takenApart.add(clientId)
}

export function wasTakenApart(clientId: string): boolean {
  return takenApart.has(clientId)
}
