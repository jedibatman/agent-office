import { mount, type VueWrapper } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath, URL as NodeURL } from 'node:url'
import { trackPointer } from '../../ui/pointer'
import { CHART_HEIGHT, END_LABEL_GAP } from './constants'
import ReportChart from './ReportChart.vue'
import type { ChartProblem, ChartSpec, ChartType, Series } from './spec'

// Read from disk: under the test runner a CSS import comes back empty. Node's
// URL, not jsdom's, which `fileURLToPath` doesn't take.
const css = readFileSync(fileURLToPath(new NodeURL('../report.css', import.meta.url)), 'utf8')

// The shared pointer tracker, passed through, so a test can see who starts it.
vi.mock('../../ui/pointer', async (original) => {
  const real = await original<typeof import('../../ui/pointer')>()
  return { ...real, trackPointer: vi.fn(real.trackPointer) }
})

/** jsdom has no ResizeObserver: a stub that records what it was asked to watch. */
class StubObserver {
  static made: StubObserver[] = []
  observed: Element[] = []
  disconnected = false
  constructor(readonly callback: ResizeObserverCallback) {
    StubObserver.made.push(this)
  }
  observe(el: Element): void {
    this.observed.push(el)
  }
  unobserve(): void {}
  disconnect(): void {
    this.disconnected = true
  }
}

function chart(type: ChartType, series: Series[], extra: Partial<ChartSpec> = {}): ChartSpec {
  return { id: 'c', type, title: 'T', x: { scale: 'linear' }, y: { scale: 'linear' }, series, ...extra }
}

interface Props {
  spec: ChartSpec | ChartProblem
  series?: Series[]
  interactive?: boolean
  index?: number
}

const drawn: VueWrapper[] = []

function draw({ spec, series, interactive = true, index = 0 }: Props): VueWrapper {
  const own = 'problem' in spec ? [] : spec.series
  const w = mount(ReportChart, { props: { spec, series: series ?? own, interactive, index }, attachTo: document.body })
  drawn.push(w)
  return w
}

/** Each real move lands somewhere new, as a person's pointer does. */
let at = 0
const moved = (clientX: number, clientY: number) => ({ clientX, clientY, screenX: (at += 7), screenY: at })

/** The y of each subpath start (`M x y`) in a path. */
function starts(d: string): number[] {
  return [...d.matchAll(/M\s*(-?[\d.]+)[ ,]\s*(-?[\d.]+)/g)].map((m) => Number(m[2]))
}

/**
 * The event handlers Vue bound in `root`'s subtree, as `tag:onEvent`. Vue
 * keeps them on each element under a `_vei` symbol; jsdom's own `on…`
 * plumbing, which also goes through `addEventListener`, isn't among them.
 */
function handlers(root: Element): string[] {
  return [root, ...root.querySelectorAll('*')].flatMap((el) => {
    const key = Object.getOwnPropertySymbols(el).find((k) => k.description === '_vei')
    const bound = ((key && (el as unknown as Record<symbol, unknown>)[key]) ?? {}) as Record<string, unknown>
    return Object.entries(bound)
      .filter(([, invoker]) => invoker)
      .map(([name]) => `${el.localName}:${name}`)
  })
}

/** The CSS rule for `selector` in report.css. */
function rule(selector: string): string {
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, '')
  return plain.split('}').find((r) => r.split('{')[0]?.trim() === selector)?.split('{')[1] ?? ''
}

const twoLines = (): ChartSpec =>
  chart(
    'line',
    [
      { name: 'train', x: [0, 1, 2, 3], y: [2, 1.5, 1.2, 1.0] },
      { name: 'validation', x: [0, 1, 2, 3], y: [2.1, null, 1.3, 1.02] },
    ],
    { title: 'Loss', x: { label: 'Step', scale: 'linear' }, y: { label: 'Loss', unit: 'nats', scale: 'linear' } },
  )

describe('ReportChart', () => {
  beforeEach(() => {
    StubObserver.made = []
    vi.stubGlobal('ResizeObserver', StubObserver)
  })
  afterEach(() => {
    while (drawn.length) drawn.pop()!.unmount()
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('chart_has_legend_and_end_labels', () => {
    // Two-series line chart: a legend naming both, two end labels apart.
    const line = draw({ spec: twoLines() })
    expect(line.findAll('.ao-chart-legend li').map((li) => li.text())).toEqual(['train', 'validation'])
    const labels = line.findAll('.ao-chart-end-label')
    expect(labels.map((l) => l.text())).toEqual(['train', 'validation'])
    const [a, b] = labels.map((l) => Number(l.attributes('y')))
    expect(Math.abs(a! - b!)).toBeGreaterThanOrEqual(END_LABEL_GAP)
    // Labels are text, in text ink: never a series colour.
    for (const l of labels) expect(l.classes().some((c) => c.startsWith('ao-series-'))).toBe(false)

    // Series take series-1 and series-2, in order.
    const paths = line.findAll('.ao-chart-line')
    expect(paths).toHaveLength(2)
    expect(paths[0]!.classes()).toContain('ao-series-1')
    expect(paths[1]!.classes()).toContain('ao-series-2')
    expect(line.findAll('.ao-chart-legend .ao-chart-swatch').map((s) => s.classes().find((c) => c.startsWith('ao-series-')))).toEqual([
      'ao-series-1',
      'ao-series-2',
    ])
    for (const n of [1, 2, 3, 4, 5, 6, 7, 8]) expect(rule(`.ao-series-${n}`)).toContain(`var(--ao-series-${n})`)
    // Lines are clipped at the plot's edge, past it by at most half their 2 px stroke.
    const left = Number(line.find('.ao-chart-axis').attributes('x1'))
    expect(Number(line.find('.ao-chart-clip-marks').attributes('x'))).toBe(left - 1)
    expect(line.find('.ao-chart-clip-marks .ao-chart-line').exists()).toBe(true)
    // The null in the second series breaks its line into two pieces.
    expect(starts(paths[0]!.attributes('d')!)).toHaveLength(1)
    expect(starts(paths[1]!.attributes('d')!)).toHaveLength(2)

    // Bar chart: every bar starts on the zero baseline, above or below it.
    const bar = draw({ spec: chart('bar', [{ name: 'count', x: ['north', 'south', 'west'], y: [3, -1, 5] }]) })
    const zero = bar.findAll('.ao-chart-ytick').find((t) => t.text() === '0')
    expect(zero).toBeDefined()
    const bars = bar.findAll('.ao-chart-bar')
    expect(bars).toHaveLength(1)
    const bottoms = starts(bars[0]!.attributes('d')!)
    expect(bottoms).toHaveLength(3)
    for (const y of bottoms) expect(y).toBeCloseTo(Number(zero!.attributes('y')), 1)
    expect(bar.find('.ao-chart-legend').exists()).toBe(false)

    // Single-series scatter chart: no legend, 8 px points, no end labels.
    const scatter = draw({ spec: chart('scatter', [{ name: 'runs', x: [1, 2, 3], y: [3, 1, 2] }]) })
    expect(scatter.find('.ao-chart-legend').exists()).toBe(false)
    expect(scatter.find('.ao-chart-end-label').exists()).toBe(false)
    const points = scatter.findAll('.ao-chart-point')
    expect(points).toHaveLength(1)
    expect(points[0]!.attributes('stroke-width')).toBe('8')
    expect(starts(points[0]!.attributes('d')!)).toHaveLength(3)
    // Points keep room past the edge to show whole (4 px radius and the 2 px ring).
    const plotLeft = Number(scatter.find('.ao-chart-axis').attributes('x1'))
    expect(Number(scatter.find('.ao-chart-clip-points').attributes('x'))).toBe(plotLeft - 6)
    expect(scatter.find('.ao-chart-clip-points .ao-chart-point').exists()).toBe(true)
  })

  it('chart_svg_has_summary_name', () => {
    const w = draw({
      spec: chart(
        'line',
        [
          { name: 'train', x: [0, 100, 200], y: [2.31, 1.42, 1.1] },
          { name: 'validation', x: [0, 100, 200], y: [2.35, 1.61, null] },
        ],
        { title: 'Training Loss', x: { label: 'Step', scale: 'linear' }, y: { label: 'Loss', unit: 'nats', scale: 'linear' } },
      ),
    })
    const svg = w.find('svg')
    expect(svg.attributes('role')).toBe('img')
    const name = svg.attributes('aria-label') ?? ''
    expect(name.startsWith('Line chart, Training Loss: 2 series')).toBe(true)
    expect(name).toContain('5 points')
    expect(name).toContain('Step from 0 to 200')
    expect(name).toContain('Loss from 1.1 to 2.35 nats')
    // The caption is the title.
    expect(w.find('figcaption').text()).toBe('Training Loss')
    // Plot internals and the read-out aren't announced; the notes describe the plot when they say something.
    expect(svg.find('g').attributes('aria-hidden')).toBe('true')
    expect(w.find('.ao-chart-readout').attributes('aria-hidden')).toBe('true')
    expect(svg.attributes('aria-describedby')).toBeUndefined()
    const noted = draw({ spec: chart('line', [{ name: 'a', y: [0, 1] }], { y: { scale: 'log' } }), index: 3 })
    const desc = noted.find('svg').attributes('aria-describedby')!
    expect(desc).toBe('ao-chart-3-desc')
    expect(noted.find(`[id="${desc}"]`).text()).toBe("1 point at or below zero isn't shown on the log scale")
  })

  it('chart_table_lists_every_point', async () => {
    const n = 5_000
    const x = Array.from({ length: n }, (_, i) => i)
    const w = draw({
      spec: chart('line', [
        { name: 'a', x, y: x.map((i) => (i % 97) / 10) },
        { name: 'b', x, y: x.map((i) => (i % 89) / 10) },
      ]),
    })
    // The line is drawn thinned …
    const d = w.find('.ao-chart-line').attributes('d')!
    expect(d.match(/[ML]/g)!.length).toBeLessThan(n)
    // … and the table, built only when opened, lists every point.
    const button = w.find('button.ao-chart-toggle')
    expect(button.text()).toBe('Show Table')
    expect(button.attributes('aria-expanded')).toBe('false')
    expect(w.find('table').exists()).toBe(false)

    await button.trigger('click')
    expect(button.text()).toBe('Hide Table')
    expect(button.attributes('aria-expanded')).toBe('true')
    expect(w.findAll('table tbody tr')).toHaveLength(n)
    expect(w.findAll('table thead th').map((th) => th.text())).toEqual(['x', 'a', 'b'])
    const box = w.find(`#${button.attributes('aria-controls')}`)
    expect(box.attributes('hidden')).toBeUndefined()
    // The open box takes focus, so a keyboard can scroll it; each row is headed by its x.
    expect(box.attributes('tabindex')).toBe('0')
    expect(box.attributes('role')).toBe('region')
    const rowHead = w.find('table tbody tr th')
    expect(rowHead.attributes('scope')).toBe('row')
    expect(rowHead.text()).toBe('0')

    await button.trigger('click')
    expect(button.text()).toBe('Show Table')
    expect(button.attributes('aria-expanded')).toBe('false')
    expect(w.find('table').exists()).toBe(false)
    expect(box.attributes('hidden')).toBeDefined()
    expect(box.attributes('tabindex')).toBeUndefined()
  })

  it('still_chart_has_no_table_or_listeners', async () => {
    vi.mocked(trackPointer).mockClear()
    const still = draw({ spec: twoLines(), interactive: false })
    // A still chart never starts the shared pointer tracker (a document listener) …
    expect(trackPointer).not.toHaveBeenCalled()
    // … and Vue bound no handler on any of the chart's elements.
    expect(handlers(still.element)).toEqual([])
    expect(StubObserver.made).toHaveLength(0)
    expect(still.find('svg').exists()).toBe(true)
    expect(still.find('button').exists()).toBe(false)
    expect(still.find('table').exists()).toBe(false)
    expect(still.find('.ao-chart-table-box').exists()).toBe(false)
    expect(still.find('.ao-chart-readout').exists()).toBe(false)
    await still.find('svg').trigger('pointermove', moved(60, 100))
    expect(still.find('.ao-chart-readout').exists()).toBe(false)
    expect(still.find('.ao-chart-guide').exists()).toBe(false)

    // A report view's chart listens for the pointer (so the checks can fail),
    // watches its width, and lets go when unmounted.
    const live = draw({ spec: twoLines() })
    expect(trackPointer).toHaveBeenCalled()
    expect(handlers(live.element)).toEqual(expect.arrayContaining(['svg:onPointerleave', 'svg:onPointermove', 'button:onClick']))
    expect(StubObserver.made).toHaveLength(1)
    const observer = StubObserver.made[0]!
    expect(observer.observed).toEqual([live.element])
    observer.callback([{ contentRect: { width: 400 } } as ResizeObserverEntry], observer as unknown as ResizeObserver)
    await live.vm.$nextTick()
    expect(live.find('svg').attributes('width')).toBe('400')
    live.unmount()
    drawn.pop()
    expect(observer.disconnected).toBe(true)
  })

  it('chart_draws_waiting_and_problem_messages', async () => {
    // Each message box takes plot height, so data arriving moves nothing below.
    expect(rule('.ao-chart-message')).toMatch(new RegExp(`min-height:\\s*${CHART_HEIGHT}px`))

    const waiting = draw({ spec: chart('line', []) })
    expect(waiting.find('.ao-chart-message').text()).toBe('Waiting for data')
    expect(waiting.find('svg').exists()).toBe(false)
    expect(waiting.find('.ao-chart-notes').exists()).toBe(true)

    const problem = draw({ spec: { problem: "the chart's spec isn't valid JSON" } })
    expect(problem.find('.ao-chart-message').text()).toBe("This chart can't be drawn: the chart's spec isn't valid JSON")
    expect(problem.find('svg').exists()).toBe(false)
    // A spec that can't be read only changes with a new body: no toggle, no dead tab stop.
    expect(problem.find('button').exists()).toBe(false)
    expect(problem.find('.ao-chart-table-box').exists()).toBe(false)

    const fatal = draw({ spec: chart('line', []), series: [{ name: 's', x: ['a', 'b'], y: [1, 2] }] })
    expect(fatal.find('.ao-chart-message').text()).toMatch(/^This chart can't be drawn: series “s” has text x values/)
    expect(fatal.find('svg').exists()).toBe(false)
    // The toggle stays in place, marked unavailable, so a redraw never takes it from under focus.
    expect(fatal.find('button').attributes('aria-disabled')).toBe('true')
    // It says why it does nothing: the chart's title, then its message.
    const said = fatal.find('button').attributes('aria-describedby')!.split(' ')
    expect(said.map((id) => fatal.find(`[id="${id}"]`).text())).toEqual(['T', fatal.find('.ao-chart-message').text()])

    // Notes, while the chart draws: hidden scatter series and log-scale zeros.
    const five = Array.from({ length: 5 }, (_, i) => ({ name: `s${i}`, x: [1, 2], y: [i, i + 1] }))
    const notes = draw({ spec: chart('scatter', [], { y: { scale: 'log' } }), series: five })
    expect(notes.findAll('.ao-chart-point')).toHaveLength(3)
    expect(notes.find('.ao-chart-notes').text()).toBe(
      "2 more series aren't drawn; scatter charts show at most 3. 1 point at or below zero isn't shown on the log scale",
    )
    // The table is the accessible copy of the data: it has every series, drawn or not.
    await notes.find('button.ao-chart-toggle').trigger('click')
    expect(notes.findAll('table thead th').map((th) => th.text())).toEqual(['x', 's0', 's1', 's2', 's3', 's4'])
  })

  it('chart_markup_has_no_style_attribute', async () => {
    const charts = [
      draw({ spec: twoLines() }),
      draw({ spec: chart('bar', [{ name: 'n', x: ['a', 'b'], y: [1, 2] }, { name: 'm', x: ['a', 'b'], y: [2, 1] }]) }),
      draw({ spec: chart('scatter', [{ name: 'p', x: [1, 2], y: [1, 2] }]) }),
      draw({ spec: twoLines(), interactive: false }),
      draw({ spec: chart('line', []) }),
      draw({ spec: { problem: 'no' } }),
    ]
    for (const w of charts) {
      expect(w.html()).not.toMatch(/\sstyle=/)
      expect(w.html()).not.toMatch(/<style/)
    }
    // The read-out shows only on a real pointer move, placed through the CSSOM.
    const line = charts[0]!
    const readout = line.find('.ao-chart-readout')
    expect(readout.attributes('hidden')).toBeDefined()
    await line.find('svg').trigger('pointermove', moved(60, 100))
    expect(readout.attributes('hidden')).toBeUndefined()
    const box = readout.element as HTMLElement
    expect(box.style.top).not.toBe('')
    expect(box.style.left !== '' || box.style.right !== '').toBe(true)
    expect(readout.text()).toContain('Step 0')
    expect(readout.text()).toContain('train')
    expect(readout.text()).toContain('2 nats')
    expect(readout.text()).toContain('validation')
    expect(readout.text()).toContain('2.1 nats')
    expect(line.find('.ao-chart-guide').exists()).toBe(true)
    await line.find('svg').trigger('pointerleave')
    expect(readout.attributes('hidden')).toBeDefined()
  })

  it('chart_read_out_needs_a_real_move', async () => {
    const w = draw({ spec: twoLines() })
    const readout = () => w.find('.ao-chart-readout')
    const here = moved(60, 100)
    await w.find('svg').trigger('pointermove', here)
    expect(readout().attributes('hidden')).toBeUndefined()
    await w.find('svg').trigger('pointerleave')
    // A move at the same screen place is the layout shifting under a still pointer: nothing shows.
    await w.find('svg').trigger('pointermove', here)
    expect(readout().attributes('hidden')).toBeDefined()

    // A read-out showing when the data goes away doesn't come back with new data on its own.
    await w.find('svg').trigger('pointermove', moved(60, 100))
    expect(readout().attributes('hidden')).toBeUndefined()
    await w.setProps({ series: [] })
    expect(w.find('.ao-chart-message').text()).toBe('Waiting for data')
    await w.setProps({ series: twoLines().series })
    expect(readout().attributes('hidden')).toBeDefined()
    expect(w.find('.ao-chart-guide').exists()).toBe(false)
    await w.find('svg').trigger('pointermove', moved(60, 100))
    expect(readout().attributes('hidden')).toBeUndefined()
  })

  it('hover_marks_stay_inside_the_plot', async () => {
    // Data runs past an explicit x.max; the pointer in the right margin picks a point that isn't drawn.
    const xs = Array.from({ length: 101 }, (_, i) => i)
    const line = draw({
      spec: chart('line', [{ name: 'a', x: xs, y: xs }], { x: { scale: 'linear', max: 50 } }),
    })
    await line.find('svg').trigger('pointermove', moved(635, 100))
    expect(line.find('.ao-chart-guide').exists()).toBe(false)
    await line.find('svg').trigger('pointermove', moved(200, 100))
    expect(line.find('.ao-chart-guide').exists()).toBe(true)

    const scatter = draw({
      spec: chart('scatter', [{ name: 'a', x: xs, y: xs }], { x: { scale: 'linear', max: 50 } }),
    })
    await scatter.find('svg').trigger('pointermove', moved(635, 120))
    expect(scatter.find('.ao-chart-hover-ring').exists()).toBe(false)
  })

  it('chart_ids_follow_index', () => {
    const first = draw({ spec: twoLines(), index: 0 })
    const second = draw({ spec: twoLines(), index: 1 })
    const ids = [first, second].map((w) => {
      const controls = w.find('button.ao-chart-toggle').attributes('aria-controls')!
      // Each button names a box inside its own chart.
      expect(w.find(`[id="${controls}"]`).exists()).toBe(true)
      return controls
    })
    expect(ids).toEqual(['ao-chart-0-table', 'ao-chart-1-table'])
    // Every toggle reads "Show Table"; each is described by its own chart's title.
    for (const [i, w] of [first, second].entries()) {
      const toggle = w.find('button.ao-chart-toggle')
      expect(toggle.text()).toBe('Show Table')
      expect(toggle.attributes('aria-describedby')).toBe(`ao-chart-${i}-title`)
      expect(w.find(`[id="ao-chart-${i}-title"]`).element.localName).toBe('figcaption')
    }
    expect(document.querySelectorAll('#ao-chart-0-table')).toHaveLength(1)
    expect(document.querySelectorAll('#ao-chart-1-table')).toHaveLength(1)
  })
  it('state_change_keeps_focus_on_the_table_toggle', async () => {
    const w = draw({ spec: twoLines() })
    const toggle = () => w.find('button.ao-chart-toggle')
    const focused = () => document.activeElement
    const button = toggle().element as HTMLButtonElement
    button.focus()
    expect(focused()).toBe(button)

    // Data goes away, then comes back unreadable: the toggle stays, unavailable, with focus.
    for (const [k, series] of [[], [{ name: 's', x: ['a', 'b'], y: [1, 2] }]].entries()) {
      await w.setProps({ series })
      expect(w.find('.ao-chart-message').exists()).toBe(true)
      expect(toggle().element).toBe(button)
      expect(focused()).toBe(button)
      expect(toggle().attributes('aria-disabled')).toBe('true')
      expect(toggle().attributes('disabled')).toBeUndefined()
      // Pressing it (once) does nothing.
      if (k === 0) await toggle().trigger('click')
      expect(toggle().text()).toBe('Show Table')
      expect(toggle().attributes('aria-expanded')).toBe('false')
      expect(w.find('table').exists()).toBe(false)
    }

    // Drawable again: the press while unavailable left the table shut, and the toggle works.
    await w.setProps({ series: twoLines().series })
    expect(toggle().attributes('aria-disabled')).toBeUndefined()
    expect(toggle().attributes('aria-expanded')).toBe('false')
    expect(w.find('table').exists()).toBe(false)
    await toggle().trigger('click')
    expect(toggle().attributes('aria-expanded')).toBe('true')
    const box = w.find('.ao-chart-table-box').element as HTMLElement
    box.focus()
    expect(focused()).toBe(box)

    // Focus in the open table when the data goes: it moves to the toggle, never to the page.
    await w.setProps({ series: [] })
    expect(w.find('.ao-chart-table-box').element).toBe(box)
    expect(box.hidden).toBe(true)
    expect(focused()).toBe(button)
    expect(toggle().text()).toBe('Show Table')
    expect(toggle().attributes('aria-expanded')).toBe('false')
    // The table the person opened shows again with the next data.
    await w.setProps({ series: twoLines().series })
    expect(toggle().attributes('aria-expanded')).toBe('true')
    expect(w.find('table').exists()).toBe(true)
    expect(focused()).toBe(button)
  })
})
