import { describe, expect, it } from 'vitest'
import { ageText } from './age'

const S = 1_000
const MIN = 60 * S
const H = 60 * MIN
const D = 24 * H

describe('age', () => {
  it('age_text_steps_from_just_now_to_date', () => {
    const at = new Date(2026, 10, 14, 9, 30).getTime()
    // The spec's scenario.
    expect(ageText(at, at + 30 * S)).toBe('just now')
    expect(ageText(at, at + 5 * MIN)).toBe('5 min ago')
    expect(ageText(at, at + 3 * H)).toBe('3 h ago')
    expect(ageText(at, at + 2 * D)).toBe('2 d ago')
    expect(ageText(at, at + 20 * D)).toBe('11/14/2026')
    // Each step's edges, rounded down.
    expect(ageText(at, at)).toBe('just now')
    expect(ageText(at, at + MIN - 1)).toBe('just now')
    expect(ageText(at, at + MIN)).toBe('1 min ago')
    expect(ageText(at, at + H - 1)).toBe('59 min ago')
    expect(ageText(at, at + H)).toBe('1 h ago')
    expect(ageText(at, at + D - 1)).toBe('23 h ago')
    expect(ageText(at, at + D)).toBe('1 d ago')
    expect(ageText(at, at + 14 * D - 1)).toBe('13 d ago')
    expect(ageText(at, at + 14 * D)).toBe('11/14/2026')
    // A time a little ahead of this clock reads as now.
    expect(ageText(at + 5 * S, at)).toBe('just now')
  })
})
