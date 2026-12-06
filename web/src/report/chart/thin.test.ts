import { describe, expect, it } from 'vitest'
import { thinLine } from './thin'

/** A noisy series: a fixed pseudo-random walk, so each pixel column has distinct extremes. */
function noisy(n: number): (number | null)[] {
  let seed = 7
  const out: (number | null)[] = []
  for (let i = 0; i < n; i++) {
    seed = (seed * 1103515245 + 12345) % 2147483648
    out.push(Math.sin(i / 300) + (seed / 2147483648 - 0.5) * 0.2)
  }
  return out
}

function nonNull(ys: readonly (number | null)[], kept: number[]): number[] {
  return kept.filter((i) => ys[i] !== null)
}

describe('thinning long lines', () => {
  it('thin_line_keeps_extremes_and_ends', () => {
    const n = 20_000
    const xs = Array.from({ length: n }, (_, i) => i + 1)
    const ys = noisy(n)
    const SPIKE = 7_321
    const DIP = 14_050
    const GAP = 10_000
    ys[SPIKE] = 50
    ys[DIP] = -50
    ys[GAP] = null
    const width = 500
    const toPixel = (x: number) => ((x - 1) / (n - 1)) * width

    const kept = thinLine(xs, ys, width, toPixel)
    const points = nonNull(ys, kept)
    expect(points.length).toBeLessThanOrEqual(2_000)
    expect(points.length).toBeGreaterThan(500)
    expect(kept).toContain(0)
    expect(kept).toContain(n - 1)
    expect(kept).toContain(SPIKE)
    expect(kept).toContain(DIP)
    // In x order, each index once.
    expect(kept).toEqual([...new Set(kept)].sort((a, b) => a - b))
    // The gap stays a gap: the null is kept, so the line breaks there.
    expect(kept).toContain(GAP)
    // Every pixel column keeps its own lowest and highest point.
    const columns = new Map<number, number[]>()
    ys.forEach((y, i) => {
      if (y === null) return
      const col = Math.min(width - 1, Math.floor(toPixel(xs[i]!)))
      const list = columns.get(col) ?? []
      list.push(i)
      columns.set(col, list)
    })
    for (const list of columns.values()) {
      const values = list.map((i) => ys[i] as number)
      const low = list[values.indexOf(Math.min(...values))]!
      const high = list[values.indexOf(Math.max(...values))]!
      expect(kept).toContain(low)
      expect(kept).toContain(high)
      expect(kept).toContain(list[0]!)
      expect(kept).toContain(list[list.length - 1]!)
    }
  })

  it('thin_line_keeps_a_long_gap_as_one_break', () => {
    const n = 5_000
    const xs = Array.from({ length: n }, (_, i) => i)
    const ys = noisy(n)
    for (let i = 1_000; i < 3_000; i++) ys[i] = null
    // A null series start and end are kept too.
    ys[0] = null
    const kept = thinLine(xs, ys, 100, (x) => (x / (n - 1)) * 100)
    const nulls = kept.filter((i) => ys[i] === null)
    expect(nulls).toContain(0)
    expect(nulls).toContain(1_000)
    expect(kept).toContain(n - 1)
    // One kept null is enough to break the line; the run isn't copied whole.
    expect(nulls.filter((i) => i >= 1_000 && i < 3_000)).toEqual([1_000])
    expect(nonNull(ys, kept).length).toBeLessThanOrEqual(400)
  })

  it('thin_line_leaves_short_series_alone', () => {
    const n = 1_000
    const xs = Array.from({ length: n }, (_, i) => i)
    const ys = noisy(n)
    expect(thinLine(xs, ys, 500, (x) => x / 2)).toEqual(xs)
    // Only non-null points count toward the limit.
    const gappy: (number | null)[] = [...noisy(1_500)]
    for (let i = 0; i < 600; i++) gappy[i * 2] = null
    const gx = Array.from({ length: gappy.length }, (_, i) => i)
    expect(thinLine(gx, gappy, 500, (x) => x / 3)).toEqual(gx)
    expect(thinLine([], [], 500, (x) => x)).toEqual([])
  })
})
