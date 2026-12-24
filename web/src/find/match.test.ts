import { describe, expect, it } from 'vitest'
import type { Listing } from '../live'
import type { PageSummary } from '../types'
import { FINDER_LIMIT, finderRows, matches, normalise } from './match'

describe('match', () => {
  it('match_needs_every_word_ignoring_case_and_accents', () => {
    // The spec's scenario: title, id, label.
    expect(matches('Café plan', ['Plan: cafe menu', 'p1', 'alpha'])).toBe(true)
    expect(matches('Café plan', ['Plan', 'p2', 'alpha'])).toBe(false)
    expect(matches('Café plan', ['Plan', 'p3', 'cafe-tools'])).toBe(true)
    // Words may come from different fields, in any order, as substrings.
    expect(matches('ALPHA men', ['Plan: cafe menu', 'p1', 'alpha'])).toBe(true)
    expect(matches('01J', ['Title', '01jabc', 'alpha'])).toBe(true)
    // Every word must appear; one missing fails.
    expect(matches('plan zebra', ['Plan: cafe menu', 'p1', 'alpha'])).toBe(false)
    // A word spanning two fields doesn't match across the join.
    expect(matches('menup1', ['Plan: cafe menu', 'p1', 'alpha'])).toBe(false)
    // Accents and case are folded on both sides.
    expect(normalise('Crème BRÛLÉE')).toBe('creme brulee')
    expect(matches('creme', ['Crème brûlée', 'p4', 'x'])).toBe(true)
  })

  it('empty_query_matches_all', () => {
    expect(matches('', ['Plan', 'p1', 'alpha'])).toBe(true)
    expect(matches('   \t ', ['Plan', 'p1', 'alpha'])).toBe(true)
    expect(matches('', [])).toBe(true)
  })
})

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

function listingOf(pages: PageSummary[], waiting: string[] = []): Listing {
  const owner = { label: 'cafe-tools', turn: 'idle' as const, last_hook_ms: null, run_open: false, open_label: null, not_listening_since_ms: null }
  return { boot: 'b', seq: 1, pages, waiting, sessions: { s1: owner } }
}

const ids = (rows: { id: string }[]) => rows.map((r) => r.id)

describe('finder rows', () => {
  it('finder_rows_put_waiting_first_then_last_change', () => {
    const l = listingOf(
      [
        summary('old-ask', { updated_ms: 1 }),
        summary('b', { updated_ms: 5 }),
        // Pins don't count in the finder.
        summary('pinned', { updated_ms: 2, pinned_ms: 9 }),
        summary('new-ask', { updated_ms: 3 }),
        summary('a', { updated_ms: 5 }),
      ],
      ['old-ask', 'new-ask'],
    )
    expect(ids(finderRows(l, ''))).toEqual(['new-ask', 'old-ask', 'a', 'b', 'pinned'])
  })

  it('finder_rows_use_the_search_rule_and_limit', () => {
    const l = listingOf([
      summary('p1', { title: 'Crème plan', updated_ms: 2 }),
      summary('p2', { title: 'Other', updated_ms: 1 }),
    ])
    expect(ids(finderRows(l, 'creme'))).toEqual(['p1'])
    // The owner label counts as well as title and id.
    expect(ids(finderRows(l, 'cafe p2'))).toEqual(['p2'])
    const many = listingOf(Array.from({ length: 60 }, (_, i) => summary(`m${i}`, { updated_ms: i })))
    const rows = finderRows(many, '')
    expect(FINDER_LIMIT).toBe(50)
    expect(rows).toHaveLength(50)
    expect(rows[0]?.id).toBe('m59')
  })
})
