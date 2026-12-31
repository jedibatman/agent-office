import { afterEach, describe, expect, it, vi } from 'vitest'
import { effectScope, ref } from 'vue'
import { ApiError } from './api'
import type { StreamState } from './events'
import { createLive, type Listing } from './live'
import type { Envelope, Event, PageWithAnswers } from './types'

/** A read the test answers by hand. */
interface Pending {
  path: string
  resolve: (value: unknown) => void
  reject: (error: unknown) => void
}

/** A fake event source and request function, driven by the test. */
function harness() {
  let onEnvelope: (e: Envelope) => void = () => {}
  let onState: (s: StreamState) => void = () => {}
  let onPaired: () => void = () => {}
  const reads: Pending[] = []
  const live = createLive(
    (envelope, state, paired) => {
      onEnvelope = envelope
      onState = state
      onPaired = paired
      return () => {}
    },
    <T>(_method: 'GET' | 'POST', path: string) =>
      new Promise<T>((resolve, reject) => reads.push({ path, resolve: resolve as (v: unknown) => void, reject })),
  )
  const scope = effectScope()
  return {
    live,
    scope,
    reads,
    send: (e: Envelope) => onEnvelope(e),
    state: (s: StreamState) => onState(s),
    paired: () => onPaired(),
    /** Fails the oldest unanswered read of `path`. */
    fail(path: string, error: unknown) {
      const i = reads.findIndex((r) => r.path === path)
      expect(i, `a read of ${path}`).toBeGreaterThanOrEqual(0)
      reads.splice(i, 1)[0]?.reject(error)
    },
    /** Answers the oldest unanswered read of `path`. */
    answer(path: string, value: unknown) {
      const i = reads.findIndex((r) => r.path === path)
      expect(i, `a read of ${path}`).toBeGreaterThanOrEqual(0)
      reads.splice(i, 1)[0]?.resolve(value)
    },
    count: (path: string) => reads.filter((r) => r.path === path).length,
  }
}

const flush = () => new Promise((r) => setTimeout(r, 0))

function listing(seq: number, boot = 'b1', titles: string[] = []): Listing {
  return {
    boot,
    seq,
    pages: titles.map((title, i) => ({
      id: `p${i}`,
      page_type: 'checks',
      title,
      session: 's',
      version: 1,
      revision: 1,
      closed: false,
      created_ms: i,
      updated_ms: i,
      pinned_ms: null,
      held: 0,
      claimed: 0,
    })),
    waiting: [],
    sessions: { s: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null } },
  }
}

function page(id: string, version: number, seq: number, boot = 'b1'): PageWithAnswers {
  return {
    id,
    page_type: 'checks',
    title: `Page ${id}`,
    session: 's',
    version,
    data: {},
    state: {},
    revision: 1,
    created_ms: 0,
    updated_ms: 0,
    unattended_requested_version: null,
    unattended_requested: false,
    unattended: { requested: false, setting_on: false, run: null },
    owner: { label: 'alpha', turn: 'idle', last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null },
    boot,
    seq,
    answers: [],
    replies: [],
  }
}

function changed(id: string, version: number): Event {
  return { type: 'page_changed', page: id, version, revision: 1, session: 's' }
}

describe('live catch-up', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it('applies_only_events_after_snapshot_seq', async () => {
    const h = harness()
    const { listing: view } = h.scope.run(() => h.live.useListing())!
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    // An event arrives while the read is in flight, at or below the read's seq.
    h.send({ boot: 'b1', seq: 5, event: changed('p0', 1) })
    h.answer('/api/pages', listing(5, 'b1', ['One']))
    await flush()
    expect(view.value?.pages[0]?.title).toBe('One')
    expect(h.count('/api/pages')).toBe(0)
    // Old events are already in the read.
    h.send({ boot: 'b1', seq: 4, event: changed('p0', 1) })
    h.send({ boot: 'b1', seq: 5, event: changed('p0', 1) })
    await flush()
    expect(h.count('/api/pages')).toBe(0)
    // A newer one is not.
    h.send({ boot: 'b1', seq: 6, event: changed('p0', 2) })
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    h.scope.stop()
  })

  it('new_boot_triggers_reread', async () => {
    const h = harness()
    h.scope.run(() => h.live.useListing())
    await flush()
    h.answer('/api/pages', listing(9))
    await flush()
    // A restarted service counts from 1 again under a new boot.
    h.send({ boot: 'b2', seq: 1, event: changed('p0', 2) })
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    h.scope.stop()
  })

  it('resync_triggers_reread', async () => {
    const h = harness()
    h.scope.run(() => h.live.useListing())
    await flush()
    h.answer('/api/pages', listing(3))
    await flush()
    h.send({ boot: 'b1', seq: 3, event: { type: 'resync' } })
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    h.answer('/api/pages', listing(3))
    await flush()
    // So does a reconnect.
    h.state('down')
    h.state('open')
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    h.scope.stop()
  })

  it('coalesces_rereads_to_one_in_flight', async () => {
    const h = harness()
    const { listing: view } = h.scope.run(() => h.live.useListing())!
    await flush()
    h.answer('/api/pages', listing(1))
    await flush()
    h.send({ boot: 'b1', seq: 2, event: changed('p0', 2) })
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    // More changes while that read is in flight start no second read yet.
    h.send({ boot: 'b1', seq: 3, event: changed('p0', 3) })
    h.send({ boot: 'b1', seq: 4, event: changed('p1', 1) })
    h.send({ boot: 'b1', seq: 5, event: changed('p1', 2) })
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    // The read saw up to seq 3; seq 4 and 5 need exactly one more read.
    h.answer('/api/pages', listing(3))
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    h.answer('/api/pages', listing(5, 'b1', ['Latest']))
    await flush()
    expect(h.count('/api/pages')).toBe(0)
    expect(view.value?.seq).toBe(5)
    h.scope.stop()
  })

  it('tracks_newest_version_from_events', async () => {
    const h = harness()
    const id = ref('p1')
    const view = h.scope.run(() => h.live.usePage(id))!
    await flush()
    h.answer('/api/pages/p1', page('p1', 2, 10))
    await flush()
    expect(view.page.value?.version).toBe(2)
    expect(view.newestVersion.value).toBe(2)
    // Another page's change is not this page's.
    h.send({ boot: 'b1', seq: 11, event: changed('p2', 7) })
    await flush()
    expect(view.newestVersion.value).toBe(2)
    expect(h.count('/api/pages/p1')).toBe(0)
    // This page's change raises the newest version at once, before the read returns.
    h.send({ boot: 'b1', seq: 12, event: changed('p1', 3) })
    await flush()
    expect(view.newestVersion.value).toBe(3)
    expect(view.page.value?.version).toBe(2)
    expect(h.count('/api/pages/p1')).toBe(1)
    h.answer('/api/pages/p1', page('p1', 3, 12))
    await flush()
    expect(view.page.value?.version).toBe(3)
    h.scope.stop()
  })

  it('retries_failed_reread_with_backoff', async () => {
    vi.useFakeTimers()
    const h = harness()
    const id = ref('p1')
    const view = h.scope.run(() => h.live.usePage(id))!
    await vi.advanceTimersByTimeAsync(0)
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await vi.advanceTimersByTimeAsync(0)
    // The page changes, and the read for it fails: retried after 1 s, 2 s, 4 s, then 5 s.
    h.send({ boot: 'b1', seq: 2, event: changed('p1', 2) })
    for (const wait of [1000, 2000, 4000, 5000]) {
      await vi.advanceTimersByTimeAsync(0)
      h.fail('/api/pages/p1', new ApiError(0, 'network', 'down'))
      await vi.advanceTimersByTimeAsync(wait - 1)
      expect(h.count('/api/pages/p1'), `before ${wait} ms`).toBe(0)
      await vi.advanceTimersByTimeAsync(1)
      expect(h.count('/api/pages/p1'), `at ${wait} ms`).toBe(1)
    }
    h.fail('/api/pages/p1', new ApiError(503, 'http_503', 'busy'))
    await vi.advanceTimersByTimeAsync(5000)
    h.answer('/api/pages/p1', page('p1', 2, 2))
    await vi.advanceTimersByTimeAsync(0)
    expect(view.page.value?.version).toBe(2)
    expect(view.error.value).toBeUndefined()

    // A refusal (4xx) is not retried.
    h.send({ boot: 'b1', seq: 3, event: changed('p1', 3) })
    await vi.advanceTimersByTimeAsync(0)
    h.fail('/api/pages/p1', new ApiError(404, 'not_found', 'gone'))
    await vi.advanceTimersByTimeAsync(60_000)
    expect(h.count('/api/pages/p1')).toBe(0)

    // Closing cancels a pending retry.
    h.send({ boot: 'b1', seq: 4, event: changed('p1', 4) })
    await vi.advanceTimersByTimeAsync(0)
    h.fail('/api/pages/p1', new ApiError(0, 'network', 'down'))
    await vi.advanceTimersByTimeAsync(0)
    h.scope.stop()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(h.count('/api/pages/p1')).toBe(0)
  })

  it('failed_read_keeps_buffered_change', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.usePage(ref('p1')))!
    await flush()
    // The page is published while the first read is in flight, and that read
    // was taken just before: 404. The change it missed is read at once.
    h.send({ boot: 'b1', seq: 1, event: changed('p1', 1) })
    h.fail('/api/pages/p1', new ApiError(404, 'not_found', 'gone'))
    await flush()
    expect(h.count('/api/pages/p1')).toBe(1)
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    expect(view.page.value?.version).toBe(1)
    expect(view.error.value).toBeUndefined()
    // Another page's change, buffered the same way, reads nothing.
    h.send({ boot: 'b1', seq: 2, event: changed('p1', 2) })
    await flush()
    h.send({ boot: 'b1', seq: 3, event: changed('p2', 1) })
    h.fail('/api/pages/p1', new ApiError(403, 'forbidden', 'no'))
    await flush()
    expect(h.count('/api/pages/p1')).toBe(0)
    h.scope.stop()
  })

  it('page_deleted_rereads_open_page', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.usePage(ref('p1')))!
    await flush()
    h.answer('/api/pages/p1', page('p1', 3, 4))
    await flush()
    expect(view.page.value?.version).toBe(3)
    // The page is deleted: read again, and the 404 leaves no page shown.
    h.send({ boot: 'b1', seq: 5, event: { type: 'page_deleted', page: 'p1', version: 3, session: 's' } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(1)
    h.fail('/api/pages/p1', new ApiError(404, 'not_found', 'not_found'))
    await flush()
    expect(view.page.value).toBeUndefined()
    expect(view.error.value?.code).toBe('not_found')
    h.scope.stop()
  })

  /** A tab whose page was deleted before a restart, once it has been told so. */
  async function toldItIsGone() {
    const h = harness()
    const view = h.scope.run(() => h.live.usePage(ref('p1')))!
    await flush()
    h.answer('/api/pages/p1', page('p1', 1, 5, 'b1'))
    await flush()
    // The service restarts without the page: the stream reopens, and the tab reads it again.
    h.state('down')
    h.state('open')
    await flush()
    h.fail('/api/pages/p1', new ApiError(404, 'not_found', 'gone'))
    await flush()
    expect(view.error.value?.code).toBe('not_found')
    return { h, view }
  }

  it('deleted_page_is_not_read_for_other_pages', async () => {
    const { h } = await toldItIsGone()
    h.send({ boot: 'b2', seq: 1, event: changed('p2', 1) })
    h.send({ boot: 'b2', seq: 2, event: changed('p2', 2) })
    h.send({ boot: 'b2', seq: 3, event: { type: 'setting_changed', unattended: true } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(0)
    // The stream opening again is a reason to look.
    h.state('open')
    await flush()
    expect(h.count('/api/pages/p1')).toBe(1)
    h.scope.stop()
  })

  it('deleted_page_comes_back_when_published_again', async () => {
    const { h, view } = await toldItIsGone()
    h.send({ boot: 'b2', seq: 1, event: changed('p2', 1) })
    h.send({ boot: 'b2', seq: 2, event: changed('p1', 1) })
    await flush()
    h.answer('/api/pages/p1', page('p1', 1, 2, 'b2'))
    await flush()
    expect(view.page.value?.id).toBe('p1')
    expect(view.error.value).toBeUndefined()
    h.scope.stop()
  })

  it('page_deleted_for_other_page_is_ignored', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.usePage(ref('p1')))!
    await flush()
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    h.send({ boot: 'b1', seq: 2, event: { type: 'page_deleted', page: 'p2', version: 1, session: 's' } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(0)
    expect(view.page.value?.version).toBe(1)
    h.scope.stop()
  })

  it('pairing_rereads_every_view', async () => {
    const h = harness()
    h.scope.run(() => {
      h.live.useListing()
      h.live.usePage(ref('p1'))
    })
    await flush()
    h.answer('/api/pages', listing(1))
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    h.paired()
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    expect(h.count('/api/pages/p1')).toBe(1)
    h.scope.stop()
  })

  it('stream_open_calls_open_listeners', async () => {
    const h = harness()
    h.scope.run(() => h.live.useListing())
    let opened = 0
    const stop = h.live.onStreamOpen(() => (opened += 1))
    h.state('down')
    expect(opened).toBe(0)
    h.state('open')
    expect(opened).toBe(1)
    stop()
    h.state('open')
    expect(opened).toBe(1)
    h.scope.stop()
  })

  it('run_changed_for_owner_session_rereads_page', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.usePage(ref('p1')))!
    await flush()
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    expect(view.page.value?.session).toBe('s')
    // Another session's run is not this page's.
    h.send({ boot: 'b1', seq: 2, event: { type: 'run_changed', session: 'other', run: 'r1', open: true } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(0)
    h.send({ boot: 'b1', seq: 3, event: { type: 'run_changed', session: 's', run: 'r2', open: true } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(1)
    h.scope.stop()
  })

  it('session_changed_for_page_session_rereads_page', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.usePage(ref('p1')))!
    await flush()
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    expect(view.page.value?.owner.turn).toBe('idle')
    // Another session's turn is not this page's.
    h.send({ boot: 'b1', seq: 2, event: { type: 'session_changed', session: 'other', turn: 'busy' } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(0)
    // The owner's turn changes what the page shows: read again.
    h.send({ boot: 'b1', seq: 3, event: { type: 'session_changed', session: 's', turn: 'busy' } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(1)
    h.answer('/api/pages/p1', { ...page('p1', 1, 3), owner: { label: 'alpha', turn: 'busy', last_hook_ms: 9, run_open: false, open_label: null, not_listening_since_ms: null } })
    await flush()
    expect(view.page.value?.owner.turn).toBe('busy')
    h.scope.stop()
  })

  it('page_pinned_does_not_reread_open_page', async () => {
    const h = harness()
    h.scope.run(() => {
      h.live.useListing()
      h.live.usePage(ref('p1'))
    })
    await flush()
    h.answer('/api/pages', listing(1))
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    // A pin shows only in the list: the list reads again, the open page doesn't.
    h.send({ boot: 'b1', seq: 2, event: { type: 'page_pinned', page: 'p1', pinned: true } })
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    expect(h.count('/api/pages/p1')).toBe(0)
    h.scope.stop()
  })

  it('page_reads_again_on_reply_added', async () => {
    const h = harness()
    const view = h.scope.run(() => {
      h.live.useListing()
      return h.live.usePage(ref('p1'))
    })!
    await flush()
    h.answer('/api/pages', listing(1))
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    const reply = (page: string, seq: number): Envelope => ({
      boot: 'b1',
      seq,
      event: { type: 'reply_added', reply: `r${seq}`, page, thread: 'a1', session: 's' },
    })
    // Another page's reply changes neither view.
    h.send(reply('p2', 2))
    await flush()
    expect(h.count('/api/pages/p1')).toBe(0)
    expect(h.count('/api/pages')).toBe(0)
    // A reply on this page: the page view reads once more, the list doesn't.
    h.send(reply('p1', 3))
    await flush()
    expect(h.count('/api/pages/p1')).toBe(1)
    expect(h.count('/api/pages')).toBe(0)
    h.answer('/api/pages/p1', page('p1', 1, 3))
    await flush()
    expect(view.page.value?.seq).toBe(3)
    // One already included in the read changes nothing.
    h.send(reply('p1', 3))
    await flush()
    expect(h.count('/api/pages/p1')).toBe(0)
    h.scope.stop()
  })

  it('listing_rereads_on_owner_and_pin_events', async () => {
    const h = harness()
    h.scope.run(() => h.live.useListing())
    await flush()
    h.answer('/api/pages', listing(1))
    await flush()
    // Rows show each owner's turn and open run, and each page's pin.
    const events: Event[] = [
      { type: 'session_changed', session: 's', turn: 'busy' },
      { type: 'run_changed', session: 's', run: 'r1', open: true },
      { type: 'page_pinned', page: 'p0', pinned: false },
    ]
    for (const [i, event] of events.entries()) {
      h.send({ boot: 'b1', seq: 2 + i, event })
      await flush()
      expect(h.count('/api/pages'), event.type).toBe(1)
      h.answer('/api/pages', listing(2 + i))
      await flush()
    }
    h.scope.stop()
  })

  it('listening_changed_rereads_views_of_that_session', async () => {
    const h = harness()
    const view = h.scope.run(() => {
      h.live.useListing()
      return h.live.usePage(ref('p1'))
    })!
    await flush()
    h.answer('/api/pages', listing(1))
    h.answer('/api/pages/p1', page('p1', 1, 1))
    await flush()
    // A session that owns no listed page changes neither view.
    h.send({ boot: 'b1', seq: 2, event: { type: 'listening_changed', session: 'other' } })
    await flush()
    expect(h.count('/api/pages')).toBe(0)
    expect(h.count('/api/pages/p1')).toBe(0)
    // The owner's last wait ended: each view reads once more.
    h.send({ boot: 'b1', seq: 3, event: { type: 'listening_changed', session: 's' } })
    await flush()
    expect(h.count('/api/pages')).toBe(1)
    expect(h.count('/api/pages/p1')).toBe(1)
    h.answer('/api/pages', listing(3))
    const read = page('p1', 1, 3)
    h.answer('/api/pages/p1', { ...read, owner: { ...read.owner, not_listening_since_ms: 9 } })
    await flush()
    expect(view.page.value?.owner.not_listening_since_ms).toBe(9)
    expect(h.count('/api/pages')).toBe(0)
    expect(h.count('/api/pages/p1')).toBe(0)
    h.scope.stop()
  })

  it('dropped_page_stays_out_of_older_listings', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.useListing())!
    await flush()
    h.answer('/api/pages', { ...listing(1, 'b1', ['Doomed', 'Kept']), waiting: ['p0', 'p1'] })
    await flush()
    const titles = () => view.listing.value?.pages.map((p) => p.title)

    // A read from before the delete is in flight when you delete the page.
    h.send({ boot: 'b1', seq: 2, event: changed('p1', 1) })
    await flush()
    h.live.dropDeleted('p0', 1)
    expect(titles()).toEqual(['Kept'])
    expect(view.listing.value?.waiting).toEqual(['p1'])
    h.answer('/api/pages', { ...listing(2, 'b1', ['Doomed', 'Kept']), waiting: ['p0', 'p1'] })
    await flush()
    expect(titles()).toEqual(['Kept'])
    expect(view.listing.value?.waiting).toEqual(['p1'])

    // Published again under the id, it is another page: listed.
    h.send({ boot: 'b1', seq: 4, event: changed('p0', 2) })
    await flush()
    const again = listing(4, 'b1', ['Doomed Again', 'Kept'])
    again.pages[0]!.version = 2
    h.answer('/api/pages', again)
    await flush()
    expect(titles()).toEqual(['Doomed Again', 'Kept'])
    h.scope.stop()
  })

  it('dropped_page_is_forgotten_once_a_listing_lacks_it', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.useListing())!
    await flush()
    h.answer('/api/pages', listing(1, 'b1', ['Doomed']))
    await flush()
    h.live.dropDeleted('p0', 1)
    h.send({ boot: 'b1', seq: 2, event: { type: 'page_deleted', page: 'p0', version: 1, session: 's' } })
    await flush()
    h.answer('/api/pages', listing(2))
    await flush()
    expect(view.listing.value?.pages).toEqual([])

    // A restored store can list the page again at the version it had.
    h.send({ boot: 'b2', seq: 1, event: changed('p0', 1) })
    await flush()
    h.answer('/api/pages', listing(1, 'b2', ['Doomed']))
    await flush()
    expect(view.listing.value?.pages.map((p) => p.title)).toEqual(['Doomed'])
    h.scope.stop()
  })

  it('setting_changed_rereads_page_and_settings', async () => {
    const h = harness()
    const view = h.scope.run(() => {
      h.live.useListing()
      return { page: h.live.usePage(ref('p1')), settings: h.live.useSettings() }
    })!
    await flush()
    h.answer('/api/pages', listing(1))
    h.answer('/api/pages/p1', page('p1', 1, 1))
    h.answer('/api/settings', { unattended: { on: false, on_ms: null } })
    await flush()
    expect(view.settings.settings.value?.unattended.on).toBe(false)
    h.send({ boot: 'b1', seq: 2, event: { type: 'setting_changed', unattended: true } })
    await flush()
    expect(h.count('/api/pages/p1')).toBe(1)
    expect(h.count('/api/settings')).toBe(1)
    // The page list doesn't show the setting.
    expect(h.count('/api/pages')).toBe(0)
    h.answer('/api/settings', { unattended: { on: true, on_ms: 5 } })
    await flush()
    expect(view.settings.settings.value?.unattended.on).toBe(true)
    // Page events don't concern the settings.
    h.send({ boot: 'b1', seq: 3, event: changed('p2', 1) })
    await flush()
    expect(h.count('/api/settings')).toBe(0)
    h.scope.stop()
  })

  it('ask_on_pages_changed_rereads_only_the_settings', async () => {
    const h = harness()
    const view = h.scope.run(() => {
      h.live.useListing()
      return { page: h.live.usePage(ref('p1')), settings: h.live.useSettings() }
    })!
    await flush()
    h.answer('/api/pages', listing(1))
    h.answer('/api/pages/p1', page('p1', 1, 1))
    h.answer('/api/settings', { unattended: { on: false, on_ms: null }, ask_on_pages: { on: false } })
    await flush()
    h.send({ boot: 'b1', seq: 2, event: { type: 'ask_on_pages_changed', on: true } })
    await flush()
    // No page and no list shows this setting.
    expect(h.count('/api/pages/p1')).toBe(0)
    expect(h.count('/api/pages')).toBe(0)
    expect(h.count('/api/settings')).toBe(1)
    h.answer('/api/settings', { unattended: { on: false, on_ms: null }, ask_on_pages: { on: true } })
    await flush()
    expect(view.settings.settings.value?.ask_on_pages?.on).toBe(true)
    h.scope.stop()
  })

  it('settings_change_during_read_reads_again', async () => {
    const h = harness()
    const view = h.scope.run(() => h.live.useSettings())!
    await flush()
    // The settings carry no position: a change heard while the read is in
    // flight may be missing from it, so it reads once more.
    h.send({ boot: 'b1', seq: 7, event: { type: 'setting_changed', unattended: true } })
    h.answer('/api/settings', { unattended: { on: false, on_ms: null } })
    await flush()
    expect(h.count('/api/settings')).toBe(1)
    h.answer('/api/settings', { unattended: { on: true, on_ms: 9 } })
    await flush()
    expect(view.settings.value?.unattended.on).toBe(true)
    // Read again on request (a refocus, say).
    void view.reload()
    await flush()
    expect(h.count('/api/settings')).toBe(1)
    h.scope.stop()
  })
})
