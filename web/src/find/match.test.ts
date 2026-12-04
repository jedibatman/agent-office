import { describe, expect, it } from 'vitest'
import { matches, normalise } from './match'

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
