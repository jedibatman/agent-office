// Where a chart's parts go: axes, ticks, marks, line-end labels, the
// accessible summary, what the pointer reads out, and the table's rows.
// Pure numbers and strings, no DOM, so jsdom and the browser lay a chart
// out the same way (label widths are estimated, never measured).

import {
  CHART_HEIGHT,
  END_LABEL_GAP,
  END_LABEL_MAX_SHARE,
  HOVER_RADIUS,
  LABEL_CHAR_EM,
  X_TICK_SPACING,
  Y_TICKS,
} from './constants'
import { formatTick, linearScale, logScale, logTicks, niceTicks, notationFor } from './scale'
import type { Axis, ChartSpec, ChartType, Series } from './spec'
import { thinLine } from './thin'

/**
 * Room around the plot for tick labels and axis titles, in px. The left
 * margin is a minimum: it grows to fit the widest y tick label and the y
 * axis title beside it.
 */
export const MARGIN = { left: 56, bottom: 40, top: 8, right: 16 } as const
/** Space between a y tick label and the plot, in px. */
export const Y_TICK_GAP = 8
/** Room the rotated y axis title takes at the left edge (centred at 12 px, 12 px tall), in px. */
const Y_TITLE_ROOM = 20
/** Room at the left edge when there is no y axis title, in px. */
const LEFT_EDGE = 4
/** Tick and label text size (`label-sm`'s size), in px. */
const FONT_PX = 12
const CHAR_PX = LABEL_CHAR_EM * FONT_PX
/** Space between a line's last point and its label, in px. */
const END_LABEL_OFFSET = 6
/** Lines and bars may spill this far past the plot before they're clipped: half a line's stroke. */
export const MARK_CLIP_PAD = 1
/** Scatter points may spill this far, so a point on the edge shows whole (4 px radius, 2 px ring). */
export const POINT_CLIP_PAD = 6

/** A clip box `pad` px past the plot on every side, in the plot's own units, for a nested `<svg>`. */
export function clipBox(plot: Pick<Plot, 'left' | 'right' | 'top' | 'bottom'>, pad: number) {
  const x = plot.left - pad
  const y = plot.top - pad
  const width = plot.right - plot.left + 2 * pad
  const height = plot.bottom - plot.top + 2 * pad
  return { x, y, width, height, viewBox: `${x} ${y} ${width} ${height}` }
}
/** Most characters a category label shows under a bar chart. */
const CATEGORY_LABEL_CHARS = 16

/** The class that gives a mark, swatch or label its series colour (report.css). */
export function seriesClass(i: number): string {
  return `ao-series-${i + 1}`
}

export interface AxisTick {
  at: number
  label: string
}

/** A series' mark: a path drawn in that series' colour. */
export interface Mark {
  cls: string
  d: string
}

export interface EndLabel {
  text: string
  x: number
  y: number
}

export interface ReadOutRow {
  /** Series colour class for the swatch, when the row is a series. */
  cls?: string
  name: string
  value: string
}

export interface Hover {
  heading: string
  /** Series colour class for the heading's swatch (scatter: the point's series). */
  headingCls?: string
  rows: ReadOutRow[]
  /** The vertical guide's x (line and bar). */
  guide?: number
  /** The ringed point (scatter). */
  ring?: { x: number; y: number }
}

export interface Plot {
  width: number
  height: number
  left: number
  right: number
  top: number
  bottom: number
  xTicks: AxisTick[]
  yTicks: AxisTick[]
  xTitle: string
  yTitle: string
  lines: Mark[]
  bars: Mark[]
  points: Mark[]
  endLabels: EndLabel[]
  summary: string
  hover: (px: number, py: number) => Hover | null
}

const significant = new Intl.NumberFormat(undefined, { maximumSignificantDigits: 4 })
const exact = new Intl.NumberFormat(undefined, { maximumSignificantDigits: 15 })

/** A value as the read-out and summary show it: 4 significant digits, unit after. */
export function formatValue(value: number, unit?: string): string {
  const text = significant.format(value)
  return unit ? `${text} ${unit}` : text
}

/** Characters (Unicode scalar values) in `text`. */
function chars(text: string): number {
  return Array.from(text).length
}

/** `text` cut to `max` characters, ending in an ellipsis when cut. */
function clip(text: string, max: number): string {
  const all = Array.from(text)
  return all.length <= max ? text : `${all.slice(0, Math.max(1, max - 1)).join('')}…`
}

/** An axis title: label plus "(unit)". */
export function axisTitle(axis: Axis): string {
  if (axis.label && axis.unit) return `${axis.label} (${axis.unit})`
  if (axis.label) return axis.label
  return axis.unit ? `(${axis.unit})` : ''
}

/** A point's x: its own, or its position 1, 2, 3 …. */
function xAt(s: Series, i: number): number | string {
  return s.x ? s.x[i]! : i + 1
}

const r = (v: number) => Math.round(v * 100) / 100

function plural(n: number, one: string, many: string): string {
  return `${n.toLocaleString()} ${n === 1 ? one : many}`
}

interface NumericAxis {
  scale: (v: number) => number
  ticks: AxisTick[]
}

/**
 * A numeric axis over `values` onto `r0..r1`: nice ticks (or powers of ten),
 * the domain from the spec's `min`/`max` where given and the outer ticks
 * otherwise. Ticks outside an explicit bound are dropped.
 */
function numericAxis(values: readonly number[], axis: Axis, count: number, includeZero: boolean, r0: number, r1: number): NumericAxis {
  const log = axis.scale === 'log'
  let lo = Infinity
  let hi = -Infinity
  for (const v of values) {
    if (log && !(v > 0)) continue
    if (v < lo) lo = v
    if (v > hi) hi = v
  }
  if (lo > hi) [lo, hi] = log ? [1, 10] : [0, 1]
  if (includeZero && !log) [lo, hi] = [Math.min(lo, 0), Math.max(hi, 0)]
  // A log axis can't start at or below zero: such a bound is ignored.
  const min = axis.min !== undefined && (!log || axis.min > 0) ? axis.min : undefined
  const max = axis.max !== undefined && (!log || axis.max > 0) ? axis.max : undefined
  if (min !== undefined) lo = min
  if (max !== undefined) hi = max

  let tickValues: number[]
  let stepOf: (t: number) => number
  if (log) {
    tickValues = logTicks(lo, hi)
    stepOf = (t) => t
  } else {
    const nice = niceTicks(lo, hi, count)
    tickValues = nice.ticks
    stepOf = () => nice.step
  }
  let d0 = min ?? Math.min(tickValues[0]!, lo)
  let d1 = max ?? Math.max(tickValues[tickValues.length - 1]!, hi)
  if (!(d1 > d0)) {
    // Only one bound was given and the data sits past it: open the other end.
    if (min === undefined) d0 = log ? d1 / 10 : d1 - (Math.abs(d1) || 1)
    else d1 = log ? d0 * 10 : d0 + (Math.abs(d0) || 1)
  }
  const tolerance = log ? 1e-9 : (d1 - d0) * 1e-9
  const inside = (t: number) => (log ? t >= d0 * (1 - tolerance) && t <= d1 * (1 + tolerance) : t >= d0 - tolerance && t <= d1 + tolerance)
  const scale = log ? logScale(d0, d1, r0, r1) : linearScale(d0, d1, r0, r1)
  const shown = tickValues.filter(inside)
  // One notation for the whole axis, from the ticks it shows: never "5,000" beside "10K".
  const notation = notationFor(shown.reduce((m, t) => Math.max(m, Math.abs(t)), 0))
  return { scale, ticks: shown.map((t) => ({ at: r(scale(t)), label: formatTick(t, stepOf(t), undefined, notation) })) }
}

/** The labels' y positions pushed apart to at least `END_LABEL_GAP`, kept inside `top..bottom`. */
function spread(ys: number[], top: number, bottom: number): number[] {
  const order = ys.map((y, i) => ({ y, i })).sort((a, b) => a.y - b.y)
  for (let k = 1; k < order.length; k++) order[k]!.y = Math.max(order[k]!.y, order[k - 1]!.y + END_LABEL_GAP)
  const last = order[order.length - 1]
  if (last && last.y > bottom) {
    last.y = bottom
    for (let k = order.length - 2; k >= 0; k--) order[k]!.y = Math.min(order[k]!.y, order[k + 1]!.y - END_LABEL_GAP)
  }
  const first = order[0]
  if (first && first.y < top) {
    first.y = top
    for (let k = 1; k < order.length; k++) order[k]!.y = Math.max(order[k]!.y, order[k - 1]!.y + END_LABEL_GAP)
  }
  const out = new Array<number>(ys.length)
  for (const { y, i } of order) out[i] = y
  return out
}

const TYPE_NAMES: Record<ChartType, string> = { line: 'Line', bar: 'Bar', scatter: 'Scatter' }

/** The SVG's accessible name: type, title, series, points and ranges. */
function summaryOf(spec: ChartSpec, drawn: readonly Series[], categories: readonly string[] | null): string {
  let points = 0
  let xLo = Infinity
  let xHi = -Infinity
  let yLo = Infinity
  let yHi = -Infinity
  // Values a log axis can't show (at or below zero) aren't drawn, so they aren't counted.
  const yLog = spec.y.scale === 'log'
  const xLog = spec.type !== 'bar' && spec.x.scale === 'log'
  for (const s of drawn) {
    s.y.forEach((y, i) => {
      if (y === null || (yLog && y <= 0)) return
      const x = xAt(s, i)
      if (xLog && typeof x === 'number' && x <= 0) return
      points++
      if (y < yLo) yLo = y
      if (y > yHi) yHi = y
      if (typeof x === 'number') {
        if (x < xLo) xLo = x
        if (x > xHi) xHi = x
      }
    })
  }
  let text = `${TYPE_NAMES[spec.type]} chart, ${spec.title}: ${plural(drawn.length, 'series', 'series')}, ${plural(points, 'point', 'points')}`
  if (points === 0) return text
  const xName = spec.x.label || 'x'
  const yName = spec.y.label || 'y'
  if (categories && categories.length > 0) text += `; ${xName} from ${categories[0]} to ${categories[categories.length - 1]}`
  else if (xLo <= xHi) text += `; ${xName} from ${formatValue(xLo)} to ${formatValue(xHi, spec.x.unit)}`
  return `${text}; ${yName} from ${formatValue(yLo)} to ${formatValue(yHi, spec.y.unit)}`
}

/** The read-out's heading for an x position: the axis label, then the value. */
function xHeading(spec: ChartSpec, value: string): string {
  return spec.x.label ? `${spec.x.label} ${value}` : value
}

/** The index in ascending `at` nearest `px`. */
function nearest(at: readonly number[], px: number): number {
  let lo = 0
  let hi = at.length - 1
  while (lo < hi) {
    const mid = (lo + hi) >> 1
    if (at[mid]! < px) lo = mid + 1
    else hi = mid
  }
  if (lo > 0 && Math.abs(at[lo - 1]! - px) <= Math.abs(at[lo]! - px)) return lo - 1
  return lo
}

/**
 * Lays out a chart that can be drawn: `drawn` are the series it shows (for
 * scatter, the first 3), at least one, and `width` the plot's full width.
 */
export function layoutChart(spec: ChartSpec, drawn: readonly Series[], width: number): Plot {
  const W = Math.max(160, Math.floor(width))
  const top = MARGIN.top
  const bottom = CHART_HEIGHT - MARGIN.bottom

  const yValues: number[] = []
  for (const s of drawn) for (const y of s.y) if (y !== null) yValues.push(y)
  // The y axis is vertical only, so it comes first: its labels set the left margin.
  const yAxis = numericAxis(yValues, spec.y, Y_TICKS, spec.type === 'bar', bottom, top)
  const yTitle = axisTitle(spec.y)
  const yLabelWidth = yAxis.ticks.reduce((w, t) => Math.max(w, chars(t.label) * CHAR_PX), 0)
  const left = Math.ceil(Math.max(MARGIN.left, (yTitle ? Y_TITLE_ROOM : LEFT_EDGE) + yLabelWidth + Y_TICK_GAP))

  // Line-end labels (1–4 line series) widen the right margin, up to a share of the width.
  const labelled = spec.type === 'line' && drawn.length >= 1 && drawn.length <= 4
  const maxLabelChars = Math.max(1, Math.floor((END_LABEL_MAX_SHARE * W - END_LABEL_OFFSET) / CHAR_PX))
  const labelTexts = labelled ? drawn.map((s) => clip(s.name, maxLabelChars)) : []
  const labelWidth = labelTexts.reduce((w, t) => Math.max(w, chars(t) * CHAR_PX), 0)
  const right = W - MARGIN.right - (labelled ? labelWidth + END_LABEL_OFFSET : 0)
  const plotW = Math.max(1, right - left)

  const yUnit = spec.y.unit
  const rowsAt = (cls: string, name: string, y: number | null | undefined): ReadOutRow[] =>
    y === null || y === undefined ? [] : [{ cls, name, value: formatValue(y, yUnit) }]

  const plot = {
    width: W,
    height: CHART_HEIGHT,
    left,
    right,
    top,
    bottom,
    xTitle: axisTitle(spec.x),
    yTitle,
    lines: [] as Mark[],
    bars: [] as Mark[],
    points: [] as Mark[],
    endLabels: [] as EndLabel[],
  }

  if (spec.type === 'bar') {
    const first = drawn[0]!
    const categories = first.x ? (first.x as string[]) : first.y.map((_, i) => String(i + 1))
    const log = spec.y.scale === 'log'
    const zero = log ? Number.NaN : yAxis.scale(0)
    const base = zero >= top && zero <= bottom ? zero : bottom
    const n = Math.max(1, categories.length)
    const band = plotW / n
    const group = band * 0.8
    const gap = 2
    const barW = Math.max(1, (group - gap * (drawn.length - 1)) / drawn.length)
    drawn.forEach((s, j) => {
      let d = ''
      s.y.forEach((v, i) => {
        if (v === null) return
        const yv = yAxis.scale(v)
        if (!Number.isFinite(yv)) return
        const x0 = left + band * i + (band - group) / 2 + j * (barW + gap)
        const h = Math.abs(base - yv)
        const rad = Math.min(4, barW / 2, h)
        const up = yv <= base
        const sweep = up ? 1 : 0
        const edge = up ? yv + rad : yv - rad
        d +=
          `M${r(x0)} ${r(base)}V${r(edge)}A${r(rad)} ${r(rad)} 0 0 ${sweep} ${r(x0 + rad)} ${r(yv)}` +
          `H${r(x0 + barW - rad)}A${r(rad)} ${r(rad)} 0 0 ${sweep} ${r(x0 + barW)} ${r(edge)}V${r(base)}Z`
      })
      plot.bars.push({ cls: seriesClass(j), d })
    })
    // Category labels, every k-th when they'd crowd.
    const longest = categories.reduce((m, c) => Math.max(m, Math.min(chars(c), CATEGORY_LABEL_CHARS)), 1)
    const every = Math.max(1, Math.ceil((longest * CHAR_PX + 8) / band))
    const xTicks = categories.flatMap((c, i) =>
      i % every === 0 ? [{ at: r(left + band * (i + 0.5)), label: clip(c, CATEGORY_LABEL_CHARS) }] : [],
    )
    return {
      ...plot,
      xTicks,
      yTicks: yAxis.ticks,
      summary: summaryOf(spec, drawn, categories),
      hover: (px) => {
        const i = Math.min(n - 1, Math.max(0, Math.floor((px - left) / band)))
        const category = categories[i]
        if (category === undefined) return null
        const rows = drawn.flatMap((s, j) => rowsAt(seriesClass(j), s.name, s.y[i]))
        return { heading: xHeading(spec, category), rows, guide: r(left + band * (i + 0.5)) }
      },
    }
  }

  // Line and scatter: numeric x.
  const xValues: number[] = []
  for (const s of drawn) s.y.forEach((y, i) => y !== null && xValues.push(xAt(s, i) as number))
  const xCount = Math.max(2, Math.round(plotW / X_TICK_SPACING))
  const xAxis = numericAxis(xValues, spec.x, xCount, false, left, right)
  const place = (s: Series, i: number): [number, number] | null => {
    const y = s.y[i]
    if (y === null || y === undefined) return null
    const px = xAxis.scale(xAt(s, i) as number)
    const py = yAxis.scale(y)
    return Number.isFinite(px) && Number.isFinite(py) ? [px, py] : null
  }

  if (spec.type === 'scatter') {
    const placed: { x: number; y: number; s: number; i: number }[] = []
    drawn.forEach((s, j) => {
      let d = ''
      s.y.forEach((_, i) => {
        const p = place(s, i)
        if (!p) return
        placed.push({ x: p[0], y: p[1], s: j, i })
        d += `M${r(p[0])} ${r(p[1])}h0`
      })
      plot.points.push({ cls: seriesClass(j), d })
    })
    return {
      ...plot,
      xTicks: xAxis.ticks,
      yTicks: yAxis.ticks,
      summary: summaryOf(spec, drawn, null),
      hover: (px, py) => {
        let best: (typeof placed)[number] | undefined
        let bestDist = HOVER_RADIUS * HOVER_RADIUS
        for (const p of placed) {
          const dist = (p.x - px) ** 2 + (p.y - py) ** 2
          if (dist <= bestDist) [best, bestDist] = [p, dist]
        }
        if (!best) return null
        const s = drawn[best.s]!
        return {
          heading: s.name,
          headingCls: seriesClass(best.s),
          rows: [
            { name: spec.x.label || 'x', value: formatValue(xAt(s, best.i) as number, spec.x.unit) },
            { name: spec.y.label || 'y', value: formatValue(s.y[best.i]!, yUnit) },
          ],
          ring: { x: r(best.x), y: r(best.y) },
        }
      },
    }
  }

  // Line: thinned paths, broken at gaps; end labels at each line's last drawn point.
  const ends: { j: number; x: number; y: number }[] = []
  drawn.forEach((s, j) => {
    const xs = s.y.map((_, i) => xAt(s, i) as number)
    const kept = thinLine(xs, s.y, plotW, (x) => xAxis.scale(x) - left, spec.y.scale === 'log' ? (y) => y > 0 : undefined)
    let d = ''
    let run = 0
    let last: [number, number] | null = null
    for (const i of kept) {
      const p = place(s, i)
      if (!p) {
        if (run === 1) d += 'h0'
        run = 0
        continue
      }
      d += `${run === 0 ? 'M' : 'L'}${r(p[0])} ${r(p[1])}`
      run++
      // The label goes by the last point the plot shows: an explicit bound may clip the rest.
      if (p[0] >= left - 0.5 && p[0] <= right + 0.5 && p[1] >= top - 0.5 && p[1] <= bottom + 0.5) last = p
    }
    if (run === 1) d += 'h0'
    plot.lines.push({ cls: seriesClass(j), d })
    if (labelled && last) ends.push({ j, x: last[0], y: last[1] })
  })
  const spreadYs = spread(
    ends.map((e) => e.y),
    top,
    bottom,
  )
  plot.endLabels = ends.map((e, k) => ({ text: labelTexts[e.j]!, x: r(e.x + END_LABEL_OFFSET), y: r(spreadYs[k]!) }))

  // Hover: the nearest x among every series' points, and each series' value there.
  const byX = drawn.map((s) => {
    const m = new Map<number, number>()
    s.y.forEach((y, i) => {
      const x = xAt(s, i) as number
      if (y !== null && !m.has(x)) m.set(x, y)
    })
    return m
  })
  const xsAll = [...new Set(byX.flatMap((m) => [...m.keys()]))]
    .map((x) => ({ x, at: xAxis.scale(x) }))
    .filter((p) => Number.isFinite(p.at))
    .sort((a, b) => a.at - b.at)
  const ats = xsAll.map((p) => p.at)
  return {
    ...plot,
    xTicks: xAxis.ticks,
    yTicks: yAxis.ticks,
    summary: summaryOf(spec, drawn, null),
    hover: (px) => {
      if (xsAll.length === 0) return null
      const { x, at } = xsAll[nearest(ats, px)]!
      const rows = drawn.flatMap((s, j) => rowsAt(seriesClass(j), s.name, byX[j]!.get(x)))
      // The x in full: rounding a step to 4 digits would name a position that isn't there.
      const xText = spec.x.unit ? `${exact.format(x)} ${spec.x.unit}` : exact.format(x)
      return { heading: xHeading(spec, xText), rows, guide: r(at) }
    },
  }
}

export interface TableRows {
  caption: string
  head: string[]
  rows: string[][]
}

/**
 * The table: one row per x position (category for bar) and one column per
 * series, every point, never thinned. Where series have different x, rows
 * are every distinct x, sorted, with blanks where a series has no point; a
 * series that repeats an x gets a row per repeat.
 */
export function tableOf(spec: ChartSpec, drawn: readonly Series[]): TableRows {
  const yTitle = axisTitle(spec.y)
  const caption = yTitle ? `${spec.title}: ${yTitle}` : spec.title
  const head = [axisTitle(spec.x) || 'x', ...drawn.map((s) => s.name)]
  const cell = (v: number | null | undefined) => (v === null || v === undefined ? '' : exact.format(v))
  if (spec.type === 'bar') {
    const first = drawn[0]
    if (!first) return { caption, head, rows: [] }
    const categories = first.x ? (first.x as string[]) : first.y.map((_, i) => String(i + 1))
    return { caption, head, rows: categories.map((c, i) => [c, ...drawn.map((s) => cell(s.y[i]))]) }
  }
  const keyed = new Map<string, { x: number; k: number; cells: (number | null | undefined)[] }>()
  drawn.forEach((s, j) => {
    const seen = new Map<number, number>()
    s.y.forEach((y, i) => {
      const x = xAt(s, i) as number
      const k = seen.get(x) ?? 0
      seen.set(x, k + 1)
      const key = `${x}#${k}`
      let row = keyed.get(key)
      if (!row) {
        row = { x, k, cells: new Array(drawn.length) }
        keyed.set(key, row)
      }
      row.cells[j] = y
    })
  })
  const rows = [...keyed.values()]
    .sort((a, b) => a.x - b.x || a.k - b.k)
    .map((row) => [exact.format(row.x), ...Array.from({ length: drawn.length }, (_, j) => cell(row.cells[j]))])
  return { caption, head, rows }
}
