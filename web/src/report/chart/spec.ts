// Chart specs: reading a chart block's JSON, picking its points (the block's
// own or the report's live state), and the checks a chart's type puts on
// state, which the service can't make because state has no type.
//
// The service checks every chart block when a report is published, and
// `readSpec` makes the same checks again, so a block the service never saw
// (raw HTML in Markdown can forge the marker) is held to the same rules.
// Nothing here throws: a spec that can't be read is a `ChartProblem`.

import {
  CHART_ID,
  MAX_AXIS_LABEL_CHARS,
  MAX_BAR_CATEGORIES,
  MAX_CATEGORY_CHARS,
  MAX_CHART_TITLE_CHARS,
  MAX_POINTS_PER_SERIES,
  MAX_SCATTER_SERIES,
  MAX_SERIES,
  MAX_SERIES_NAME_CHARS,
  MAX_UNIT_CHARS,
} from './constants'

export type ChartType = 'line' | 'bar' | 'scatter'
export type AxisScale = 'linear' | 'log'

export interface Axis {
  label?: string
  unit?: string
  /** `linear` when the spec leaves it out. */
  scale: AxisScale
  min?: number
  max?: number
}

export interface Series {
  name: string
  /** Numbers or categories, one per `y`; left out, the points sit at 1, 2, 3 …. */
  x?: number[] | string[]
  /** A `null` is a gap. */
  y: (number | null)[]
}

export interface ChartSpec {
  id: string
  type: ChartType
  title: string
  x: Axis
  y: Axis
  /** Empty when the block has none. */
  series: Series[]
}

/** Why a chart can't be drawn, in words for the page. */
export interface ChartProblem {
  problem: string
}

export interface TypeCheck {
  /** Set when the chart can't be drawn at all; the notes are then 0. */
  fatal: string | null
  /** Scatter series past the first 3, which aren't drawn. */
  hiddenSeries: number
  /** Drawn points at or below zero on a log axis, which are skipped. */
  nonPositive: number
}

export function isChartProblem(value: ChartSpec | ChartProblem): value is ChartProblem {
  return 'problem' in value
}

/** A failed check: `path` names the field from the spec's top, as the service does. */
class Refused extends Error {
  constructor(
    readonly path: string,
    readonly reason: string,
  ) {
    super(`${path} ${reason}`)
  }
}

type Json = Record<string, unknown>

function isObject(value: unknown): value is Json {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/** Length in characters (Unicode scalar values), as the service counts. */
function chars(text: string): number {
  return Array.from(text).length
}

function only(obj: Json, fields: readonly string[], path: string, what: string): void {
  for (const key of Object.keys(obj)) {
    if (!fields.includes(key)) throw new Refused(path ? `${path}.${key}` : key, `isn't ${what} field`)
  }
}

/** A field's value, with `null` read as absent (as the service reads optional fields). */
function optional(obj: Json, key: string): unknown {
  return obj[key] ?? undefined
}

/**
 * A lone UTF-16 surrogate: JSON can escape one, but the service's parser
 * refuses it. (`String.prototype.isWellFormed` is past this build's lib.)
 */
const LONE_SURROGATE = /\p{Surrogate}/u

function wellFormed(value: string): boolean {
  return !LONE_SURROGATE.test(value)
}

function text(value: unknown, path: string, min: number, max: number): string {
  if (typeof value !== 'string' || !wellFormed(value) || chars(value) < min || chars(value) > max) {
    throw new Refused(path, min > 0 ? `must be text of ${min}–${max} characters` : `must be text of at most ${max} characters`)
  }
  return value
}

function finite(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value)
}

function readAxis(value: unknown, path: string, barX: boolean): Axis {
  if (value === undefined) return { scale: 'linear' }
  if (!isObject(value)) throw new Refused(path, 'must be an object')
  only(value, ['label', 'unit', 'scale', 'min', 'max'], path, 'an axis')
  const axis: Axis = { scale: 'linear' }
  const label = optional(value, 'label')
  if (label !== undefined) axis.label = text(label, `${path}.label`, 0, MAX_AXIS_LABEL_CHARS)
  const unit = optional(value, 'unit')
  if (unit !== undefined) axis.unit = text(unit, `${path}.unit`, 0, MAX_UNIT_CHARS)
  for (const key of ['scale', 'min', 'max'] as const) {
    if (barX && optional(value, key) !== undefined) throw new Refused(`${path}.${key}`, "isn't allowed on a bar chart's x axis")
  }
  const scale = optional(value, 'scale')
  if (scale !== undefined) {
    if (scale !== 'linear' && scale !== 'log') throw new Refused(`${path}.scale`, 'must be linear or log')
    axis.scale = scale
  }
  for (const key of ['min', 'max'] as const) {
    const bound = optional(value, key)
    if (bound === undefined) continue
    if (!finite(bound)) throw new Refused(`${path}.${key}`, 'must be a number')
    axis[key] = bound
  }
  if (axis.min !== undefined && axis.max !== undefined && axis.min >= axis.max) {
    throw new Refused(`${path}.min`, `must be below ${path}.max`)
  }
  return axis
}

/**
 * One series, by the rules every chart shares (and chart state follows):
 * a name, `y` numbers or nulls, `x` all numbers or all categories, one per `y`.
 */
function readOneSeries(value: unknown, path: string): Series {
  if (!isObject(value)) throw new Refused(path, 'must be an object')
  only(value, ['name', 'x', 'y'], path, 'a series')
  const name = text(value.name, `${path}.name`, 1, MAX_SERIES_NAME_CHARS)
  const y = value.y
  if (!Array.isArray(y)) throw new Refused(`${path}.y`, 'must be a list of numbers and nulls')
  // Length first, so an oversized list isn't walked.
  if (y.length > MAX_POINTS_PER_SERIES) {
    throw new Refused(`${path}.y`, `must hold at most ${MAX_POINTS_PER_SERIES.toLocaleString()} points`)
  }
  if (!y.every((v) => v === null || finite(v))) throw new Refused(`${path}.y`, 'must be a list of numbers and nulls')
  const series: Series = { name, y: y as (number | null)[] }
  const x = optional(value, 'x')
  if (x === undefined) return series
  if (!Array.isArray(x) || x.length !== y.length) throw new Refused(`${path}.x`, 'must be a list with one value per y')
  const categories = (v: unknown) =>
    typeof v === 'string' && wellFormed(v) && chars(v) >= 1 && chars(v) <= MAX_CATEGORY_CHARS
  if (!x.every(finite) && !x.every(categories)) {
    throw new Refused(`${path}.x`, `must be all numbers or all categories (text of 1–${MAX_CATEGORY_CHARS} characters)`)
  }
  series.x = x as number[] | string[]
  return series
}

/** A list of series with unique names, at most `max` of them. */
function readSeriesList(value: unknown, path: string, max: number, type?: ChartType): Series[] {
  if (value === undefined) return []
  if (!Array.isArray(value)) throw new Refused(path, 'must be a list of series')
  if (value.length > max) throw new Refused(path, `must hold at most ${max} series${type ? ` on a ${type} chart` : ''}`)
  const names = new Set<string>()
  return value.map((item, i) => {
    const series = readOneSeries(item, `${path}[${i}]`)
    if (names.has(series.name)) throw new Refused(`${path}[${i}].name`, "repeats another series' name")
    names.add(series.name)
    return series
  })
}

/**
 * Whether two bar series share one `x`, compared as the service compares it:
 * both without `x`, or both with the same values. A series without `x` differs
 * from one that lists "1", "2", … .
 */
function sameX(a: Series, b: Series): boolean {
  if (!a.x || !b.x) return !a.x && !b.x
  const bx = b.x
  return a.x.length === bx.length && a.x.every((v, i) => v === bx[i])
}

/** The first index where a line's `x` drops below the one before, or -1. */
function firstDrop(x: readonly number[]): number {
  return x.findIndex((v, i) => i > 0 && v < x[i - 1]!)
}

function checkSeriesForSpec(type: ChartType, list: Series[], path: string): void {
  list.forEach((series, i) => {
    const at = `${path}[${i}]`
    const x = series.x
    const hasText = x !== undefined && x.some((v) => typeof v === 'string')
    const hasNumbers = x !== undefined && x.some((v) => typeof v === 'number')
    if (type === 'bar') {
      if (hasNumbers) throw new Refused(`${at}.x`, 'must be categories (text), not numbers, on a bar chart')
      if (series.y.length > MAX_BAR_CATEGORIES) {
        throw new Refused(`${at}.y`, `must have at most ${MAX_BAR_CATEGORIES} categories on a bar chart`)
      }
      const first = list[0]!
      if (series.y.length !== first.y.length) {
        throw new Refused(`${at}.y`, "must be as long as the other series' on a bar chart")
      }
      if (!sameX(series, first)) {
        throw new Refused(`${at}.x`, "must match the other series' categories on a bar chart")
      }
      return
    }
    if (hasText) throw new Refused(`${at}.x`, `must be numbers on a ${type} chart`)
    const drop = type === 'line' && x ? firstDrop(x as number[]) : -1
    if (drop > 0) throw new Refused(`${at}.x[${drop}]`, 'is below the x before it; a line chart\'s x must never go down')
  })
}

/**
 * Reads a chart block's text: one JSON object meeting every rule the service
 * checks (fields, limits, series rules for the chart's type). A spec that
 * fails gives a problem naming the field, such as `series[1].y …`.
 */
export function readSpec(text: string): ChartSpec | ChartProblem {
  let value: unknown
  try {
    value = JSON.parse(text)
  } catch {
    return { problem: "the chart's spec isn't valid JSON" }
  }
  if (!isObject(value)) return { problem: "the chart's spec isn't a JSON object" }
  try {
    return readObject(value)
  } catch (err) {
    if (err instanceof Refused) return { problem: err.message }
    return { problem: "the chart's spec can't be read" }
  }
}

function readObject(value: Json): ChartSpec {
  only(value, ['id', 'type', 'title', 'x', 'y', 'series'], '', 'a chart')
  const id = value.id
  if (typeof id !== 'string' || !CHART_ID.test(id)) throw new Refused('id', 'must be 1–64 lowercase letters, digits or hyphens')
  const type = value.type
  if (type !== 'line' && type !== 'bar' && type !== 'scatter') throw new Refused('type', 'must be line, bar or scatter')
  const title = text(value.title, 'title', 1, MAX_CHART_TITLE_CHARS)
  const x = readAxis(optional(value, 'x'), 'x', type === 'bar')
  const y = readAxis(optional(value, 'y'), 'y', false)
  const max = type === 'scatter' ? MAX_SCATTER_SERIES : MAX_SERIES
  // Unlike other optional fields, the service refuses `"series": null`.
  const series = readSeriesList(value.series, 'series', max, type)
  checkSeriesForSpec(type, series, 'series')
  return { id, type, title, x, y, series }
}

/**
 * The series a chart draws: `state.charts[id].series` when the report's
 * state has that key, else the block's own (possibly none, which draws
 * "Waiting for data"). State replaces the block's series; it never merges.
 *
 * The service checks state on every patch, so state it would have refused
 * can't arrive; if some did, it is ignored as if absent rather than drawn.
 */
export function resolveSeries(spec: ChartSpec, state: unknown): Series[] {
  const charts = isObject(state) ? state.charts : undefined
  if (!isObject(charts) || !Object.hasOwn(charts, spec.id)) return spec.series
  const entry = charts[spec.id]
  if (!isObject(entry) || !Array.isArray(entry.series)) return spec.series
  try {
    return readSeriesList(entry.series, 'series', MAX_SERIES)
  } catch {
    return spec.series
  }
}

/**
 * The rules a chart's type puts on series the service checked without a type
 * (chart state). Fatal: text `x` on a line or scatter chart, numbers in a bar
 * chart's `x`, a line `x` that goes down, bar series of different lengths or
 * categories, more than 100 bar categories. Notes, while the chart draws:
 * scatter series past the first 3, and log-axis points at or below zero.
 */
export function checkForType(spec: ChartSpec, series: readonly Series[]): TypeCheck {
  const fatal = fatalFor(spec.type, series)
  if (fatal) return { fatal, hiddenSeries: 0, nonPositive: 0 }
  const hiddenSeries = spec.type === 'scatter' ? Math.max(0, series.length - MAX_SCATTER_SERIES) : 0
  const drawn = spec.type === 'scatter' ? series.slice(0, MAX_SCATTER_SERIES) : series
  const xLog = spec.type !== 'bar' && spec.x.scale === 'log'
  const yLog = spec.y.scale === 'log'
  let nonPositive = 0
  if (xLog || yLog) {
    for (const s of drawn) {
      s.y.forEach((y, i) => {
        if (y === null) return
        const x = s.x ? s.x[i] : i + 1
        if ((yLog && y <= 0) || (xLog && typeof x === 'number' && x <= 0)) nonPositive++
      })
    }
  }
  return { fatal: null, hiddenSeries, nonPositive }
}

function fatalFor(type: ChartType, series: readonly Series[]): string | null {
  for (const s of series) {
    const x = s.x
    if (type === 'bar') {
      if (x?.some((v) => typeof v === 'number')) return `series “${s.name}” has numbers for x; bar charts need categories`
      continue
    }
    if (x?.some((v) => typeof v === 'string')) return `series “${s.name}” has text x values; ${type} charts need numbers`
    if (type === 'line' && x && firstDrop(x as number[]) > 0) {
      return `series “${s.name}” has an x that goes down; a line chart's x must never go down`
    }
  }
  if (type !== 'bar' || series.length === 0) return null
  const first = series[0]!
  if (series.some((s) => s.y.length !== first.y.length)) return 'bar series must all have the same length'
  if (series.some((s) => !sameX(s, first))) return 'bar series must all have the same categories'
  const count = first.y.length
  if (count > MAX_BAR_CATEGORIES) return `a bar chart shows at most ${MAX_BAR_CATEGORIES} categories; this one has ${count}`
  return null
}
