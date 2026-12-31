import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'
import { ApiError } from '../api'
import { createOutbox, type SubmitBody } from './outbox'

/** A request function that answers from a script, recording every call. */
function scripted(replies: (() => unknown)[]) {
  const calls: { path: string; body: SubmitBody }[] = []
  const request = <T>(_method: 'GET' | 'POST', path: string, body?: unknown): Promise<T> => {
    calls.push({ path, body: body as SubmitBody })
    const next = replies.shift()
    if (!next) return Promise.reject(new ApiError(0, 'network', 'no reply scripted'))
    try {
      return Promise.resolve(next() as T)
    } catch (e) {
      return Promise.reject(e)
    }
  }
  return { calls, request }
}

const down = () => {
  throw new ApiError(0, 'network', 'Failed to fetch')
}
const body = (client_id: string): SubmitBody => ({ kind: 'answer', version: 1, client_id, data: { answers: {} } })

describe('outbox', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('retries_network_errors_with_same_client_id', async () => {
    const { calls, request } = scripted([
      down,
      down,
      () => {
        throw new ApiError(503, 'http_503', 'busy')
      },
      () => ({ id: 'ans-1' }),
    ])
    const box = createOutbox(request)
    const scope = effectScope()
    const items = scope.run(() => box.useOutbox('p1'))!
    let done: unknown
    void box.send({ clientId: 'c-1', pageId: 'p1', body: body('c-1') }).then((r) => (done = r))
    await vi.advanceTimersByTimeAsync(0)
    expect(calls).toHaveLength(1)
    expect(items.value).toEqual([expect.objectContaining({ clientId: 'c-1', state: 'waiting' })])
    // 1 s, then 2 s, then 4 s.
    await vi.advanceTimersByTimeAsync(999)
    expect(calls).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(calls).toHaveLength(2)
    await vi.advanceTimersByTimeAsync(1_999)
    expect(calls).toHaveLength(2)
    await vi.advanceTimersByTimeAsync(1)
    expect(calls).toHaveLength(3)
    await vi.advanceTimersByTimeAsync(4_000)
    expect(calls).toHaveLength(4)
    expect(done).toEqual({ id: 'ans-1' })
    // Every try sent the same body under the same client id, to the page's route.
    for (const c of calls) {
      expect(c.path).toBe('/api/pages/p1/answers')
      expect(c.body).toEqual(body('c-1'))
    }
    expect(items.value).toEqual([])
    scope.stop()
  })

  it('waits_double_up_to_30_s', async () => {
    const { calls, request } = scripted(Array.from({ length: 9 }, () => down))
    const box = createOutbox(request)
    void box.send({ clientId: 'c-1', pageId: 'p1', body: body('c-1') })
    await vi.advanceTimersByTimeAsync(0)
    // 1 + 2 + 4 + 8 + 16 s, then 30 s each time.
    await vi.advanceTimersByTimeAsync(31_000)
    expect(calls).toHaveLength(6)
    await vi.advanceTimersByTimeAsync(29_999)
    expect(calls).toHaveLength(6)
    await vi.advanceTimersByTimeAsync(1)
    expect(calls).toHaveLength(7)
  })

  it('stops_on_4xx', async () => {
    const { calls, request } = scripted([
      down,
      () => {
        throw new ApiError(409, 'stale_version', 'stale_version: current 2')
      },
    ])
    const box = createOutbox(request)
    const scope = effectScope()
    const items = scope.run(() => box.useOutbox('p1'))!
    let done: unknown
    void box.send({ clientId: 'c-1', pageId: 'p1', body: body('c-1') }).then((r) => (done = r))
    await vi.advanceTimersByTimeAsync(1_000)
    expect(calls).toHaveLength(2)
    expect(done).toBeInstanceOf(ApiError)
    expect((done as ApiError).code).toBe('stale_version')
    expect(items.value).toEqual([expect.objectContaining({ clientId: 'c-1', state: 'failed', code: 'stale_version' })])
    // No more tries, ever.
    await vi.advanceTimersByTimeAsync(120_000)
    box.retryNow()
    await vi.advanceTimersByTimeAsync(0)
    expect(calls).toHaveLength(2)
    box.forget('c-1')
    expect(items.value).toEqual([])
    scope.stop()
  })

  it('retries_at_once_on_reconnect', async () => {
    const { calls, request } = scripted([down, () => ({ id: 'ans-1' })])
    const box = createOutbox(request)
    let done: unknown
    void box.send({ clientId: 'c-1', pageId: 'p1', body: body('c-1') }).then((r) => (done = r))
    await vi.advanceTimersByTimeAsync(0)
    expect(calls).toHaveLength(1)
    // The stream is back: try now, without waiting for the timer.
    box.retryNow()
    await vi.advanceTimersByTimeAsync(0)
    expect(calls).toHaveLength(2)
    expect(calls[1]?.body.client_id).toBe('c-1')
    expect(done).toEqual({ id: 'ans-1' })
    // The cancelled timer sends nothing more.
    await vi.advanceTimersByTimeAsync(5_000)
    expect(calls).toHaveLength(2)
  })

  it('lists_only_the_pages_own_items', async () => {
    const { request } = scripted([down, down])
    const box = createOutbox(request)
    const scope = effectScope()
    const mine = scope.run(() => box.useOutbox('p1'))!
    void box.send({ clientId: 'c-1', pageId: 'p1', body: body('c-1') })
    void box.send({ clientId: 'c-2', pageId: 'p2', body: body('c-2') })
    await vi.advanceTimersByTimeAsync(0)
    expect(mine.value.map((i) => i.clientId)).toEqual(['c-1'])
    scope.stop()
  })

  it('has_items_until_each_is_stored_or_dismissed', async () => {
    const { request } = scripted([down, () => ({ id: 'ans-1' }), () => Promise.reject(new ApiError(409, 'stale_version', 'stale'))])
    const box = createOutbox(request)
    expect(box.hasItems()).toBe(false)
    void box.send({ clientId: 'c-1', pageId: 'p1', body: body('c-1') })
    expect(box.hasItems()).toBe(true)
    // Waiting to be tried again.
    await vi.advanceTimersByTimeAsync(0)
    expect(box.hasItems()).toBe(true)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(box.hasItems()).toBe(false)
    // Refused: yours to deal with still.
    void box.send({ clientId: 'c-2', pageId: 'p1', body: body('c-2') })
    await vi.advanceTimersByTimeAsync(0)
    expect(box.hasItems()).toBe(true)
    box.forget('c-2')
    expect(box.hasItems()).toBe(false)
  })

  it('when_settled_gives_a_later_view_the_result', async () => {
    const { request } = scripted([down, () => ({ id: 'ans-1' })])
    const box = createOutbox(request)
    void box.send({ clientId: 'c-1', pageId: 'p1', body: body('c-1') })
    await vi.advanceTimersByTimeAsync(0)
    // A view opened after the send still hears the reply.
    const later = box.whenSettled('c-1')
    expect(later).toBeDefined()
    await vi.advanceTimersByTimeAsync(1_000)
    expect(await later).toEqual({ id: 'ans-1' })
    // Once the item is gone, there is nothing to follow.
    expect(box.whenSettled('c-1')).toBeUndefined()
  })
})
