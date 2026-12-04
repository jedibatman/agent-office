import { describe, expect, it } from 'vitest'
import { effectScope, ref } from 'vue'
import type { StreamState } from './events'
import { createLive, type Listing } from './live'
import type { Envelope, Event, PageWithAnswers } from './types'

/** A read the test answers by hand. */
interface Pending {
  path: string
  resolve: (value: unknown) => void
}

/** A fake event source and request function, driven by the test. */
function harness() {
  let onEnvelope: (e: Envelope) => void = () => {}
  let onState: (s: StreamState) => void = () => {}
  const reads: Pending[] = []
  const live = createLive(
    (envelope, state) => {
      onEnvelope = envelope
      onState = state
      return () => {}
    },
    <T>(_method: 'GET' | 'POST', path: string) =>
      new Promise<T>((resolve) => reads.push({ path, resolve: resolve as (v: unknown) => void })),
  )
  const scope = effectScope()
  return {
    live,
    scope,
    reads,
    send: (e: Envelope) => onEnvelope(e),
    state: (s: StreamState) => onState(s),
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
    })),
    waiting: [],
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
    unattended_requested_version: null,
    confirmed_version: null,
    boot,
    seq,
    answers: [],
  }
}

function changed(id: string, version: number): Event {
  return { type: 'page_changed', page: id, version, revision: 1, session: 's' }
}

describe('live catch-up', () => {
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
})
