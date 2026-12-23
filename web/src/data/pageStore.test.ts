import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type ComputedRef, type Ref, defineComponent, h, nextTick, ref } from 'vue'
import { ApiError, unpaired } from '../api'
import type { StreamFeed } from '../live'
import type { Envelope, Event, PagePreview, PreviewsReply } from '../types'
import {
  PAGE_STORE,
  STORE_FLUSH_MS,
  STORE_MAX_ENTRIES,
  STORE_MAX_IDS,
  STORE_TTL_MS,
  createPageStore,
  type PageStore,
  type PreviewEntry,
} from './pageStore'
import { usePagePreview, usePagePreviews, usePageStore } from './usePagePreview'

/** A batch read the test answers by hand. */
interface Call {
  ids: string[]
  resolve: (reply: PreviewsReply) => void
  reject: (error: unknown) => void
}

/** A store over a fake request function and a fake event feed. */
function harness() {
  const calls: Call[] = []
  const feeds = new Set<StreamFeed>()
  const store = createPageStore({
    request: (ids) => new Promise<PreviewsReply>((resolve, reject) => calls.push({ ids, resolve, reject })),
    subscribe: (feed) => {
      feeds.add(feed)
      return () => feeds.delete(feed)
    },
    now: () => Date.now(),
  })
  return {
    store,
    calls,
    send(seq: number, event: Event, boot = 'b1') {
      const e: Envelope = { boot, seq, event }
      for (const f of [...feeds]) f.envelope(e)
    },
    reopen() {
      for (const f of [...feeds]) f.opened()
    },
    /** Answers call `i` with every id it asked for found, at `seq`, except those in `missing`. */
    async answer(i: number, seq: number, opts: { missing?: string[]; session?: Record<string, string>; boot?: string } = {}) {
      const call = calls[i]
      expect(call, `call ${i}`).toBeDefined()
      const missing = opts.missing ?? []
      call!.resolve({
        boot: opts.boot ?? 'b1',
        seq,
        pages: call!.ids.filter((id) => !missing.includes(id)).map((id) => preview(id, opts.session?.[id] ?? 's1')),
        missing,
      })
      await flush()
    },
    async fail(i: number, error: unknown) {
      calls[i]!.reject(error)
      await flush()
    },
  }
}

function preview(id: string, session = 's1'): PagePreview {
  return {
    id,
    page_type: 'checks',
    title: `Title ${id}`,
    session,
    version: 1,
    data: {},
    state: {},
    revision: 1,
    created_ms: 1,
    updated_ms: 1,
    closed: false,
    owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null },
    pinned_ms: null,
    held: 0,
    claimed: 0,
  }
}

const changed = (page: string): Event => ({ type: 'page_changed', page, version: 2, revision: 2, session: 's1' })
const flush = () => vi.advanceTimersByTimeAsync(0)

/** A store that logs every watch (`+id`) and release (`-id`) made through it, in order. */
function counting(store: PageStore) {
  const log: string[] = []
  const counted: PageStore = {
    watch(id) {
      log.push(`+${id}`)
      const handle = store.watch(id)
      return {
        entry: handle.entry,
        release() {
          log.push(`-${id}`)
          handle.release()
        },
      }
    },
    peek: (id) => store.peek(id),
  }
  return { store: counted, log }
}

/** Mounts a component that holds `usePagePreviews(list)` and exposes the map it returns. */
function mountPreviews(store: PageStore, list: Ref<readonly string[]>) {
  let map: ComputedRef<ReadonlyMap<string, PreviewEntry>> | undefined
  const Probe = defineComponent({
    setup() {
      map = usePagePreviews(list)
      return () => h('p', [...map!.value.keys()].join(','))
    },
  })
  const w = mount(Probe, { global: { provide: { [PAGE_STORE as symbol]: store } } })
  return { w, map: () => map!.value }
}
const ids = (prefix: string, n: number) => Array.from({ length: n }, (_, i) => `${prefix}${i}`)

describe('pageStore', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    vi.useRealTimers()
    unpaired.value = false
  })

  it('store_batches_ids_asked_within_one_window', async () => {
    expect([STORE_FLUSH_MS, STORE_MAX_IDS, STORE_TTL_MS, STORE_MAX_ENTRIES]).toEqual([16, 50, 60_000, 100])
    const t = harness()
    const a = t.store.watch('a')
    await vi.advanceTimersByTimeAsync(5)
    const b = t.store.watch('b')
    await vi.advanceTimersByTimeAsync(5)
    const c = t.store.watch('c')
    expect(a.entry.value).toMatchObject({ loading: true, gone: false })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS - 11)
    expect(t.calls).toHaveLength(0)
    await vi.advanceTimersByTimeAsync(1)
    expect(t.calls.map((c) => c.ids)).toEqual([['a', 'b', 'c']])
    await t.answer(0, 10)
    expect(a.entry.value).toMatchObject({ loading: false, gone: false, preview: { id: 'a', title: 'Title a' } })
    expect(b.entry.value.preview?.id).toBe('b')
    expect(c.entry.value.preview?.id).toBe('c')
    expect(t.store.peek('c')?.preview?.id).toBe('c')
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(1)
  })

  it('store_flushes_at_fifty_ids_and_splits_more', async () => {
    const t = harness()
    for (const id of ids('p', 120)) t.store.watch(id)
    // Two full batches go at once; the rest waits out the window.
    expect(t.calls.map((c) => c.ids.length)).toEqual([50, 50])
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS - 1)
    expect(t.calls).toHaveLength(2)
    await vi.advanceTimersByTimeAsync(1)
    expect(t.calls.map((c) => c.ids.length)).toEqual([50, 50, 20])
    expect(t.calls.flatMap((c) => c.ids)).toEqual(ids('p', 120))
  })

  it('store_dedupes_and_never_double_fetches_an_id', async () => {
    const t = harness()
    t.store.watch('a')
    t.store.watch('a')
    t.store.watch('b')
    t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((c) => c.ids)).toEqual([['a', 'b']])
    // While `a` is in flight, a change and another watcher ask for it again: they wait.
    t.send(5, changed('a'))
    t.store.watch('a')
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(1)
    // The read was taken before the change (seq 3 < 5): one more read, of `a` only.
    await t.answer(0, 3)
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((c) => c.ids)).toEqual([['a', 'b'], ['a']])
    // A read that already includes the change needs no other.
    t.send(7, changed('b'))
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((c) => c.ids)).toEqual([['a', 'b'], ['a'], ['b']])
    t.send(8, changed('b'))
    await t.answer(2, 9)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(3)
  })

  it('store_rereads_watched_entries_on_relevant_events_only', async () => {
    const t = harness()
    t.store.watch('a')
    const b = t.store.watch('b')
    t.store.watch('c')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(0, 10, { session: { a: 's1', b: 's1', c: 's2' } })
    b.release()
    // An unwatched page, an older seq of a watched one, another page, the setting: no read.
    t.send(11, changed('b'))
    t.send(9, changed('a'))
    t.send(12, changed('zzz'))
    t.send(13, { type: 'setting_changed', unattended: true })
    t.send(14, { type: 'session_changed', session: 's9', turn: 'busy' })
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(1)
    // Two newer changes of a watched page: one read.
    t.send(15, changed('a'))
    t.send(16, { type: 'answer_changed', answer: 'x', page: 'a', session: 's1', status: 'held' })
    t.send(17, { type: 'page_pinned', page: 'a', pinned: true })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((c) => c.ids)).toEqual([['a', 'b', 'c'], ['a']])
    await t.answer(1, 17)
    // The owner session's turn and runs: its pages, not the others.
    t.send(18, { type: 'session_changed', session: 's2', turn: 'busy' })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[2]?.ids).toEqual(['c'])
    await t.answer(2, 18, { session: { c: 's2' } })
    t.send(19, { type: 'run_changed', session: 's1', run: 'r', open: true })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[3]?.ids).toEqual(['a'])
    await t.answer(3, 19)
    // A deleted page reads again (it comes back missing); a new boot reads everything watched.
    t.send(20, { type: 'page_deleted', page: 'c', version: 1, session: 's2' })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[4]?.ids).toEqual(['c'])
    await t.answer(4, 20, { missing: ['c'] })
    t.send(1, changed('zzz'), 'b2')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[5]?.ids).toEqual(['a', 'c'])
    expect(t.calls).toHaveLength(6)
  })

  it('store_rereads_watched_entries_on_listening_changed', async () => {
    const t = harness()
    t.store.watch('a')
    t.store.watch('b')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(0, 10, { session: { a: 's1', b: 's2' } })
    // A session that owns neither: no read.
    t.send(11, { type: 'listening_changed', session: 's9' })
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(1)
    // The owner's waits: its page, not the other's.
    t.send(12, { type: 'listening_changed', session: 's2' })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((c) => c.ids)).toEqual([['a', 'b'], ['b']])
  })

  it('store_drops_stale_unwatched_entries', async () => {
    const t = harness()
    const a = t.store.watch('a')
    const b = t.store.watch('b')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(0, 10, { session: { a: 's1', b: 's2' } })
    a.release()
    b.release()
    expect(t.store.peek('a')?.preview?.id).toBe('a')
    t.send(11, changed('a'))
    expect(t.store.peek('a')).toBeUndefined()
    expect(t.store.peek('b')?.preview?.id).toBe('b')
    // An older event leaves it; its owner's newer turn drops it.
    t.send(9, { type: 'page_pinned', page: 'b', pinned: true })
    expect(t.store.peek('b')).toBeDefined()
    t.send(12, { type: 'session_changed', session: 's2', turn: 'busy' })
    expect(t.store.peek('b')).toBeUndefined()
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(1)
    // Watched again, it reads afresh.
    t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[1]?.ids).toEqual(['a'])
  })

  it('store_rereads_all_watched_on_stream_reopen', async () => {
    const t = harness()
    t.store.watch('a')
    t.store.watch('b')
    // Let go before its first read: never read.
    t.store.watch('c').release()
    const d = t.store.watch('d')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[0]?.ids).toEqual(['a', 'b', 'd'])
    await t.answer(0, 10)
    d.release()
    // Unwatched now, and cached until the reopen.
    expect(t.store.peek('d')?.preview?.id).toBe('d')
    t.reopen()
    expect(t.store.peek('d')).toBeUndefined()
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((x) => x.ids)).toEqual([['a', 'b', 'd'], ['a', 'b']])
  })

  it('store_rereads_watched_and_drops_unwatched_on_resync', async () => {
    const t = harness()
    const a = t.store.watch('a')
    t.store.watch('b')
    const c = t.store.watch('c')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(0, 10)
    c.release()
    t.send(11, { type: 'resync' })
    expect(t.store.peek('c')).toBeUndefined()
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((x) => x.ids)).toEqual([['a', 'b', 'c'], ['a', 'b']])
    expect(a.entry.value).toMatchObject({ loading: true, preview: { id: 'a' } })
    // A resync during a read reads once more after it.
    t.send(12, { type: 'resync' })
    await t.answer(1, 12)
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((x) => x.ids)).toEqual([['a', 'b', 'c'], ['a', 'b'], ['a', 'b']])
    expect(t.store.peek('c')).toBeUndefined()
  })

  it('store_marks_missing_pages_gone', async () => {
    const t = harness()
    const a = t.store.watch('a')
    const b = t.store.watch('b')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(0, 10, { missing: ['b'] })
    expect(a.entry.value).toMatchObject({ gone: false, loading: false })
    expect(b.entry.value).toMatchObject({ gone: true, loading: false })
    expect(b.entry.value.preview).toBeUndefined()
    // Published again under its id: read again, and back.
    t.send(11, changed('b'))
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[1]?.ids).toEqual(['b'])
    await t.answer(1, 11)
    expect(b.entry.value).toMatchObject({ gone: false, preview: { id: 'b' } })
    // A page deleted after it was read keeps its last preview and is gone.
    t.send(12, { type: 'page_deleted', page: 'a', version: 1, session: 's1' })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(2, 12, { missing: ['a'] })
    expect(a.entry.value).toMatchObject({ gone: true, preview: { id: 'a' } })
  })

  it('store_401_sets_unpaired', async () => {
    const t = harness()
    unpaired.value = false
    const a = t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.fail(0, new ApiError(401, 'unpaired', 'pair this browser'))
    expect(unpaired.value).toBe(true)
    expect(a.entry.value).toMatchObject({ loading: false, error: { status: 401 } })
    // No retry: it waits for pairing, which reopens the stream.
    await vi.advanceTimersByTimeAsync(10_000)
    expect(t.calls).toHaveLength(1)
    t.reopen()
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls[1]?.ids).toEqual(['a'])
    await t.answer(1, 10)
    expect(unpaired.value).toBe(false)
    expect(a.entry.value.error).toBeUndefined()
  })

  it('store_evicts_after_ttl_and_over_cap_never_watched_ones', async () => {
    const t = harness()
    const a = t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(0, 10)
    a.release()
    await vi.advanceTimersByTimeAsync(STORE_TTL_MS - 1)
    expect(t.store.peek('a')).toBeDefined()
    // Watched again inside the window, it is kept past it.
    const again = t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_TTL_MS * 2)
    expect(t.store.peek('a')).toBeDefined()
    again.release()
    await vi.advanceTimersByTimeAsync(STORE_TTL_MS)
    expect(t.store.peek('a')).toBeUndefined()

    // Over the cap: least recently used unwatched entries go first; watched ones never.
    t.store.watch('w')
    const handles = ids('u', STORE_MAX_ENTRIES).map((id) => t.store.watch(id))
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    for (let i = 1; i < t.calls.length; i++) await t.answer(i, 20)
    for (const h of handles) h.release()
    expect(t.store.peek('u0')).toBeUndefined()
    expect(t.store.peek('w')).toBeDefined()
    for (const id of ids('u', STORE_MAX_ENTRIES).slice(1)) expect(t.store.peek(id), id).toBeDefined()
    // More watched entries than the cap all stay.
    const held = ids('h', STORE_MAX_ENTRIES + 20).map((id) => t.store.watch(id))
    for (const id of ids('h', STORE_MAX_ENTRIES + 20)) expect(t.store.peek(id), id).toBeDefined()
    expect(t.store.peek('w')).toBeDefined()
    expect(t.store.peek('u1')).toBeUndefined()
    expect(held).toHaveLength(STORE_MAX_ENTRIES + 20)
  })

  it('store_retries_network_errors_with_backoff', async () => {
    const t = harness()
    const a = t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    let n = 1
    for (const wait of [1_000, 2_000, 4_000, 5_000, 5_000]) {
      await t.fail(n - 1, n % 2 ? new ApiError(0, 'network', 'down') : new ApiError(503, 'unavailable', 'later'))
      expect(a.entry.value.error).toBeDefined()
      await vi.advanceTimersByTimeAsync(wait + STORE_FLUSH_MS - 1)
      expect(t.calls, `before ${wait} ms`).toHaveLength(n)
      await vi.advanceTimersByTimeAsync(1)
      expect(t.calls, `after ${wait} ms`).toHaveLength(n + 1)
      n += 1
    }
    // A success starts the wait over, and clears the error.
    await t.answer(n - 1, 10)
    expect(a.entry.value).toMatchObject({ loading: false, preview: { id: 'a' } })
    expect(a.entry.value.error).toBeUndefined()
    t.send(11, changed('a'))
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.fail(n, new TypeError('fetch failed'))
    await vi.advanceTimersByTimeAsync(1_000 + STORE_FLUSH_MS)
    expect(t.calls).toHaveLength(n + 2)
    // A refusal other than 5xx doesn't retry; nor does an entry nobody watches.
    await t.fail(n + 1, new ApiError(422, 'invalid_data', 'ids'))
    await vi.advanceTimersByTimeAsync(10_000)
    expect(t.calls).toHaveLength(n + 2)
    const b = t.store.watch('b')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.fail(n + 2, new ApiError(0, 'network', 'down'))
    b.release()
    await vi.advanceTimersByTimeAsync(10_000)
    expect(t.calls).toHaveLength(n + 3)
  })

  it('store_reads_once_when_an_event_comes_during_a_retry_wait', async () => {
    const t = harness()
    t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.fail(0, new ApiError(0, 'network', 'down'))
    // A change during the wait reads it at once; the wait's end reads nothing more.
    t.send(5, changed('a'))
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls).toHaveLength(2)
    await t.answer(1, 5)
    await vi.advanceTimersByTimeAsync(5_000)
    expect(t.calls).toHaveLength(2)
  })

  it('store_marks_invalid_ids_gone_without_asking', async () => {
    const t = harness()
    const longest = 'a'.repeat(64)
    const bad = ['', 'Upper', 'with space', 'under_score', 'a'.repeat(65), 'café', '../x'].map((id) => t.store.watch(id))
    const good = ['ok-1', longest].map((id) => t.store.watch(id))
    for (const h of bad) expect(h.entry.value).toEqual({ loading: false, gone: true })
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    // Only the valid ids are asked for, so one bad id can't fail the batch.
    expect(t.calls.map((c) => c.ids)).toEqual([['ok-1', longest]])
    await t.answer(0, 3)
    for (const h of good) expect(h.entry.value).toMatchObject({ loading: false, gone: false })
    // An event naming a bad id, or a reopen, never asks for it either.
    t.send(4, changed('Upper'))
    t.reopen()
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    for (const call of t.calls.slice(1)) expect(call.ids).toEqual(['ok-1', longest])
    expect(bad[1]!.entry.value).toEqual({ loading: false, gone: true })
  })

  it('store_reads_a_failed_entry_again_when_watched_again', async () => {
    const t = harness()
    const a = t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.fail(0, new ApiError(422, 'invalid_data', 'ids'))
    expect(a.entry.value).toMatchObject({ loading: false, error: { code: 'invalid_data' } })
    await vi.advanceTimersByTimeAsync(10_000)
    expect(t.calls).toHaveLength(1)
    // A second watcher of the failed entry asks for a fresh read.
    const b = t.store.watch('a')
    expect(b.entry.value.loading).toBe(true)
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((c) => c.ids)).toEqual([['a'], ['a']])
    await t.answer(1, 5)
    expect(a.entry.value).toMatchObject({ loading: false, gone: false, preview: { id: 'a' } })
    expect(a.entry.value.error).toBeUndefined()
    // With a retry already waiting, a new watcher doesn't jump the wait.
    t.send(6, changed('a'))
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.fail(2, new ApiError(503, 'unavailable', 'later'))
    t.store.watch('a')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls).toHaveLength(3)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(4)
  })

  it('use_page_preview_releases_on_unmount', async () => {
    const t = harness()
    const id = ref<string | undefined>('a')
    const Probe = defineComponent({
      setup() {
        const entry = usePagePreview(id)
        return () => h('p', entry.value?.preview?.title ?? (entry.value?.loading ? 'loading' : 'none'))
      },
    })
    const w = mount(Probe, { global: { provide: { [PAGE_STORE as symbol]: t.store } } })
    expect(w.text()).toBe('loading')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(0, 10)
    expect(w.text()).toBe('Title a')
    // Another id releases the first.
    id.value = 'b'
    await nextTick()
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    await t.answer(1, 11)
    expect(w.text()).toBe('Title b')
    t.send(12, changed('a'))
    expect(t.store.peek('a')).toBeUndefined()
    // No id, nothing watched.
    id.value = undefined
    await nextTick()
    expect(w.text()).toBe('none')
    id.value = 'b'
    await nextTick()
    expect(w.text()).toBe('Title b')
    // Unmounted: released, so a change drops it rather than reading it again.
    w.unmount()
    t.send(13, changed('b'))
    expect(t.store.peek('b')).toBeUndefined()
    await vi.advanceTimersByTimeAsync(1_000)
    expect(t.calls).toHaveLength(2)
  })

  it('use_page_previews_watches_and_releases_as_ids_change', async () => {
    const t = harness()
    const c = counting(t.store)
    const list = ref<readonly string[]>(['a', 'b'])
    const { w, map } = mountPreviews(c.store, list)
    expect(c.log).toEqual(['+a', '+b'])
    expect([...map().keys()]).toEqual(['a', 'b'])
    expect(map().get('a')).toMatchObject({ loading: true })
    // The first two are read in one batch.
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((x) => x.ids)).toEqual([['a', 'b']])
    await t.answer(0, 10)
    expect(map().get('a')?.preview?.title).toBe('Title a')
    expect(map().get('b')?.preview?.title).toBe('Title b')
    // `a` dropped, `c` gained: `c` is watched before `a` is let go; `b` is kept, not watched again.
    list.value = ['b', 'c']
    await nextTick()
    expect(c.log).toEqual(['+a', '+b', '+c', '-a'])
    expect([...map().keys()]).toEqual(['b', 'c'])
    expect(w.text()).toBe('b,c')
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(t.calls.map((x) => x.ids)).toEqual([['a', 'b'], ['c']])
    await t.answer(1, 11)
    expect(map().get('c')?.preview?.title).toBe('Title c')
    // A change to a watched page shows in the map.
    t.send(12, changed('b'))
    await vi.advanceTimersByTimeAsync(STORE_FLUSH_MS)
    expect(map().get('b')?.loading).toBe(true)
    await t.answer(2, 12)
    expect(map().get('b')).toMatchObject({ loading: false, preview: { id: 'b' } })
    // Unmounted: everything let go.
    w.unmount()
    expect(c.log).toEqual(['+a', '+b', '+c', '-a', '-b', '-c'])
  })

  it('use_page_previews_never_watches_an_id_twice', async () => {
    const t = harness()
    const c = counting(t.store)
    const list = ref<readonly string[]>(['a', 'b', 'a'])
    const { w, map } = mountPreviews(c.store, list)
    expect(c.log).toEqual(['+a', '+b'])
    expect([...map().keys()]).toEqual(['a', 'b'])
    list.value = ['a', 'a']
    await nextTick()
    expect(c.log).toEqual(['+a', '+b', '-b'])
    expect([...map().keys()]).toEqual(['a'])
    // An empty list lets go of everything.
    list.value = []
    await nextTick()
    expect(c.log).toEqual(['+a', '+b', '-b', '-a'])
    expect(map().size).toBe(0)
    w.unmount()
    expect(c.log).toEqual(['+a', '+b', '-b', '-a'])
  })

  it('use_page_store_without_provider_throws_clearly', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    const Bare = defineComponent({
      setup() {
        usePageStore()
        return () => h('p')
      },
    })
    expect(() => mount(Bare)).toThrow(/no page store/i)
    expect(() => usePageStore()).toThrow(/no page store/i)
    const store: PageStore = harness().store
    const Provided = defineComponent({
      setup() {
        return () => h('p', usePageStore() === store ? 'same' : 'other')
      },
    })
    expect(mount(Provided, { global: { provide: { [PAGE_STORE as symbol]: store } } }).text()).toBe('same')
    warn.mockRestore()
  })
})
