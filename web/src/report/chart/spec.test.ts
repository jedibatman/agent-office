import { describe, expect, it } from 'vitest'
import { MAX_POINTS_PER_SERIES } from './constants'
import { type ChartProblem, type ChartSpec, type Series, checkForType, isChartProblem, readSpec, resolveSeries } from './spec'

const LINE = {
  id: 'loss',
  type: 'line',
  title: 'Training Loss',
  x: { label: 'Step' },
  y: { label: 'Loss', unit: 'nats', scale: 'log', min: 0.5, max: 3 },
  series: [
    { name: 'train', x: [0, 100, 200], y: [2.31, 1.42, 1.1] },
    { name: 'validation', x: [0, 100, 200], y: [2.35, 1.61, null] },
  ],
}

const BAR = {
  id: 'by-area',
  type: 'bar',
  title: 'Time by Area',
  x: { label: 'Area', unit: 'files' },
  series: [
    { name: 'before', x: ['web', 'core'], y: [3, 4] },
    { name: 'after', x: ['web', 'core'], y: [2, null] },
  ],
}

function read(spec: unknown): ChartSpec | ChartProblem {
  return readSpec(JSON.stringify(spec))
}

function problemOf(spec: unknown): string {
  const out = read(spec)
  if (!isChartProblem(out)) throw new Error(`expected a problem for ${JSON.stringify(spec)}`)
  return out.problem
}

function spec(over: Record<string, unknown>): ChartSpec {
  const out = read({ ...LINE, ...over })
  if (isChartProblem(out)) throw new Error(out.problem)
  return out
}

describe('chart specs', () => {
  it('read_spec_accepts_checked_specs_and_names_problems', () => {
    // A full line spec reads whole, with the axes' scales filled in.
    expect(read(LINE)).toEqual({
      id: 'loss',
      type: 'line',
      title: 'Training Loss',
      x: { label: 'Step', scale: 'linear' },
      y: { label: 'Loss', unit: 'nats', scale: 'log', min: 0.5, max: 3 },
      series: LINE.series,
    })
    expect(isChartProblem(read(BAR))).toBe(false)
    // The least a spec can be: no axes, no series. Optional fields may be null.
    expect(read({ id: 'a', type: 'scatter', title: 'T' })).toEqual({
      id: 'a',
      type: 'scatter',
      title: 'T',
      x: { scale: 'linear' },
      y: { scale: 'linear' },
      series: [],
    })
    expect(isChartProblem(read({ id: 'a', type: 'scatter', title: 'T', x: null, y: { label: null } }))).toBe(false)
    // Positions 1, 2, 3 … when x is left out; a line's x may repeat.
    expect(isChartProblem(read({ ...LINE, series: [{ name: 'a', y: [1, 2] }] }))).toBe(false)
    expect(isChartProblem(read({ ...LINE, series: [{ name: 'a', x: [1, 1, 2], y: [1, 2, 3] }] }))).toBe(false)
    expect(isChartProblem(read({ ...BAR, series: [{ name: 'a', y: [1, 2] }, { name: 'b', y: [3, 4] }] }))).toBe(false)
    // Limits are inclusive.
    expect(isChartProblem(read({ ...LINE, id: 'a'.repeat(64), title: 'T'.repeat(200) }))).toBe(false)
    expect(isChartProblem(read({ ...LINE, title: '😀'.repeat(200) }))).toBe(false)

    // Never a throw; a problem with a reason instead.
    for (const text of ['', 'not json', '{"id":', '[1]', 'null', '"chart"', '42']) {
      const out = readSpec(text)
      expect(isChartProblem(out)).toBe(true)
      expect((out as ChartProblem).problem.length).toBeGreaterThan(0)
    }

    const series = (s: unknown[]) => ({ ...LINE, series: s })
    const bar = (s: unknown[], x: unknown = BAR.x) => ({ ...BAR, x, series: s })
    const cases: [unknown, string][] = [
      // The spec itself.
      [{ ...LINE, colour: 'red' }, 'colour'],
      [{ ...LINE, id: undefined }, 'id'],
      [{ ...LINE, id: 'Loss' }, 'id'],
      [{ ...LINE, id: '' }, 'id'],
      [{ ...LINE, id: 'a'.repeat(65) }, 'id'],
      [{ ...LINE, id: 7 }, 'id'],
      [{ ...LINE, type: 'pie' }, 'type'],
      [{ ...LINE, type: undefined }, 'type'],
      [{ ...LINE, title: '' }, 'title'],
      [{ ...LINE, title: 'T'.repeat(201) }, 'title'],
      [{ ...LINE, title: null }, 'title'],
      // Axes.
      [{ ...LINE, x: [] }, 'x'],
      [{ ...LINE, y: { label: 'L', ticks: 4 } }, 'y.ticks'],
      [{ ...LINE, y: { label: 'L'.repeat(81) } }, 'y.label'],
      [{ ...LINE, y: { unit: 'u'.repeat(25) } }, 'y.unit'],
      [{ ...LINE, y: { unit: 3 } }, 'y.unit'],
      [{ ...LINE, y: { scale: 'sqrt' } }, 'y.scale'],
      [{ ...LINE, y: { min: '0' } }, 'y.min'],
      [{ ...LINE, y: { min: 3, max: 1 } }, 'y.min'],
      [{ ...LINE, y: { min: 1, max: 1 } }, 'y.min'],
      [{ ...BAR, x: { label: 'Area', scale: 'linear' } }, 'x.scale'],
      [{ ...BAR, x: { min: 0 } }, 'x.min'],
      [{ ...BAR, x: { max: 9 } }, 'x.max'],
      // Series.
      [{ ...LINE, series: {} }, 'series'],
      [{ ...LINE, series: null }, 'series'],
      [series(Array.from({ length: 9 }, (_, i) => ({ name: `s${i}`, y: [1] }))), 'series'],
      [{ ...LINE, type: 'scatter', series: Array.from({ length: 4 }, (_, i) => ({ name: `s${i}`, y: [1] })) }, 'series'],
      [series(['train']), 'series[0]'],
      [series([{ name: 'a', y: [1], colour: 'red' }]), 'series[0].colour'],
      [series([{ y: [1] }]), 'series[0].name'],
      [series([{ name: '', y: [1] }]), 'series[0].name'],
      [series([{ name: 'n'.repeat(81), y: [1] }]), 'series[0].name'],
      [series([{ name: 'a', y: [1] }, { name: 'a', y: [2] }]), 'series[1].name'],
      [series([{ name: 'a' }]), 'series[0].y'],
      [series([{ name: 'a', y: '1,2' }]), 'series[0].y'],
      [series([{ name: 'a', y: [1, '2'] }]), 'series[0].y'],
      [series([{ name: 'a', y: Array.from({ length: MAX_POINTS_PER_SERIES + 1 }, () => 1) }]), 'series[0].y'],
      [series([{ name: 'a', x: [1, 2], y: [1, 2, 3] }]), 'series[0].x'],
      [series([{ name: 'a', x: [1, null], y: [1, 2] }]), 'series[0].x'],
      [series([{ name: 'a', x: ['a', 'b'], y: [1, 2] }]), 'series[0].x'],
      [series([{ name: 'a', x: [1, 3, 2, 1], y: [1, 2, 3, 4] }]), 'series[0].x[2]'],
      [{ ...LINE, type: 'scatter', series: [{ name: 'a', x: ['a'], y: [1] }] }, 'series[0].x'],
      [bar([{ name: 'a', x: [1, 2], y: [1, 2] }]), 'series[0].x'],
      [bar([{ name: 'a', x: ['', 'b'], y: [1, 2] }]), 'series[0].x'],
      [bar([{ name: 'a', x: ['c'.repeat(81)], y: [1] }]), 'series[0].x'],
      [bar([{ name: 'a', y: [1, 2] }, { name: 'b', y: [1] }]), 'series[1].y'],
      [bar([{ name: 'a', x: ['p', 'q'], y: [1, 2] }, { name: 'b', x: ['p', 'r'], y: [1, 2] }]), 'series[1].x'],
      // A series without x differs from one listing "1", "2", as the service compares them.
      [bar([{ name: 'a', x: ['1', '2'], y: [1, 2] }, { name: 'b', y: [3, 4] }]), 'series[1].x'],
      [bar([{ name: 'a', x: Array.from({ length: 101 }, (_, i) => `c${i}`), y: Array.from({ length: 101 }, () => 1) }]), 'series[0].y'],
      [bar([{ name: 'a', y: Array.from({ length: 101 }, () => 1) }]), 'series[0].y'],
    ]
    // Numbers JSON can write but a double can't hold.
    const huge = (json: string) => (readSpec(json) as ChartProblem).problem
    expect(huge('{"id":"a","type":"line","title":"T","y":{"max":1e999}}')).toMatch(/^y\.max /)
    expect(huge('{"id":"a","type":"line","title":"T","series":[{"name":"a","y":[1,-1e999]}]}')).toMatch(/^series\[0\]\.y /)
    // Text the service can't hold: a lone surrogate (JSON can escape one; serde refuses it).
    const lone = (fields: string) => (readSpec(`{"id":"a","type":"bar",${fields}}`) as ChartProblem).problem ?? ''
    const S = String.raw`\ud800`
    expect(lone(`"title":"T${S}"`)).toMatch(/^title /)
    expect(lone(`"title":"T","x":{"label":"${S}"}`)).toMatch(/^x\.label /)
    expect(lone(`"title":"T","y":{"unit":"a${S}b"}`)).toMatch(/^y\.unit /)
    expect(lone(`"title":"T","series":[{"name":"${S}","y":[1]}]`)).toMatch(/^series\[0\]\.name /)
    expect(lone(`"title":"T","series":[{"name":"a","x":["${S}"],"y":[1]}]`)).toMatch(/^series\[0\]\.x /)
    // A pair is one character and reads fine.
    expect(isChartProblem(readSpec(`{"id":"a","type":"bar","title":"${String.raw`\ud83d\ude00`}"}`))).toBe(false)
    for (const [bad, path] of cases) {
      const problem = problemOf(bad)
      expect(problem.startsWith(`${path} `), `${problem} (wanted ${path})`).toBe(true)
    }
  })

  it('resolve_series_prefers_state', () => {
    const inline = spec({})
    const live: Series[] = [{ name: 'train', x: [0, 1, 2, 3], y: [3, 2, 1, 0.5] }]
    // State replaces the inline series whole.
    expect(resolveSeries(inline, { charts: { loss: { series: live } } })).toEqual(live)
    expect(resolveSeries(inline, { charts: { loss: { series: [] } } })).toEqual([])
    // No state for this id: the block's own series.
    expect(resolveSeries(inline, { charts: { other: { series: live } } })).toEqual(inline.series)
    expect(resolveSeries(inline, { status: 'running' })).toEqual(inline.series)
    expect(resolveSeries(inline, null)).toEqual(inline.series)
    expect(resolveSeries(inline, undefined)).toEqual(inline.series)
    // Neither: none, which draws "Waiting for data".
    const empty = spec({ series: undefined })
    expect(resolveSeries(empty, {})).toEqual([])
    // State has no type: strings in x read here; checkForType judges them for the chart.
    const words: Series[] = [{ name: 'a', x: ['p', 'q'], y: [1, null] }]
    expect(resolveSeries(empty, { charts: { loss: { series: words } } })).toEqual(words)
    // State the service would have refused is ignored, never thrown on.
    for (const bad of [
      { charts: { loss: { series: 'nope' } } },
      { charts: { loss: { series: [{ name: 'a', y: ['1'] }] } } },
      { charts: { loss: { series: [{ name: 'a', x: [1, 'b'], y: [1, 2] }] } } },
      { charts: { loss: { series: [{ name: 'a', x: [1], y: [1, 2] }] } } },
      { charts: { loss: { series: [{ name: 'a', y: [1] }, { name: 'a', y: [1] }] } } },
      { charts: { loss: {} } },
      { charts: { loss: null } },
      { charts: [] },
    ]) {
      expect(resolveSeries(inline, bad)).toEqual(inline.series)
    }
  })

  it('check_for_type_reports_problems', () => {
    const clean = { fatal: null, hiddenSeries: 0, nonPositive: 0 }
    expect(checkForType(spec({}), spec({}).series)).toEqual(clean)
    expect(checkForType(spec({}), [])).toEqual(clean)

    // Scatter with 5 series and a log zero: both notes, no fatal.
    const scatter = spec({ type: 'scatter', y: { scale: 'log' }, series: undefined })
    const five: Series[] = Array.from({ length: 5 }, (_, i) => ({ name: `s${i}`, x: [1, 2, 3], y: [i === 1 ? 0 : 1, 2, 3] }))
    expect(checkForType(scatter, five)).toEqual({ fatal: null, hiddenSeries: 2, nonPositive: 1 })
    // Values in series that aren't drawn aren't counted; nulls are gaps, not values.
    five[4]!.y = [0, -1, null]
    five[0]!.y = [null, 2, 3]
    expect(checkForType(scatter, five)).toEqual({ fatal: null, hiddenSeries: 2, nonPositive: 1 })
    // A log x axis counts a point once, however many of its values are at or below zero.
    const logBoth = spec({ type: 'scatter', x: { scale: 'log' }, y: { scale: 'log' }, series: undefined })
    expect(checkForType(logBoth, [{ name: 'a', x: [0, 1, -2], y: [0, -1, 5] }]).nonPositive).toBe(3)
    expect(checkForType(logBoth, [{ name: 'a', y: [1, 2] }]).nonPositive).toBe(0)

    // Each fatal, with a reason.
    const fatal = (s: ChartSpec, series: Series[]) => checkForType(s, series).fatal
    const words: Series[] = [{ name: 'a', x: ['p', 'q'], y: [1, 2] }]
    expect(fatal(spec({}), words)).toMatch(/text/)
    expect(fatal(spec({ type: 'scatter', series: undefined }), words)).toMatch(/text/)
    expect(fatal(spec({}), [{ name: 'a', x: [1, 3, 2], y: [1, 2, 3] }])).toMatch(/goes down/)
    expect(fatal(spec({}), [{ name: 'a', x: [2, 1, 3], y: [1, 2, 3] }])).toMatch(/goes down/)

    const barSpec = read(BAR) as ChartSpec
    expect(checkForType(barSpec, barSpec.series)).toEqual(clean)
    expect(fatal(barSpec, [{ name: 'a', x: [1, 2], y: [1, 2] }])).toMatch(/numbers/)
    expect(fatal(barSpec, [{ name: 'a', y: [1, 2] }, { name: 'b', y: [1] }])).toMatch(/length/)
    expect(
      fatal(barSpec, [
        { name: 'a', x: ['p', 'q'], y: [1, 2] },
        { name: 'b', x: ['p', 'r'], y: [1, 2] },
      ]),
    ).toMatch(/categories/)
    expect(fatal(barSpec, [{ name: 'a', x: ['1'], y: [1] }, { name: 'b', y: [2] }])).toMatch(/categories/)
    expect(fatal(barSpec, [{ name: 'a', y: Array.from({ length: 101 }, () => 1) }])).toMatch(/100/)
    expect(fatal(barSpec, [{ name: 'a', y: Array.from({ length: 100 }, () => 1) }])).toBeNull()
    // A fatal chart draws no notes.
    const broken = checkForType(scatter, [...five, { name: 'w', x: ['p'], y: [0] }])
    expect(broken.fatal).toMatch(/text/)
    expect(broken).toMatchObject({ hiddenSeries: 0, nonPositive: 0 })
  })
})
