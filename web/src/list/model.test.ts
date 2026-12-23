import { describe, expect, it } from 'vitest'
import type { Listing } from '../live'
import type { OwnerStatus, PageSummary } from '../types'
import { DEFAULT_QUERY, type ListQuery, heldView, parseQuery, toQuery, visibleRows } from './model'

function summary(id: string, over: Partial<PageSummary> = {}): PageSummary {
  return {
    id,
    page_type: 'plan',
    title: `Page ${id}`,
    session: 's1',
    version: 1,
    revision: 1,
    closed: false,
    created_ms: 0,
    updated_ms: 0,
    pinned_ms: null,
    held: 0,
    claimed: 0,
    ...over,
  }
}

function owner(label: string): OwnerStatus {
  return { label, turn: 'idle', last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null }
}

function listingOf(pages: PageSummary[], waiting: string[] = []): Listing {
  return { boot: 'b', seq: 1, pages, waiting, sessions: { s1: owner('alpha'), s2: owner('cafe-tools') } }
}

const ids = (rows: { id: string }[]) => rows.map((r) => r.id)
const q = (over: Partial<ListQuery> = {}): ListQuery => ({ ...DEFAULT_QUERY, ...over })

describe('list model', () => {
  it('filters_waiting_open_closed', () => {
    const l = listingOf(
      [
        summary('a', { updated_ms: 4, title: 'Menu plan' }),
        summary('b', { updated_ms: 3, title: 'Release checks' }),
        summary('c', { updated_ms: 2, closed: true, title: 'Old plan', session: 's2' }),
        summary('d', { updated_ms: 1, closed: true, title: 'Notes' }),
      ],
      ['a'],
    )
    expect(ids(visibleRows(l, q()))).toEqual(['a', 'b', 'c', 'd'])
    expect(ids(visibleRows(l, q({ show: 'waiting' })))).toEqual(['a'])
    expect(ids(visibleRows(l, q({ show: 'open' })))).toEqual(['a', 'b'])
    expect(ids(visibleRows(l, q({ show: 'closed' })))).toEqual(['c', 'd'])
    // Search narrows any filter, by title, id or owner label.
    expect(ids(visibleRows(l, q({ q: 'plan' })))).toEqual(['a', 'c'])
    expect(ids(visibleRows(l, q({ q: 'plan', show: 'closed' })))).toEqual(['c'])
    expect(ids(visibleRows(l, q({ q: 'CAFE' })))).toEqual(['c'])
    expect(ids(visibleRows(l, q({ q: 'B' })))).toEqual(['b'])
    expect(ids(visibleRows(l, q({ q: 'zebra' })))).toEqual([])
  })

  it('sorts_changed_newest_oldest_title_with_pinned_first', () => {
    const l = listingOf([
      summary('a', { created_ms: 10, updated_ms: 50, title: 'banana' }),
      summary('b', { created_ms: 30, updated_ms: 20, title: 'Apple' }),
      summary('c', { created_ms: 20, updated_ms: 40, title: 'éclair' }),
      // Ties: same times and the same title but for case, so id decides.
      summary('e', { created_ms: 5, updated_ms: 5, title: 'Fig' }),
      summary('d', { created_ms: 5, updated_ms: 5, title: 'fig' }),
    ])
    expect(ids(visibleRows(l, q()))).toEqual(['a', 'c', 'b', 'd', 'e'])
    expect(ids(visibleRows(l, q({ sort: 'changed' })))).toEqual(['a', 'c', 'b', 'd', 'e'])
    expect(ids(visibleRows(l, q({ sort: 'newest' })))).toEqual(['b', 'c', 'a', 'd', 'e'])
    expect(ids(visibleRows(l, q({ sort: 'oldest' })))).toEqual(['d', 'e', 'a', 'c', 'b'])
    expect(ids(visibleRows(l, q({ sort: 'title' })))).toEqual(['b', 'a', 'c', 'd', 'e'])

    // Pinned pages come first in every sort, ordered among themselves by it.
    const pinned = listingOf([
      ...l.pages,
      summary('p', { created_ms: 1, updated_ms: 1, title: 'zucchini', pinned_ms: 99 }),
      summary('q', { created_ms: 2, updated_ms: 2, title: 'yam', pinned_ms: 1 }),
    ])
    expect(ids(visibleRows(pinned, q({ sort: 'changed' })))).toEqual(['q', 'p', 'a', 'c', 'b', 'd', 'e'])
    expect(ids(visibleRows(pinned, q({ sort: 'newest' })))).toEqual(['q', 'p', 'b', 'c', 'a', 'd', 'e'])
    expect(ids(visibleRows(pinned, q({ sort: 'oldest' })))).toEqual(['p', 'q', 'd', 'e', 'a', 'c', 'b'])
    expect(ids(visibleRows(pinned, q({ sort: 'title' })))).toEqual(['q', 'p', 'b', 'a', 'c', 'd', 'e'])
    // The listing itself is left as it was.
    expect(ids(pinned.pages)).toEqual(['a', 'b', 'c', 'e', 'd', 'p', 'q'])
  })

  it('query_round_trips_and_drops_defaults', () => {
    expect(parseQuery({})).toEqual(DEFAULT_QUERY)
    expect(DEFAULT_QUERY).toEqual({ q: '', show: 'all', sort: 'changed' })
    expect(toQuery(DEFAULT_QUERY)).toEqual({})
    const full: ListQuery = { q: 'café plan', show: 'closed', sort: 'title' }
    expect(toQuery(full)).toEqual({ q: 'café plan', show: 'closed', sort: 'title' })
    expect(parseQuery(toQuery(full))).toEqual(full)
    // Only what differs from the defaults is kept.
    expect(toQuery(q({ sort: 'newest' }))).toEqual({ sort: 'newest' })
    expect(toQuery(q({ show: 'waiting' }))).toEqual({ show: 'waiting' })
    expect(parseQuery({ sort: 'oldest' })).toEqual(q({ sort: 'oldest' }))
    // Unknown values fall back to the defaults; a repeated key uses its first value.
    expect(parseQuery({ show: 'bogus', sort: 'changed', q: null })).toEqual(DEFAULT_QUERY)
    expect(parseQuery({ show: ['open', 'closed'], sort: [null, 'title'], q: ['x', 'y'] })).toEqual(q({ show: 'open', q: 'x' }))
    expect(parseQuery({ q: 'plan', other: 'ignored' })).toEqual(q({ q: 'plan' }))
  })

  it('held_view_keeps_order_and_marks_gone', () => {
    const shown = [summary('a', { updated_ms: 3 }), summary('b', { updated_ms: 2, title: 'Old b' }), summary('c', { updated_ms: 1 })]
    // b is deleted, a changed (it would now sort below c) and d arrived.
    const latest = listingOf([
      summary('a', { updated_ms: 1, title: 'A renamed' }),
      summary('c', { updated_ms: 2 }),
      summary('d', { updated_ms: 9 }),
    ])
    const view = heldView(shown, latest, q())
    expect(view.rows.map((r) => [r.id, r.gone, r.page.title])).toEqual([
      // Shown rows carry their latest summary, updated in place.
      ['a', false, 'A renamed'],
      // A deleted row keeps its last summary, to draw it greyed in place.
      ['b', true, 'Old b'],
      ['c', false, 'Page c'],
    ])
    // A row that stops matching the filter is not deleted: it stays, live.
    const stopped = heldView([summary('a'), summary('c')], listingOf([summary('a'), summary('c')], ['c']), q({ show: 'waiting' }))
    expect(stopped.rows.map((r) => [r.id, r.gone])).toEqual([
      ['a', false],
      ['c', false],
    ])
  })

  it('held_view_counts_pending_changes', () => {
    const base = [summary('a', { updated_ms: 3 }), summary('b', { updated_ms: 2 }), summary('c', { updated_ms: 1 })]
    const shown = base
    // Nothing changed, or only in place.
    expect(heldView(shown, listingOf(base), q()).pendingCount).toBe(0)
    expect(heldView(shown, listingOf([{ ...base[0]!, title: 'New' }, base[1]!, base[2]!]), q()).pendingCount).toBe(0)
    // A new page.
    expect(heldView(shown, listingOf([...base, summary('d', { updated_ms: 9 })]), q()).pendingCount).toBe(1)
    // A new page and a deleted one.
    expect(heldView(shown, listingOf([base[0]!, base[2]!, summary('d', { updated_ms: 9 })]), q()).pendingCount).toBe(2)
    // One page changed and would move to the top: one change, not three.
    expect(heldView(shown, listingOf([base[0]!, base[1]!, { ...base[2]!, updated_ms: 9 }]), q()).pendingCount).toBe(1)
    // Two pages swapped by a pin elsewhere: one move.
    expect(heldView(shown, listingOf([base[0]!, base[1]!, { ...base[2]!, pinned_ms: 5 }]), q()).pendingCount).toBe(1)
    // A page that stopped matching the filter would leave: one change.
    const waiting = listingOf(base, ['a', 'b'])
    expect(heldView(base, waiting, q({ show: 'waiting' })).pendingCount).toBe(1)
    // Counted against the current search, too.
    const searched = listingOf([
      { ...base[0]!, title: 'xyz one' },
      base[1]!,
      base[2]!,
      summary('e', { updated_ms: 9, title: 'xyz two' }),
      summary('f', { updated_ms: 10, title: 'other' }),
    ])
    expect(heldView([base[0]!], searched, q({ q: 'xyz' })).pendingCount).toBe(1)
  })

  it('held_view_names_changed_ids', () => {
    const base = [summary('a', { updated_ms: 3 }), summary('b', { updated_ms: 2 }), summary('c', { updated_ms: 1 })]
    const changed = (latest: PageSummary[], query = q(), waiting: string[] = []) =>
      [...heldView(base, listingOf(latest, waiting), query).changed].sort()
    expect(changed(base)).toEqual([])
    expect(changed([...base, summary('d', { updated_ms: 9 })])).toEqual(['d'])
    expect(changed([base[0]!, base[2]!, summary('d', { updated_ms: 9 })])).toEqual(['b', 'd'])
    // The page that moved, not the ones it passed.
    expect(changed([base[0]!, base[1]!, { ...base[2]!, updated_ms: 9 }])).toEqual(['c'])
    expect(changed([base[0]!, { ...base[1]!, updated_ms: 0 }, base[2]!])).toHaveLength(1)
    expect(changed(base, q({ show: 'waiting' }), ['a', 'b'])).toEqual(['c'])
    for (const latest of [base, [...base, summary('d', { updated_ms: 9 })], [base[1]!, base[0]!, base[2]!]]) {
      const view = heldView(base, listingOf(latest), q())
      expect(view.pendingCount).toBe(view.changed.length)
    }
  })
})
