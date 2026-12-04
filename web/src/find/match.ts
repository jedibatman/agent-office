// The one search rule, shared by the page list and the finder: every word
// typed must appear somewhere in the page's title, id or owner label,
// ignoring case and accents.

import type { Listing } from '../live'
import type { PageSummary } from '../types'

/** Folds text for matching: accents removed, lower case. */
export function normalise(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
}

/**
 * Whether every word of `query` is a substring of the fields joined by
 * spaces (so no word matches across two fields). An empty query matches all.
 */
export function matches(query: string, fields: readonly string[]): boolean {
  const words = normalise(query).split(/\s+/).filter((w) => w !== '')
  if (words.length === 0) return true
  const haystack = normalise(fields.join(' '))
  return words.every((w) => haystack.includes(w))
}

/** The most rows the finder lists. */
export const FINDER_LIMIT = 50

/**
 * The finder's rows: the listing's pages that match `query` (by title, id
 * and owner label), pages waiting on you first, then by last change, ties
 * by id; at most `FINDER_LIMIT`.
 */
export function finderRows(listing: Listing, query: string): PageSummary[] {
  const waiting = new Set(listing.waiting)
  return listing.pages
    .filter((p) => matches(query, [p.title, p.id, listing.sessions[p.session]?.label ?? '']))
    .sort(
      (a, b) =>
        Number(waiting.has(b.id)) - Number(waiting.has(a.id)) ||
        b.updated_ms - a.updated_ms ||
        (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
    )
    .slice(0, FINDER_LIMIT)
}
