// Thinning a long line to what its plot can show. Only drawing uses it; the
// hover read-out and the table use every point.

import { THIN_FACTOR } from './constants'

/**
 * Which points of a line to draw, as ascending indexes into `xs` and `ys`.
 *
 * A series with at most `THIN_FACTOR × pixelsWide` points (nulls don't count)
 * is drawn whole. A longer one keeps, in each pixel column, its first, lowest,
 * highest and last point, plus the series' own first and last point. A `null`
 * stays a gap: the first index of each run of nulls is kept, so the line still
 * breaks there. `toPixel` gives a point's position across the plot, from 0 to
 * `pixelsWide`; points it can't place (`NaN`) are left out unless they are the
 * series' ends.
 */
export function thinLine(
  xs: readonly number[],
  ys: readonly (number | null)[],
  pixelsWide: number,
  toPixel: (x: number) => number,
): number[] {
  const n = Math.min(xs.length, ys.length)
  const all = Array.from({ length: n }, (_, i) => i)
  const points = ys.slice(0, n).filter((y) => y !== null).length
  if (!(pixelsWide > 0) || points <= THIN_FACTOR * pixelsWide) return all

  const columns = Math.max(1, Math.ceil(pixelsWide))
  // Per column: first, lowest, highest and last index.
  const kept = new Map<number, [number, number, number, number]>()
  const keep = new Set<number>([0, n - 1])
  for (let i = 0; i < n; i++) {
    const y = ys[i]
    if (y === null || y === undefined) {
      if (i === 0 || ys[i - 1] !== null) keep.add(i)
      continue
    }
    const px = toPixel(xs[i]!)
    if (Number.isNaN(px)) continue
    const col = Math.min(columns - 1, Math.max(0, Math.floor(px)))
    const at = kept.get(col)
    if (!at) {
      kept.set(col, [i, i, i, i])
      continue
    }
    if (i < at[0]) at[0] = i
    if (y < (ys[at[1]] as number)) at[1] = i
    if (y > (ys[at[2]] as number)) at[2] = i
    if (i > at[3]) at[3] = i
  }
  for (const indexes of kept.values()) for (const i of indexes) keep.add(i)
  return [...keep].sort((a, b) => a - b)
}
