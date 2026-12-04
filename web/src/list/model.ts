// The page list's rows: search, filter and sort over a listing, the URL
// query that keeps them, and the held view a list shows while the pointer or
// focus is inside it.

import type { LocationQuery, LocationQueryValue } from 'vue-router'
import { matches } from '../find/match'
import type { Listing } from '../live'
import type { PageSummary } from '../types'

export type Show = 'all' | 'waiting' | 'open' | 'closed'
export type Sort = 'changed' | 'newest' | 'oldest' | 'title'

/** The list's search, filter and sort. */
export interface ListQuery {
  q: string
  show: Show
  sort: Sort
}

export const DEFAULT_QUERY: Readonly<ListQuery> = Object.freeze({ q: '', show: 'all', sort: 'changed' })

const SHOWS: readonly Show[] = ['all', 'waiting', 'open', 'closed']
const SORTS: readonly Sort[] = ['changed', 'newest', 'oldest', 'title']

/** A query key's first value, if it is a string. */
function first(value: LocationQueryValue | LocationQueryValue[] | undefined): string | undefined {
  const v = Array.isArray(value) ? value[0] : value
  return typeof v === 'string' ? v : undefined
}

function oneOf<T extends string>(choices: readonly T[], value: string | undefined, fallback: T): T {
  return choices.find((c) => c === value) ?? fallback
}

/** The list query from the URL's `q`, `show` and `sort`; anything unknown reads as the default. */
export function parseQuery(query: LocationQuery): ListQuery {
  return {
    q: first(query.q) ?? DEFAULT_QUERY.q,
    show: oneOf(SHOWS, first(query.show), DEFAULT_QUERY.show),
    sort: oneOf(SORTS, first(query.sort), DEFAULT_QUERY.sort),
  }
}

/** The URL query for a list query, leaving out every default. */
export function toQuery(query: ListQuery): Record<string, string> {
  const out: Record<string, string> = {}
  if (query.q !== DEFAULT_QUERY.q) out.q = query.q
  if (query.show !== DEFAULT_QUERY.show) out.show = query.show
  if (query.sort !== DEFAULT_QUERY.sort) out.sort = query.sort
  return out
}

function byId(a: PageSummary, b: PageSummary): number {
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
}

const ORDERS: Record<Sort, (a: PageSummary, b: PageSummary) => number> = {
  changed: (a, b) => b.updated_ms - a.updated_ms,
  newest: (a, b) => b.created_ms - a.created_ms,
  oldest: (a, b) => a.created_ms - b.created_ms,
  title: (a, b) => a.title.localeCompare(b.title, undefined, { sensitivity: 'base' }),
}

/**
 * The listing's pages that pass the search and filter, pinned pages first,
 * each group in the chosen sort, ties by id.
 */
export function visibleRows(listing: Listing, query: ListQuery): PageSummary[] {
  const waiting = new Set(listing.waiting)
  const shown = (p: PageSummary): boolean => {
    switch (query.show) {
      case 'waiting':
        return waiting.has(p.id)
      case 'open':
        return !p.closed
      case 'closed':
        return p.closed
      case 'all':
        return true
    }
  }
  const order = ORDERS[query.sort]
  return listing.pages
    .filter((p) => shown(p) && matches(query.q, [p.title, p.id, listing.sessions[p.session]?.label ?? '']))
    .sort((a, b) => Number(b.pinned_ms !== null) - Number(a.pinned_ms !== null) || order(a, b) || byId(a, b))
}

/**
 * A row of a held list: its latest summary, or its last one with `gone` when
 * its page was deleted (drawn greyed in place).
 */
export interface HeldRow {
  id: string
  gone: boolean
  page: PageSummary
}

/** What a held list shows, and the changes releasing it would apply. */
export interface HeldView {
  rows: HeldRow[]
  /**
   * The pages a release would add, remove or move (the fewest moves that
   * reach the new order), by id: a list showing several runs of rows counts
   * a page once however many runs it changes in.
   */
  changed: string[]
  /** How many those are. */
  pendingCount: number
}

/**
 * The rows a held list shows: the rows it showed, in that order, each with
 * its summary from the `latest` listing, or its shown summary marked gone
 * when the page is no longer listed. A row that no longer passes the query
 * stays until release. `changed` names the pages releasing would add,
 * remove or move under `query`.
 */
export function heldView(shown: readonly PageSummary[], latest: Listing, query: ListQuery): HeldView {
  const pages = new Map(latest.pages.map((p) => [p.id, p]))
  const rows = shown.map((old): HeldRow => {
    const page = pages.get(old.id)
    return page ? { id: old.id, gone: false, page } : { id: old.id, gone: true, page: old }
  })
  const next = visibleRows(latest, query).map((p) => p.id)
  const nextIndex = new Map(next.map((id, i) => [id, i]))
  const shownIds = new Set(shown.map((p) => p.id))
  const kept = shown.filter((p) => nextIndex.has(p.id)).map((p) => p.id)
  const staying = new Set(longestRising(kept, (id) => nextIndex.get(id)!))
  const changed = [
    ...next.filter((id) => !shownIds.has(id)),
    ...shown.filter((p) => !nextIndex.has(p.id)).map((p) => p.id),
    ...kept.filter((id) => !staying.has(id)),
  ]
  return { rows, changed, pendingCount: changed.length }
}

/** One longest run of `items` whose `key` strictly rises, in order. */
function longestRising<T>(items: readonly T[], key: (item: T) => number): T[] {
  // tails[k] is the index of the smallest last key of a rising run of length k + 1.
  const tails: number[] = []
  const before: number[] = []
  items.forEach((item, i) => {
    const v = key(item)
    let lo = 0
    let hi = tails.length
    while (lo < hi) {
      const mid = (lo + hi) >> 1
      if (key(items[tails[mid]!]!) < v) lo = mid + 1
      else hi = mid
    }
    before[i] = lo > 0 ? tails[lo - 1]! : -1
    tails[lo] = i
  })
  const run: T[] = []
  for (let i = tails.length > 0 ? tails[tails.length - 1]! : -1; i >= 0; i = before[i]!) run.push(items[i]!)
  return run.reverse()
}
