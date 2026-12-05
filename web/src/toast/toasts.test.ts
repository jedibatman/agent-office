import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { PageSummary } from '../types'
import { MAX_TOASTS, TOAST_MS, type Toast, ToastQueue } from './toasts'

function summary(id: string, updated_ms = 0): PageSummary {
  return {
    id,
    page_type: 'options',
    title: `Title ${id}`,
    session: 's',
    version: 1,
    revision: 1,
    closed: false,
    created_ms: 0,
    updated_ms,
    pinned_ms: null,
    held: 0,
    claimed: 0,
  }
}

const PAGES = ['a', 'b', 'c', 'd', 'e'].map((id, i) => summary(id, 100 + i))

/** A queue on vitest's fake clock, and the toasts it last reported. */
function queue() {
  let shown: readonly Toast[] = []
  let changes = 0
  const q = new ToastQueue(
    { now: () => Date.now(), setTimeout: (fn, ms) => setTimeout(fn, ms), clearTimeout: (h) => clearTimeout(h as never) },
    (toasts) => {
      shown = toasts
      changes += 1
    },
  )
  return {
    q,
    ids: () => shown.map((t) => t.id),
    shown: () => shown,
    changes: () => changes,
    listing: (waiting: string[], open: string | null = null, pages: PageSummary[] = PAGES) => q.onListing(waiting, pages, open),
  }
}

describe('toasts', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('first_listing_sets_baseline_without_toasts', () => {
    const t = queue()
    t.listing(['a', 'b'])
    expect(t.ids()).toEqual([])
    expect(t.q.toasts).toEqual([])
    // Still waiting in the next read: not new.
    t.listing(['a', 'b'])
    expect(t.ids()).toEqual([])
    // A page that starts waiting after the first read is.
    t.listing(['a', 'b', 'c'])
    expect(t.ids()).toEqual(['c'])
  })

  it('page_entering_waiting_toasts_once', () => {
    const t = queue()
    t.listing([])
    t.listing(['b'])
    expect(t.shown()).toEqual([{ id: 'b', title: 'Title b' }])
    const changes = t.changes()
    // Later reads while it keeps waiting add nothing.
    t.listing(['b'])
    t.listing(['b', 'a'])
    expect(t.ids()).toEqual(['b', 'a'])
    t.listing(['a', 'b'])
    expect(t.ids()).toEqual(['b', 'a'])
    expect(t.changes()).toBe(changes + 1)
  })

  it('open_page_never_toasts', () => {
    const t = queue()
    t.listing([], 'b')
    // The page the tab shows starts waiting: no toast, then or after leaving it.
    t.listing(['b'], 'b')
    expect(t.ids()).toEqual([])
    t.listing(['b'], null)
    expect(t.ids()).toEqual([])
    // A toast for a page goes when the tab opens that page.
    t.listing(['b', 'c'], null)
    expect(t.ids()).toEqual(['c'])
    t.listing(['b', 'c'], 'c')
    expect(t.ids()).toEqual([])
  })

  it('toast_leaves_when_page_stops_waiting', () => {
    const t = queue()
    t.listing([])
    t.listing(['a', 'b'])
    expect(t.ids()).toEqual(['a', 'b'])
    t.listing(['b'])
    expect(t.ids()).toEqual(['b'])
    // Its timer went with it: nothing fires later.
    expect(vi.getTimerCount()).toBe(1)
    // Waiting again later is a new start.
    t.listing(['a', 'b'])
    expect(t.ids()).toEqual(['b', 'a'])
    // A dismissed toast goes too, with its timer.
    t.q.dismiss('b')
    expect(t.ids()).toEqual(['a'])
    expect(vi.getTimerCount()).toBe(1)
  })

  it('toast_timer_hides_after_ten_seconds_and_pauses_on_hover', () => {
    expect(TOAST_MS).toBe(10_000)
    const t = queue()
    t.listing([])
    t.listing(['a'])
    vi.advanceTimersByTime(TOAST_MS - 1)
    expect(t.ids()).toEqual(['a'])
    vi.advanceTimersByTime(1)
    expect(t.ids()).toEqual([])

    // The spec's scenario: the pointer rests on it from 5 s to 20 s.
    t.listing([])
    t.listing(['b'])
    vi.advanceTimersByTime(5_000)
    t.q.pause('b')
    vi.advanceTimersByTime(15_000)
    expect(t.ids()).toEqual(['b'])
    t.q.resume('b')
    vi.advanceTimersByTime(4_999)
    expect(t.ids()).toEqual(['b'])
    vi.advanceTimersByTime(1)
    expect(t.ids()).toEqual([])

    // Pointer and focus each hold it: it runs again only when both have left.
    t.listing([])
    t.listing(['c'])
    vi.advanceTimersByTime(2_000)
    t.q.pause('c')
    vi.advanceTimersByTime(2_000)
    t.q.pause('c')
    vi.advanceTimersByTime(30_000)
    t.q.resume('c')
    vi.advanceTimersByTime(30_000)
    expect(t.ids()).toEqual(['c'])
    // The time it held still counts as paused: 8 s were left.
    t.q.resume('c')
    vi.advanceTimersByTime(7_999)
    expect(t.ids()).toEqual(['c'])
    vi.advanceTimersByTime(1)
    expect(t.ids()).toEqual([])
  })

  it('at_most_three_toasts', () => {
    expect(MAX_TOASTS).toBe(3)
    const t = queue()
    t.listing([])
    // Four start waiting in one read: the three newest by updated_ms show.
    t.listing(['d', 'a', 'c', 'b'])
    expect(t.ids()).toEqual(['b', 'c', 'd'])
    expect(vi.getTimerCount()).toBe(3)
    // A fourth later replaces the oldest.
    t.listing(['d', 'a', 'c', 'b', 'e'])
    expect(t.ids()).toEqual(['c', 'd', 'e'])
    expect(vi.getTimerCount()).toBe(3)
    // Equal times fall back to the id.
    const u = queue()
    const same = ['w', 'z', 'x', 'y'].map((id) => summary(id, 5))
    u.listing([], null, same)
    u.listing(['z', 'y', 'x', 'w'], null, same)
    expect(u.ids()).toEqual(['x', 'y', 'z'])
  })

  it('held_toast_is_not_evicted', () => {
    const t = queue()
    t.listing([])
    t.listing(['a', 'b', 'c'])
    // Focus is on the oldest: a fourth replaces the oldest one not held.
    t.q.pause('a')
    t.listing(['a', 'b', 'c', 'd'])
    expect(t.ids()).toEqual(['a', 'c', 'd'])
    // With every toast held, a new one shows too, over the cap...
    t.q.pause('c')
    t.q.pause('d')
    t.listing(['a', 'b', 'c', 'd', 'e'])
    expect(t.ids()).toEqual(['a', 'c', 'd', 'e'])
    // ...until a hold ends: then the oldest not held goes.
    t.q.resume('c')
    expect(t.ids()).toEqual(['a', 'd', 'e'])
    expect(vi.getTimerCount()).toBe(1)
  })

  it('held_toast_leaves_after_release_when_page_stopped_waiting', () => {
    const t = queue()
    t.listing([])
    t.listing(['a', 'b'])
    // Pointer and focus both on a; its page stops waiting: it stays while held.
    t.q.pause('a')
    t.q.pause('a')
    t.listing(['b'])
    expect(t.ids()).toEqual(['a', 'b'])
    vi.advanceTimersByTime(TOAST_MS * 3)
    expect(t.ids()).toEqual(['a'])
    t.q.resume('a')
    expect(t.ids()).toEqual(['a'])
    // Once nothing holds it, it goes, with no timer left behind.
    t.q.resume('a')
    expect(t.ids()).toEqual([])
    expect(vi.getTimerCount()).toBe(0)

    // Waiting again while still held keeps it, as one toast.
    t.listing(['c'])
    t.q.pause('c')
    t.listing([])
    t.listing(['c'])
    expect(t.ids()).toEqual(['c'])
    t.q.resume('c')
    expect(t.ids()).toEqual(['c'])
    expect(vi.getTimerCount()).toBe(1)
    // The page the tab opens goes at once, held or not.
    t.q.pause('c')
    t.listing(['c'], 'c')
    expect(t.ids()).toEqual([])
  })
})
