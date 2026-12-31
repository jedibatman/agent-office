// Live data: the page list and the open page, kept current from the event
// stream with M1's catch-up rule.
//
// Subscribe, then read: the stream is opened first and every read is taken
// after that, so no change falls between them. Each read carries the
// position (`boot`, `seq`) it was taken at; an event only matters to a view
// if its `seq` is above that view's own read (or its `boot` differs, which
// means the service restarted). Events don't carry enough to patch a view,
// so a relevant event means "read again": at most one read is in flight per
// view, and changes that arrive meanwhile make one more read afterwards
// only if the read in flight didn't already include them. A read that fails
// for a network error or a 5xx is tried again after 1 s, doubling to 5 s.
// A read with no position (the settings) counts every relevant event as
// newer: it may read once too often, never too few times. One change is
// shown without a read: a page you delete from its header leaves the page
// list at once (`dropDeleted`).

import { type Ref, getCurrentScope, onScopeDispose, ref, watch } from 'vue'
import { ApiError, api, unpaired } from './api'
import type { StreamState } from './events'
import { shareEvents } from './share'
import type { Envelope, Event, OwnerStatus, PageSummary, PageWithAnswers, Settings } from './types'

/** `GET /api/pages`. */
export interface Listing {
  boot: string
  seq: number
  pages: PageSummary[]
  waiting: string[]
  /** The owner of every listed page, by session id. */
  sessions: Record<string, OwnerStatus>
}

/**
 * What the page store hears of the event stream: every envelope, and each
 * time the stream opens or reopens (or another tab pairs this browser),
 * when anything read before may have missed a change.
 */
export interface StreamFeed {
  envelope(e: Envelope): void
  opened(): void
}

type Source = (
  onEnvelope: (e: Envelope) => void,
  onState: (s: StreamState) => void,
  onPaired: () => void,
) => () => void

const FIRST_RETRY_MS = 1_000
const LONGEST_RETRY_MS = 5_000
type Request = <T>(method: 'GET' | 'POST', path: string, body?: unknown) => Promise<T>

interface Positioned {
  boot: string
  seq: number
}

/** A read's position, if it carries one. */
function position(value: object): Positioned | undefined {
  const v = value as Partial<Positioned>
  return typeof v.boot === 'string' && typeof v.seq === 'number' ? { boot: v.boot, seq: v.seq } : undefined
}

interface TrackerOptions<T> {
  load: () => Promise<T>
  /** Whether an event changes what this view shows. */
  relevant: (e: Event) => boolean
  onValue: (value: T) => void
  onError: (error: ApiError) => void
  /** Sees every envelope first, before the catch-up rule. */
  observe?: (e: Envelope) => void
}

/** What the live views hold of each tracker. */
interface Tracked {
  read(): Promise<void>
  envelope(e: Envelope): void
  close(): void
}

/** Keeps one read current: reads on request, and again when a newer event arrives. */
class Tracker<T extends object> implements Tracked {
  private value: T | undefined
  private cycle: Promise<void> | undefined
  private inFlight = false
  private again = false
  private buffered: Envelope[] = []
  private closed = false
  private retryTimer: ReturnType<typeof setTimeout> | undefined
  private retryWait = FIRST_RETRY_MS

  constructor(private readonly opts: TrackerOptions<T>) {}

  /** Reads now, or once more after the read in flight. Resolves when the view is current. */
  read(): Promise<void> {
    this.cancelRetry()
    if (this.inFlight) {
      this.again = true
      return this.cycle ?? Promise.resolve()
    }
    this.cycle = this.run()
    return this.cycle
  }

  private async run(): Promise<void> {
    this.inFlight = true
    try {
      let again = true
      while (again && !this.closed) {
        this.again = false
        this.buffered = []
        try {
          const value = await this.opts.load()
          if (this.closed) return
          this.value = value
          this.retryWait = FIRST_RETRY_MS
          this.opts.onValue(value)
          again = this.again || this.buffered.some((e) => this.newer(e, value))
        } catch (error) {
          if (this.closed) return
          const err = asApiError(error)
          // What was read is gone: after a restart, any event would count as newer than it (reload-after-update D9).
          if (err.code === 'not_found') this.value = undefined
          this.opts.onError(err)
          // A change that came in during the failed read is still unread, so
          // it reads again (a 404 just before the page was published, say).
          const known = this.value
          again = this.again || this.buffered.some((e) => (known ? this.newer(e, known) : this.opts.relevant(e.event)))
          // The service was unreachable or failed: what changed is still unread.
          if (!again && (err.status === 0 || err.status >= 500)) this.scheduleRetry()
        }
      }
    } finally {
      this.inFlight = false
    }
  }

  /** Whether `e` is a change the read `value` doesn't include. */
  private newer(e: Envelope, value: T): boolean {
    const at = position(value)
    if (!at) return this.opts.relevant(e.event)
    return e.boot !== at.boot || (this.opts.relevant(e.event) && e.seq > at.seq)
  }

  envelope(e: Envelope): void {
    if (this.closed) return
    this.opts.observe?.(e)
    if (e.event.type === 'resync') {
      void this.read()
    } else if (this.inFlight) {
      this.buffered.push(e)
    } else if (this.value ? this.newer(e, this.value) : this.opts.relevant(e.event)) {
      void this.read()
    }
  }

  close(): void {
    this.closed = true
    this.cancelRetry()
  }

  private scheduleRetry(): void {
    const wait = this.retryWait
    this.retryWait = Math.min(wait * 2, LONGEST_RETRY_MS)
    this.retryTimer = setTimeout(() => {
      this.retryTimer = undefined
      void this.read()
    }, wait)
  }

  private cancelRetry(): void {
    if (this.retryTimer !== undefined) clearTimeout(this.retryTimer)
    this.retryTimer = undefined
  }
}

function asApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error
  return new ApiError(0, 'network', error instanceof Error ? error.message : 'request failed')
}

/** Calls `fn` when the current effect scope (a component, say) ends. */
function onDispose(fn: () => void): void {
  if (getCurrentScope()) onScopeDispose(fn)
}

/** The live views over an event source and a request function (the real ones, or a test's). */
export function createLive(source: Source, request: Request) {
  const listing = ref<Listing>()
  // Unknown counts as up: a tab that joins after the stream opened hears
  // nothing until the next change of state.
  const connected = ref(true)
  const trackers = new Set<Tracked>()
  const openListeners = new Set<() => void>()
  const feeds = new Set<StreamFeed>()
  let started = false

  function start(): void {
    if (started) return
    started = true
    source(
      (e) => {
        for (const t of [...trackers]) t.envelope(e)
        for (const f of [...feeds]) f.envelope(e)
      },
      (state) => {
        if (state === 'open') {
          connected.value = true
          for (const t of [...trackers]) void t.read()
          for (const f of [...feeds]) f.opened()
          for (const fn of [...openListeners]) fn()
        } else if (state === 'down') {
          connected.value = false
        } else {
          unpaired.value = true
        }
      },
      () => {
        // Another tab paired this browser: a Not Paired tab can now read.
        for (const t of [...trackers]) void t.read()
        for (const f of [...feeds]) f.opened()
      },
    )
  }

  function track<T extends object>(opts: TrackerOptions<T>): Tracker<T> {
    const t = new Tracker(opts)
    trackers.add(t)
    void t.read()
    return t
  }

  function untrack(t: Tracked | undefined): void {
    if (!t) return
    t.close()
    trackers.delete(t)
  }

  /**
   * Pages deleted from this tab that a listing may still show, by id, with
   * the last version each had: a page published again under the id is newer.
   */
  const dropped = new Map<string, number>()

  function withoutDropped(value: Listing): Listing {
    const isDropped = (p: PageSummary) => p.version <= (dropped.get(p.id) ?? 0)
    const gone = new Set(value.pages.filter(isDropped).map((p) => p.id))
    if (gone.size === 0) return value
    return {
      ...value,
      pages: value.pages.filter((p) => !gone.has(p.id)),
      waiting: value.waiting.filter((id) => !gone.has(id)),
    }
  }

  /**
   * Takes a page you deleted out of the listing now, rather than at the next
   * read: a list opened in between would show it, and hold it there while
   * the pointer rests on a row.
   */
  function dropDeleted(id: string, lastVersion: number): void {
    dropped.set(id, lastVersion)
    if (listing.value) listing.value = withoutDropped(listing.value)
  }

  let listingTracker: Tracker<Listing> | undefined
  let listingUsers = 0

  /** The page list and Waiting on You, shared by every component that asks. */
  function useListing(): { listing: Ref<Listing | undefined>; connected: Ref<boolean>; unpaired: Ref<boolean> } {
    start()
    listingUsers += 1
    listingTracker ??= track<Listing>({
      load: () => request<Listing>('GET', '/api/pages'),
      // Rows show each page, its pin, and its owner's turn, open run and
      // whether it listens; the setting changes none of them. A session
      // that owns no listed page changes no row: its first page arrives as
      // `page_changed`.
      relevant: (e) =>
        e.type === 'page_changed' ||
        e.type === 'answer_changed' ||
        e.type === 'page_deleted' ||
        e.type === 'page_pinned' ||
        ((e.type === 'session_changed' || e.type === 'run_changed' || e.type === 'listening_changed') &&
          (listing.value === undefined || Object.hasOwn(listing.value.sessions, e.session))),
      onValue: (value) => {
        listing.value = withoutDropped(value)
        // Reads come one at a time: once one lacks the deleted page, no later one is older than the delete.
        for (const [id, version] of dropped) {
          if (!value.pages.some((p) => p.id === id && p.version <= version)) dropped.delete(id)
        }
      },
      onError: () => {
        // A 401 has set `unpaired`; anything else waits for the next change or reconnect.
      },
    })
    onDispose(() => {
      listingUsers -= 1
      if (listingUsers === 0) {
        untrack(listingTracker)
        listingTracker = undefined
      }
    })
    return { listing, connected, unpaired }
  }

  /** One page with its answers, read again whenever it or its answers change. */
  function usePage(id: Ref<string>): {
    page: Ref<PageWithAnswers | undefined>
    newestVersion: Ref<number>
    reload(): Promise<void>
    error: Ref<ApiError | undefined>
  } {
    start()
    const page = ref<PageWithAnswers>()
    const newestVersion = ref(0)
    const error = ref<ApiError>()
    let tracker: Tracker<PageWithAnswers> | undefined

    const attach = (pageId: string) => {
      untrack(tracker)
      page.value = undefined
      newestVersion.value = 0
      error.value = undefined
      // A delete reads the page again too: the 404 that follows shows it gone.
      // An agent reply shows only here, under its message, never in the list.
      // A run of the page's owner session opening or closing, or the
      // setting changing, changes its unattended status; the owner's turn,
      // and whether it listens, change its indicator. A pin shows only in
      // the list. Once told the page doesn't exist, only an event about the
      // page itself reads it again.
      const mine = (e: Event) =>
        ((e.type === 'page_changed' ||
          e.type === 'answer_changed' ||
          e.type === 'page_deleted' ||
          e.type === 'reply_added') &&
          e.page === pageId) ||
        ((e.type === 'run_changed' || e.type === 'session_changed' || e.type === 'listening_changed') &&
          page.value !== undefined &&
          e.session === page.value.session) ||
        (e.type === 'setting_changed' && error.value?.code !== 'not_found')
      tracker = track<PageWithAnswers>({
        load: () => request<PageWithAnswers>('GET', `/api/pages/${encodeURIComponent(pageId)}`),
        relevant: mine,
        observe: (e) => {
          if (e.event.type === 'page_changed' && e.event.page === pageId) {
            newestVersion.value = Math.max(newestVersion.value, e.event.version)
          }
        },
        onValue: (value) => {
          page.value = value
          error.value = undefined
          newestVersion.value = Math.max(newestVersion.value, value.version)
        },
        onError: (err) => {
          error.value = err
          if (err.code === 'not_found') page.value = undefined
        },
      })
    }

    watch(id, attach, { immediate: true })
    onDispose(() => {
      untrack(tracker)
      tracker = undefined
    })
    return {
      page,
      newestVersion,
      reload: () => tracker?.read() ?? Promise.resolve(),
      error,
    }
  }

  /** The settings, read again when they change; `reload` reads them now (on refocus, say). */
  function useSettings(): {
    settings: Ref<Settings | undefined>
    reload(): Promise<void>
    error: Ref<ApiError | undefined>
  } {
    start()
    const settings = ref<Settings>()
    const error = ref<ApiError>()
    const tracker = track<Settings>({
      load: () => request<Settings>('GET', '/api/settings'),
      relevant: (e) => e.type === 'setting_changed' || e.type === 'ask_on_pages_changed',
      onValue: (value) => {
        settings.value = value
        error.value = undefined
      },
      onError: (err) => {
        error.value = err
      },
    })
    onDispose(() => untrack(tracker))
    return { settings, reload: () => tracker.read(), error }
  }

  /** Calls `fn` each time the event stream opens (or reopens). Returns a function that stops it. */
  function onStreamOpen(fn: () => void): () => void {
    openListeners.add(fn)
    return () => openListeners.delete(fn)
  }

  /** Hands `feed` the stream (opening it if need be). Returns a function that stops it. */
  function subscribe(feed: StreamFeed): () => void {
    start()
    feeds.add(feed)
    return () => feeds.delete(feed)
  }

  return { connected, useListing, dropDeleted, usePage, useSettings, onStreamOpen, subscribe }
}

const live = createLive(shareEvents, api)

/** The event stream is up, as far as this tab knows. */
export const connected = live.connected
/** The page list and Waiting on You, live. */
export const useListing = live.useListing
/** Takes a page you deleted out of the page list at once. */
export const dropDeleted = live.dropDeleted
/** One page and its answers, live. */
export const usePage = live.usePage
/** The settings, live. */
export const useSettings = live.useSettings
/** Runs a callback each time the event stream opens: the outbox retries then, and the tab looks for a newer web app. */
export const onStreamOpen = live.onStreamOpen
/** The event stream for the page store: every envelope, and each (re)open. */
export const subscribe = live.subscribe
