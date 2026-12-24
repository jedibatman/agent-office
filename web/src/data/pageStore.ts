// The page store (add-visual-identity D10): previews of pages, shared by every
// component that shows one, read in batches through `POST /api/page-previews`.
//
// Components watch an id and release it when done. Ids asked for are queued
// and go as one request 16 ms after the first, or at once at 50. An id is
// read at most once at a time: asked for again while its read is out, it is
// read once more afterwards. Each entry keeps the position (`boot`, `seq`)
// its read was taken at and follows the event stream with the catch-up rule
// `live.ts` uses: an event that names its page, or its owner session, with
// a newer `seq` (or another `boot`) makes it stale. A stale entry someone
// watches is read again; one nobody watches is dropped. A stream reopen or
// a `resync` reads every watched entry again and drops the rest. Entries
// nobody watches stay 60 s, and at most 100 entries are kept (least recently
// used out first; a watched entry is never dropped). A network error or a
// 5xx tries again after 1 s, doubling to 5 s; a 401 marks the browser
// unpaired and waits for the stream to reopen; any other refusal is read
// again when someone watches the entry anew. An id that can't be a page id
// is never asked for (one would fail the whole batch): it is gone at once.

import { type InjectionKey, type Ref, shallowRef } from 'vue'
import { ApiError, unpaired } from '../api'
import type { StreamFeed } from '../live'
import type { Envelope, Event, PagePreview, PreviewsReply } from '../types'

export const STORE_FLUSH_MS = 16
export const STORE_MAX_IDS = 50
export const STORE_TTL_MS = 60_000
export const STORE_MAX_ENTRIES = 100
const FIRST_RETRY_MS = 1_000
const LONGEST_RETRY_MS = 5_000

/** What the store knows of one page. */
export interface PreviewEntry {
  /** The last preview read; kept while a newer read is on its way, and after the page is gone. */
  readonly preview?: PagePreview
  /** A read is queued or on its way. */
  readonly loading: boolean
  /** Why the last read failed; cleared by the next one that works. */
  readonly error?: ApiError
  /** The last read found no such page. */
  readonly gone: boolean
}

/** One watcher's hold on an entry. */
export interface PreviewHandle {
  readonly entry: Readonly<Ref<PreviewEntry>>
  /** Lets go of the entry (once; later calls do nothing). */
  release(): void
}

export interface PageStore {
  /** Watches a page: reads it if need be and keeps it current until released. */
  watch(id: string): PreviewHandle
  /** What the store holds for a page, without watching or reading it. */
  peek(id: string): PreviewEntry | undefined
}

export interface PageStoreOptions {
  /** Reads up to 50 previews in one request. */
  request: (ids: string[]) => Promise<PreviewsReply>
  /** The event stream (`live.ts`'s `subscribe`). Called on the first watch. */
  subscribe: (feed: StreamFeed) => () => void
  now?: () => number
}

/** The service's page id rule (`PageId::parse`): 1 to 64 of a-z, 0-9 and '-'. */
const PAGE_ID = /^[a-z0-9-]{1,64}$/

/** Whether `id` can name a page; the service refuses a batch holding any id that can't. */
export function validPageId(id: string): boolean {
  return PAGE_ID.test(id)
}

/** The store components get with `usePageStore()`; `main.ts` provides it. */
export const PAGE_STORE: InjectionKey<PageStore> = Symbol('page store')

interface Slot {
  readonly id: string
  readonly value: Ref<PreviewEntry>
  watchers: number
  /** The position of the last read that landed. */
  at?: { boot: string; seq: number }
  /** The page's owner session, from the last preview read. */
  owner?: string
  queued: boolean
  /** Asked for again while its read was out. */
  again: boolean
  /** Events that came while its read was out. */
  buffered: Envelope[]
  /** When the last watcher let go. */
  releasedAt?: number
}

function asApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error
  return new ApiError(0, 'network', error instanceof Error ? error.message : 'request failed')
}

/** Whether an event is about this entry's page or its owner session. */
function names(slot: Slot, e: Event): boolean {
  switch (e.type) {
    case 'page_changed':
    case 'answer_changed':
    case 'page_deleted':
    case 'page_pinned':
      return e.page === slot.id
    case 'session_changed':
    case 'run_changed':
    case 'listening_changed':
      return slot.owner !== undefined && e.session === slot.owner
    default:
      return false
  }
}

/** Whether `e` is a change the entry's last read doesn't include. */
function stale(slot: Slot, e: Envelope): boolean {
  if (!slot.at) return names(slot, e.event)
  return e.boot !== slot.at.boot || (e.seq > slot.at.seq && names(slot, e.event))
}

/** Makes the store. It lives as long as the app; its first watch subscribes it to the event stream. */
export function createPageStore({ request, subscribe, now = Date.now }: PageStoreOptions): PageStore {
  /** In least recently used order: a watch or release moves an entry to the end. */
  const slots = new Map<string, Slot>()
  /** Ids waiting for the next request, in the order asked. */
  const queue: string[] = []
  /** Ids whose read is out (an entry dropped meanwhile included). */
  const inFlight = new Set<string>()
  /** Ids to read again when the retry wait ends. */
  const retrying = new Set<string>()
  let flushTimer: ReturnType<typeof setTimeout> | undefined
  let retryTimer: ReturnType<typeof setTimeout> | undefined
  let sweepTimer: ReturnType<typeof setTimeout> | undefined
  let retryWait = FIRST_RETRY_MS
  let subscribed = false

  const set = (slot: Slot, entry: PreviewEntry) => {
    slot.value.value = entry
  }

  function drop(slot: Slot): void {
    if (slots.get(slot.id) !== slot) return
    slots.delete(slot.id)
    if (slot.queued) queue.splice(queue.indexOf(slot.id), 1)
    slot.queued = false
  }

  function touch(slot: Slot): void {
    slots.delete(slot.id)
    slots.set(slot.id, slot)
  }

  function enqueue(slot: Slot): void {
    // Never asked for: it stays gone, whatever event or reopen names it.
    if (!validPageId(slot.id)) return
    // Read now: a retry wait under way needn't read it again.
    retrying.delete(slot.id)
    if (!slot.value.value.loading) set(slot, { ...slot.value.value, loading: true })
    if (inFlight.has(slot.id)) {
      slot.again = true
      return
    }
    if (slot.queued) return
    slot.queued = true
    queue.push(slot.id)
    if (queue.length >= STORE_MAX_IDS) flush()
    else flushTimer ??= setTimeout(flush, STORE_FLUSH_MS)
  }

  function flush(): void {
    if (flushTimer !== undefined) clearTimeout(flushTimer)
    flushTimer = undefined
    while (queue.length > 0) {
      const ids = queue.splice(0, STORE_MAX_IDS)
      for (const id of ids) {
        const slot = slots.get(id)
        if (slot) {
          slot.queued = false
          slot.again = false
          slot.buffered = []
        }
        inFlight.add(id)
      }
      void read(ids)
    }
  }

  async function read(ids: string[]): Promise<void> {
    let reply: PreviewsReply
    try {
      reply = await request(ids)
    } catch (error) {
      failed(ids, asApiError(error))
      return
    }
    unpaired.value = false
    retryWait = FIRST_RETRY_MS
    const found = new Map(reply.pages.map((p) => [p.id, p]))
    for (const id of ids) {
      inFlight.delete(id)
      const slot = slots.get(id)
      if (!slot) continue
      slot.at = { boot: reply.boot, seq: reply.seq }
      const preview = found.get(id)
      if (preview) {
        slot.owner = preview.session
        set(slot, { preview, loading: false, gone: false })
      } else {
        // Missing (or, against the route's promise, left out): gone.
        set(slot, { preview: slot.value.value.preview, loading: false, gone: true })
      }
      settle(slot)
    }
  }

  function failed(ids: string[], error: ApiError): void {
    if (error.status === 401) unpaired.value = true
    const retry = error.status === 0 || error.status >= 500
    for (const id of ids) {
      inFlight.delete(id)
      const slot = slots.get(id)
      if (!slot) continue
      set(slot, { ...slot.value.value, loading: false, error })
      // A read is only made when the entry is new or stale: unread, nobody needs it.
      if (slot.watchers === 0) {
        drop(slot)
        continue
      }
      // A change that came in meanwhile is still unread: read again now.
      if (!settle(slot) && retry) retrying.add(id)
    }
    if (retrying.size > 0 && retryTimer === undefined) {
      const wait = retryWait
      retryWait = Math.min(wait * 2, LONGEST_RETRY_MS)
      retryTimer = setTimeout(() => {
        retryTimer = undefined
        const ids = [...retrying]
        retrying.clear()
        for (const id of ids) {
          const slot = slots.get(id)
          if (slot && slot.watchers > 0) enqueue(slot)
        }
      }, wait)
    }
  }

  /** After a read: reads again, or drops, an entry that changed while it was out. Whether it did. */
  function settle(slot: Slot): boolean {
    const changed = slot.again || slot.buffered.some((e) => stale(slot, e))
    slot.again = false
    slot.buffered = []
    if (!changed) return false
    if (slot.watchers > 0) enqueue(slot)
    else drop(slot)
    return true
  }

  /** Reads every watched entry again and drops the rest. */
  function refreshAll(): void {
    for (const slot of [...slots.values()]) {
      if (slot.watchers > 0) enqueue(slot)
      else drop(slot)
    }
  }

  const feed: StreamFeed = {
    envelope(e) {
      if (e.event.type === 'resync') {
        refreshAll()
        return
      }
      for (const slot of [...slots.values()]) {
        if (inFlight.has(slot.id)) slot.buffered.push(e)
        else if (!slot.queued && stale(slot, e)) {
          if (slot.watchers > 0) enqueue(slot)
          else drop(slot)
        }
      }
    },
    opened: refreshAll,
  }

  /** Drops the least recently used unwatched entries while there are too many. */
  function trim(): void {
    for (const slot of [...slots.values()]) {
      if (slots.size <= STORE_MAX_ENTRIES) return
      if (slot.watchers === 0) drop(slot)
    }
  }

  function sweep(): void {
    sweepTimer = undefined
    const t = now()
    let next = Infinity
    for (const slot of [...slots.values()]) {
      if (slot.watchers > 0 || slot.releasedAt === undefined) continue
      const end = slot.releasedAt + STORE_TTL_MS
      if (end <= t) drop(slot)
      else next = Math.min(next, end)
    }
    if (next !== Infinity) sweepTimer = setTimeout(sweep, next - t)
  }

  function release(slot: Slot): void {
    slot.watchers -= 1
    if (slot.watchers > 0) return
    touch(slot)
    // Not yet read, or its last read failed: nothing worth keeping.
    if (slot.queued || slot.value.value.error) {
      drop(slot)
      return
    }
    slot.releasedAt = now()
    sweepTimer ??= setTimeout(sweep, STORE_TTL_MS)
    trim()
  }

  function watch(id: string): PreviewHandle {
    if (!subscribed) {
      subscribed = true
      subscribe(feed)
    }
    let slot = slots.get(id)
    if (slot) {
      touch(slot)
      slot.watchers += 1
      slot.releasedAt = undefined
      // Its last read was refused and no retry is waiting: this watcher asks again.
      if (slot.value.value.error && !retrying.has(id)) enqueue(slot)
    } else {
      const fresh: Slot = {
        id,
        value: shallowRef<PreviewEntry>({ loading: false, gone: !validPageId(id) }),
        watchers: 1,
        queued: false,
        again: false,
        buffered: [],
      }
      slots.set(id, fresh)
      enqueue(fresh)
      trim()
      slot = fresh
    }
    const held = slot
    let released = false
    return {
      entry: held.value,
      release() {
        if (released) return
        released = true
        release(held)
      },
    }
  }

  function peek(id: string): PreviewEntry | undefined {
    return slots.get(id)?.value.value
  }

  return { watch, peek }
}
