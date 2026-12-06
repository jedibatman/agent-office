import { describe, expect, it } from 'vitest'
import { formatTick, linearScale, logScale, logTicks, niceTicks } from './scale'

/** Whether a step is 1, 2 or 5 × 10ⁿ. */
function isNiceStep(step: number): boolean {
  const power = 10 ** Math.floor(Math.log10(step))
  const lead = Math.round((step / power) * 1e9) / 1e9
  return [1, 2, 5].includes(lead)
}

describe('chart scales', () => {
  it('nice_ticks_cover_the_data', () => {
    const { ticks, step } = niceTicks(0.0123, 2.31, 5)
    expect(isNiceStep(step)).toBe(true)
    expect(ticks[0]).toBeLessThanOrEqual(0.0123)
    expect(ticks[ticks.length - 1]).toBeGreaterThanOrEqual(2.31)
    expect(ticks.length).toBeGreaterThanOrEqual(3)
    expect(ticks.length).toBeLessThanOrEqual(8)
    // Evenly spaced by the step, with no floating-point dust.
    ticks.forEach((tick, i) => expect(tick).toBe(Number((ticks[0]! + i * step).toFixed(10))))
    for (const tick of ticks) expect(String(tick).length).toBeLessThan(8)

    expect(logTicks(0.01, 300)).toEqual([0.01, 0.1, 1, 10, 100, 1000])
  })

  it('nice_ticks_handle_edges', () => {
    // Nanosecond timestamps: a small step's tick index passes 2^54, where i++ can't
    // move; that step must be skipped, never looped through.
    const ns = 1733500000000000000
    const wide = niceTicks(ns, ns + 1800, 40)
    expect(wide.ticks.every(Number.isFinite)).toBe(true)
    expect(wide.ticks[0]).toBeLessThanOrEqual(ns)
    expect(wide.ticks[wide.ticks.length - 1]).toBeGreaterThanOrEqual(ns + 1800)
    // About width / 96 on x: a wider plot gets more ticks.
    expect(niceTicks(0, 100, 10).ticks.length).toBeGreaterThan(niceTicks(0, 100, 3).ticks.length)
    // Negative ranges and zero, with no -0.
    const across = niceTicks(-3.2, 7.9, 5)
    expect(across.ticks[0]).toBeLessThanOrEqual(-3.2)
    expect(across.ticks[across.ticks.length - 1]).toBeGreaterThanOrEqual(7.9)
    expect(across.ticks.some((t) => Object.is(t, -0))).toBe(false)
    // One value still gets a range around it.
    for (const v of [0, 5, -2, 1e-9]) {
      const one = niceTicks(v, v, 5)
      expect(one.ticks.length).toBeGreaterThanOrEqual(2)
      expect(one.ticks[0]).toBeLessThanOrEqual(v)
      expect(one.ticks[one.ticks.length - 1]).toBeGreaterThanOrEqual(v)
    }
    // Reversed or unusable input never throws.
    expect(niceTicks(10, 0, 5).ticks[0]).toBeLessThanOrEqual(0)
    expect(niceTicks(Number.NaN, Infinity, 0).ticks.length).toBeGreaterThanOrEqual(2)
    // Tiny and huge ranges still give covering, finite ticks.
    for (const [lo, hi] of [
      [1e-22, 1e-22],
      [0, 1e-25],
      [-1.7e308, 1.7e308],
      // A range tiny beside its values: one ULP apart, or nanosecond timestamps.
      [0.3, 0.30000000000000004],
      [1733500000000000000, 1733500000000000256],
      [-1733500000000000256, -1733500000000000000],
      // One value at either end of the doubles.
      [1.7e308, 1.7e308],
      [-1.7e308, -1.7e308],
      [5e-324, 5e-324],
    ] as const) {
      const { ticks } = niceTicks(lo, hi, 5)
      expect(ticks.length).toBeGreaterThanOrEqual(2)
      expect(ticks.every(Number.isFinite)).toBe(true)
      expect(ticks[0]).toBeLessThanOrEqual(lo)
      expect(ticks[ticks.length - 1]).toBeGreaterThanOrEqual(hi)
      // Never a zero-width axis.
      expect(ticks[ticks.length - 1]!).toBeGreaterThan(ticks[0]!)
    }
    // A real range over its values, however large they are, keeps its own nice ticks.
    for (const [lo, hi] of [
      [1733500000000000000, 1733500000001000000],
      [1733500000000000, 1733500000001000],
    ] as const) {
      const { ticks, step } = niceTicks(lo, hi, 6)
      expect(ticks.length).toBeGreaterThanOrEqual(3)
      expect(step).toBeLessThan(hi - lo)
      expect(ticks[0]).toBeLessThanOrEqual(lo)
      expect(ticks[0]).toBeGreaterThan(lo - (hi - lo))
      expect(ticks[ticks.length - 1]).toBeGreaterThanOrEqual(hi)
      expect(ticks[ticks.length - 1]).toBeLessThan(hi + (hi - lo))
    }
  })

  it('log_ticks_add_twos_and_fives_under_three_decades', () => {
    expect(logTicks(3, 40)).toEqual([1, 2, 5, 10, 20, 50, 100])
    expect(logTicks(0.002, 0.004)).toEqual([0.001, 0.002, 0.005, 0.01])
    expect(logTicks(1, 1000)).toEqual([1, 10, 100, 1000])
    // One value, or values that can't sit on a log axis, still give a decade.
    expect(logTicks(10, 10)).toEqual([10, 20, 50, 100])
    expect(logTicks(-1, 0)).toEqual([1, 2, 5, 10])
    // Past 10 decades, ticks skip decades so there are at most about 11.
    const wide = logTicks(1e-300, 1e300)
    expect(wide.length).toBeLessThanOrEqual(12)
    expect(wide[0]).toBe(1e-300)
    expect(wide[wide.length - 1]).toBeGreaterThanOrEqual(1e300)
    expect(logTicks(1, 1e10)).toHaveLength(11)
    expect(logTicks(1, 1e305).every(Number.isFinite)).toBe(true)
    const thirteen = logTicks(1, 1e13)
    expect(thirteen).toEqual([1, 1e2, 1e4, 1e6, 1e8, 1e10, 1e12, 1e14])
  })

  it('scales_map_domain_to_range', () => {
    const lin = linearScale(0, 10, 100, 200)
    expect(lin(0)).toBe(100)
    expect(lin(5)).toBe(150)
    expect(lin(10)).toBe(200)
    // y runs down the screen: a flipped range works the same way.
    expect(linearScale(0, 10, 240, 0)(10)).toBe(0)
    // A flat domain sits in the middle of the range.
    expect(linearScale(3, 3, 0, 100)(3)).toBe(50)

    const log = logScale(1, 1000, 0, 300)
    expect(log(1)).toBeCloseTo(0)
    expect(log(10)).toBeCloseTo(100)
    expect(log(1000)).toBeCloseTo(300)
    expect(Number.isNaN(log(0))).toBe(true)
    expect(Number.isNaN(log(-5))).toBe(true)
  })

  it('format_tick_uses_step_decimals_and_compact', () => {
    // The product uses the browser's locale; a locale can be named.
    expect(formatTick(1234.5, 0.5, 'de-DE')).toBe('1.234,5')
    expect(formatTick(0.25, 0.25, 'en-US')).toBe('0.25')
    expect(formatTick(0.5, 0.25, 'en-US')).toBe('0.50')
    expect(formatTick(1, 0.5, 'en-US')).toBe('1.0')
    expect(formatTick(12000, 2000, 'en-US')).toBe('12K')
    expect(formatTick(12500, 500, 'en-US')).toBe('12.5K')
    // Every compact label on an axis keeps the step's decimals.
    expect(formatTick(10000, 500, 'en-US')).toBe('10.0K')
    expect(formatTick(2_500_000, 500_000, 'en-US')).toBe('2.5M')
    expect(formatTick(1e6 + 2e-5, 2e-5, 'en-US')).toBe('1.00000000002M')
    // From 1e15, scientific, with the digits the step needs.
    expect(formatTick(2e15, 1e15, 'en-US')).toBe('2E15')
    expect(formatTick(2.5e15, 5e14, 'en-US')).toBe('2.5E15')
    expect(formatTick(-3e20, 1e20, 'en-US')).toBe('-3E20')
    expect(formatTick(-12000, 2000, 'en-US')).toBe('-12K')
    // Below 10,000, plain with grouping.
    expect(formatTick(5000, 1000, 'en-US')).toBe('5,000')
    expect(formatTick(0, 0.1, 'en-US')).toBe('0.0')
    // Dust below the step's decimals never shows as -0.
    expect(formatTick(-1e-17, 0.1, 'en-US')).toBe('0.0')
    expect(formatTick(-0, 1, 'en-US')).toBe('0')
    // Log ticks pass their own value as the step.
    expect(formatTick(0.01, 0.01, 'en-US')).toBe('0.01')
    expect(formatTick(1000, 1000, 'en-US')).toBe('1,000')
  })

  it('format_tick_takes_one_notation_per_axis', () => {
    // An axis passes the notation its ticks share, so 5,000 and 10K never sit together.
    expect(formatTick(5000, 5000, 'en-US', 'compact')).toBe('5K')
    expect(formatTick(0, 5000, 'en-US', 'compact')).toBe('0')
    expect(formatTick(500_000, 100_000, 'en-US', 'compact')).toBe('500K')
    expect(formatTick(0.01, 0.01, 'en-US', 'compact')).toBe('0.01')
    expect(formatTick(12_000, 2000, 'en-US', 'standard')).toBe('12,000')
    expect(formatTick(5e14, 5e14, 'en-US', 'scientific')).toBe('5E14')
    expect(formatTick(0, 5e14, 'en-US', 'scientific')).toBe('0')
  })
})
