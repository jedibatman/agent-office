import { describe, expect, it } from 'vitest'
import { LABEL_CHAR_EM } from './constants'
import { layoutChart, MARGIN } from './layout'
import type { ChartSpec, ChartType, Series } from './spec'

function chart(type: ChartType, series: Series[], extra: Partial<ChartSpec> = {}): ChartSpec {
  return { id: 'c', type, title: 'T', x: { scale: 'linear' }, y: { scale: 'linear' }, series, ...extra }
}

const lay = (spec: ChartSpec) => layoutChart(spec, spec.series, 640)

describe('layoutChart', () => {
  it('axis_labels_share_one_notation', () => {
    // A linear axis from 0 to 20,000: every label compact, not "5,000" beside "10K".
    const linear = lay(chart('line', [{ name: 'a', x: [0, 1], y: [0, 20_000] }]))
    expect(linear.yTicks.map((t) => t.label)).toEqual(['0', '5K', '10K', '15K', '20K'])
    // A log axis reaching past 10,000 too.
    const log = lay(chart('line', [{ name: 'a', x: [0, 1], y: [1, 100_000] }], { y: { scale: 'log' } }))
    expect(log.yTicks.map((t) => t.label)).toEqual(['1', '10', '100', '1K', '10K', '100K'])
    // Below 10,000 everywhere: plain numbers.
    const plain = lay(chart('line', [{ name: 'a', x: [0, 1], y: [0, 8000] }]))
    expect(plain.yTicks.map((t) => t.label)).toContain('2,000')
  })

  it('end_labels_stay_inside_the_plot', () => {
    // x.max below the data: each label sits at its line's last point inside the plot.
    const x = [0, 2, 4, 6, 8, 10]
    const p = lay(
      chart(
        'line',
        [
          { name: 'a', x, y: [1, 2, 3, 4, 5, 6] },
          { name: 'b', x, y: [6, 5, 4, 3, 2, 1] },
        ],
        { x: { scale: 'linear', max: 5 } },
      ),
    )
    expect(p.endLabels).toHaveLength(2)
    for (const label of p.endLabels) {
      expect(label.x).toBeLessThanOrEqual(p.right + 6)
      expect(label.y).toBeGreaterThanOrEqual(p.top)
      expect(label.y).toBeLessThanOrEqual(p.bottom)
    }
  })

  it('summary_skips_log_values_at_or_below_zero', () => {
    const p = lay(chart('line', [{ name: 'a', x: [1, 2, 3, 4], y: [0, -2, 10, 100] }], { title: 'L', y: { scale: 'log', label: 'v' } }))
    expect(p.summary).toBe('Line chart, L: 1 series, 2 points; x from 3 to 4; v from 10 to 100')
  })

  it('left_margin_fits_y_tick_labels', () => {
    const charPx = LABEL_CHAR_EM * 12
    const widest = (labels: string[]) => Math.max(...labels.map((l) => l.length * charPx))
    // "-1,500" and a y title: the margin grows so the labels clear the rotated title.
    const titled = lay(chart('line', [{ name: 'a', x: [0, 1], y: [-1500, 0] }], { y: { scale: 'linear', label: 'Balance' } }))
    const labels = titled.yTicks.map((t) => t.label)
    expect(labels).toContain('-1,500')
    expect(titled.left).toBeGreaterThan(MARGIN.left)
    // Tick labels end 8 px left of the plot; the rotated title takes the first 18 px.
    expect(titled.left - 8 - widest(labels)).toBeGreaterThanOrEqual(18)
    // Short labels and no title: the 56 px minimum.
    expect(lay(chart('line', [{ name: 'a', x: [0, 1], y: [0, 5] }])).left).toBe(MARGIN.left)
  })
  it('axis_with_near_equal_bounds_still_lays_out', () => {
    // Bounds one ULP apart: the axis pads them like a flat range instead of stepping between them.
    const p = lay(chart('line', [{ name: 'a', x: [0, 1], y: [0.3, 0.3] }], { y: { scale: 'linear', min: 0.3, max: 0.30000000000000004 } }))
    expect(p.yTicks.length).toBeGreaterThanOrEqual(1)
    for (const t of p.yTicks) expect(Number.isFinite(t.at)).toBe(true)
    const ns = lay(chart('scatter', [{ name: 'a', x: [1733500000000000000, 1733500000000000256], y: [1, 2] }]))
    expect(ns.xTicks.length).toBeGreaterThanOrEqual(1)
  })
  it('timestamp_ranges_keep_distinct_positions', () => {
    // 11 nanosecond (then microsecond) timestamps 100 µs apart: a 1 ms window, drawn across the plot.
    for (const [base, apart] of [
      [1733500000000000000, 100_000],
      [1733500000000000, 100],
    ] as const) {
      const x = Array.from({ length: 11 }, (_, k) => base + k * apart)
      const p = lay(chart('scatter', [{ name: 'a', x, y: x.map((_, k) => k) }]))
      const xs = [...p.points[0]!.d.matchAll(/M(-?[\d.]+) /g)].map((m) => Number(m[1]))
      expect(new Set(xs).size).toBe(11)
      expect(xs[10]! - xs[0]!).toBeGreaterThan((p.right - p.left) / 2)
      expect(p.xTicks.length).toBeGreaterThanOrEqual(2)
    }
  })
})
