// Thinning a long line to what its plot can show. Only drawing uses it; the
// hover read-out and the table use every point.

import { THIN_FACTOR } from './constants'

/**
 * Which points of a line to draw, as ascending indexes into `xs` and `ys`.
 *
 * A series with at most `THIN_FACTOR × pixelsWide` drawable points is drawn
 * whole. A longer one keeps, in each pixel column, its first, lowest, highest
 * and last point, plus the series' own first and last point. A gap (a `null`,
 * or a value `drawable` refuses, such as one at or below zero on a log axis)
 * stays a gap: the first index of each run of gaps is kept, so the line still
 * breaks there, and a gap is never a column's extreme. `toPixel` gives a
 * point's position across the plot, from 0 to `pixelsWide`. A point it can't
 * place (`NaN`) or places past the plot (an explicit bound) never takes a
 * column's slot; one past the plot is kept only beside a point on it, or
 * beside one past the other edge, so the line still runs to the edge and a
 * segment crossing the whole plot stays.
 */
export function thinLine(
  xs: readonly number[],
  ys: readonly (number | null)[],
  pixelsWide: number,
  toPixel: (x: number) => number,
  drawable: (y: number) => boolean = () => true,
): number[] {
  const n = Math.min(xs.length, ys.length)
  const all = Array.from({ length: n }, (_, i) => i)
  const gap = (i: number) => {
    const y = ys[i]
    return y === null || y === undefined || !drawable(y)
  }
  let points = 0
  for (let i = 0; i < n; i++) if (!gap(i)) points++
  if (!(pixelsWide > 0) || points <= THIN_FACTOR * pixelsWide) return all

  const columns = Math.max(1, Math.ceil(pixelsWide))
  // Half a pixel past either edge still draws at the edge.
  const px = all.map((i) => (gap(i) ? Number.NaN : toPixel(xs[i]!)))
  const onPlot = (i: number) => i >= 0 && i < n && px[i]! >= -0.5 && px[i]! <= pixelsWide + 0.5
  // Points `a` and `b` on opposite sides of the plot: the segment between them crosses it.
  const crosses = (a: number, b: number) =>
    a >= 0 && b < n && ((px[a]! < -0.5 && px[b]! > pixelsWide + 0.5) || (px[a]! > pixelsWide + 0.5 && px[b]! < -0.5))
  // Per column: first, lowest, highest and last index.
  const kept = new Map<number, [number, number, number, number]>()
  const keep = new Set<number>([0, n - 1])
  for (let i = 0; i < n; i++) {
    if (gap(i)) {
      if (i === 0 || !gap(i - 1)) keep.add(i)
      continue
    }
    const p = px[i]!
    if (Number.isNaN(p)) continue
    if (!onPlot(i)) {
      if (onPlot(i - 1) || onPlot(i + 1) || crosses(i - 1, i) || crosses(i, i + 1)) keep.add(i)
      continue
    }
    const y = ys[i] as number
    const col = Math.min(columns - 1, Math.max(0, Math.floor(p)))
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
