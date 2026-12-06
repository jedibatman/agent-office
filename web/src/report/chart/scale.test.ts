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
  })

  it('log_ticks_add_twos_and_fives_under_three_decades', () => {
    expect(logTicks(3, 40)).toEqual([1, 2, 5, 10, 20, 50, 100])
    expect(logTicks(0.002, 0.004)).toEqual([0.001, 0.002, 0.005, 0.01])
    expect(logTicks(1, 1000)).toEqual([1, 10, 100, 1000])
    // One value, or values that can't sit on a log axis, still give a decade.
    expect(logTicks(10, 10)).toEqual([10, 20, 50, 100])
    expect(logTicks(-1, 0)).toEqual([1, 2, 5, 10])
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
    expect(formatTick(0.25, 0.25)).toBe('0.25')
    expect(formatTick(0.5, 0.25)).toBe('0.50')
    expect(formatTick(1, 0.5)).toBe('1.0')
    expect(formatTick(12000, 2000)).toBe('12K')
    expect(formatTick(12500, 500)).toBe('12.5K')
    expect(formatTick(2_500_000, 500_000)).toBe('2.5M')
    expect(formatTick(-12000, 2000)).toBe('-12K')
    // Below 10,000, plain with grouping.
    expect(formatTick(5000, 1000)).toBe('5,000')
    expect(formatTick(0, 0.1)).toBe('0.0')
    // Dust below the step's decimals never shows as -0.
    expect(formatTick(-1e-17, 0.1)).toBe('0.0')
    expect(formatTick(-0, 1)).toBe('0')
    // Log ticks pass their own value as the step.
    expect(formatTick(0.01, 0.01)).toBe('0.01')
    expect(formatTick(1000, 1000)).toBe('1,000')
  })
})
