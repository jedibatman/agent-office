import { type Locator, type Page, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  cli,
  commentControl,
  finishSelection,
  pair,
  patchState,
  publish,
  startService,
  stopService,
  watchForScript,
} from './harness'

// Chart blocks in Markdown reports (add-report-charts, browser-ui: Charts in
// Reports, Chart Points From Live State, Chart Read-Out, Chart Table and
// Name, Comment Offsets Skip Charts). Every test fails on any CSP violation,
// console error, page error or dialog.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** The report's host element; CSS locators reach into its open shadow root. */
const report = (page: Page) => page.locator('.report-host')
const figures = (page: Page) => report(page).locator('figure.ao-chart')
const figure = (page: Page, title: string) =>
  figures(page).filter({ has: page.locator('figcaption', { hasText: new RegExp(`^${title}$`) }) })

/** A fenced chart block holding `spec`. */
const block = (spec: unknown) => `\`\`\`chart\n${JSON.stringify(spec, null, 2)}\n\`\`\``

const LINE = {
  id: 'loss',
  type: 'line',
  title: 'Training Loss',
  x: { label: 'Step' },
  y: { label: 'Loss', unit: 'nats' },
  series: [
    { name: 'train', x: [0, 10, 20], y: [2.5, 1.5, 1.25] },
    { name: 'validation', x: [0, 10, 20], y: [2.75, 1.75, 1.5] },
  ],
}
const BAR = {
  id: 'runs',
  type: 'bar',
  title: 'Runs per Day',
  x: { label: 'Day' },
  y: { label: 'Runs' },
  series: [{ name: 'runs', x: ['Mon', 'Tue', 'Wed'], y: [3, 5, 2] }],
}
const SCATTER = {
  id: 'dots',
  type: 'scatter',
  title: 'Size and Time',
  x: { label: 'Size' },
  y: { label: 'Time' },
  series: [{ name: 'samples', x: [0, 5, 10], y: [0, 50, 100] }],
}

/** A Markdown report with the line, bar and scatter charts between paragraphs. */
const THREE = [
  '## Charts',
  '',
  'Before the line chart.',
  '',
  block(LINE),
  '',
  'Between line and bar.',
  '',
  block(BAR),
  '',
  'Between bar and scatter.',
  '',
  block(SCATTER),
  '',
  'After every chart.',
].join('\n')

/** The report's text nodes outside chart hosts, in document order. */
function reportText(page: Page): Promise<string> {
  return page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
      acceptNode: (n) =>
        n.nodeType !== Node.ELEMENT_NODE
          ? NodeFilter.FILTER_ACCEPT
          : (n as Element).hasAttribute('data-ao-chart')
            ? NodeFilter.FILTER_REJECT
            : NodeFilter.FILTER_SKIP,
    })
    let text = ''
    for (let node = walker.nextNode(); node; node = walker.nextNode()) text += node.nodeValue ?? ''
    return text
  })
}

/** Selects `wanted` in the report through the Selection API, from `from` to `to` within it, and finishes the selection. */
async function selectText(page: Page, wanted: string, from = 0, to = wanted.length): Promise<void> {
  await page.evaluate(
    ([text, a, b]) => {
      const root = document.querySelector('.report-host')?.shadowRoot
      if (!root) throw new Error('no shadow root')
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const at = (node.nodeValue ?? '').indexOf(text)
        if (at < 0) continue
        document.getSelection()?.setBaseAndExtent(node, at + a, node, at + b)
        return
      }
      throw new Error(`text not found: ${text}`)
    },
    [wanted, from, to] as const,
  )
  await finishSelection(page)
}

interface Taken {
  kind: string
  anchor: { start: number; end: number; quote: string } | null
}

async function take(): Promise<Taken[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((l) => l.trim() !== '')
    .map((l) => JSON.parse(l) as Taken)
}

test('report_draws_chart_blocks', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'charts', 'report', 'Chart Report', { format: 'markdown', body: THREE })
  await pair(page, svc, '/pages/charts')

  // Three figures, each with its title and its plot, in place of the blocks.
  await expect(figures(page)).toHaveCount(3)
  await expect(figures(page).locator('figcaption')).toHaveText(['Training Loss', 'Runs per Day', 'Size and Time'])
  await expect(figures(page).locator('svg.ao-chart-plot[role="img"]')).toHaveCount(3)
  await expect(figure(page, 'Training Loss').locator('svg.ao-chart-plot')).toHaveAttribute(
    'aria-label',
    /^Line chart, Training Loss: 2 series, 6 points/,
  )
  // One path per series, one bar in it per category.
  const bars = figure(page, 'Runs per Day').locator('path.ao-chart-bar')
  await expect(bars).toHaveCount(1)
  expect(((await bars.getAttribute('d')) ?? '').match(/M/g)).toHaveLength(3)
  // Where each block was: between the paragraphs around it, in an empty host of the UI's own.
  const order = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    return [...(root?.children ?? [])].map((e) => (e.hasAttribute('data-ao-chart') ? 'chart' : e.textContent))
  })
  expect(order).toEqual([
    'Charts',
    'Before the line chart.',
    'chart',
    'Between line and bar.',
    'chart',
    'Between bar and scatter.',
    'chart',
    'After every chart.',
  ])
  // No chart JSON shows, and no code block is left.
  const text = await report(page).evaluate((host) => host.shadowRoot?.textContent ?? '')
  for (const json of ['"series"', '"type"', '"loss"', '{']) expect(text).not.toContain(json)
  await expect(report(page).locator('pre, code')).toHaveCount(0)
  // As first drawn, nothing in the report carries a style attribute.
  expect(await report(page).locator('[style]').count()).toBe(0)
  expect(await page.evaluate(() => document.querySelectorAll('style').length)).toBe(0)
  expect(await problems()).toEqual([])
})

test('html_report_draws_chart_markup_as_code', async ({ page }) => {
  const problems = await watchForScript(page)
  const spec = JSON.stringify(LINE)
  const escaped = spec.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
  await publish(svc, 'html', 'report', 'HTML Report', {
    format: 'html',
    body: `<p>Before the code.</p><pre><code class="language-chart">${escaped}</code></pre><p>After the code.</p>`,
  })
  await pair(page, svc, '/pages/html')

  await expect(report(page).getByText('After the code.')).toBeVisible()
  await expect(report(page).locator('pre code')).toHaveText(spec)
  await expect(figures(page)).toHaveCount(0)
  await expect(report(page).locator('[data-ao-chart], svg')).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('chart_redraws_from_state_patch_without_touching_report', async ({ page }) => {
  const problems = await watchForScript(page)
  const sentence = 'The comment sits after the chart.'
  const filler = Array.from({ length: 30 }, (_, i) => `Filler paragraph ${i + 1}.`).join('\n\n')
  await publish(svc, 'live', 'report', 'Live Report', {
    format: 'markdown',
    body: [
      'Opening words to select.',
      '',
      block({ ...LINE, series: [{ name: 'train', x: [0, 10, 20], y: [2.5, 1.5, 1.25] }] }),
      '',
      sentence,
      '',
      filler,
    ].join('\n'),
  })
  await pair(page, svc, '/pages/live')
  const plot = figure(page, 'Training Loss').locator('svg.ao-chart-plot')
  await expect(plot).toHaveAttribute('aria-label', /: 1 series, 3 points/)

  // A comment on the sentence after the chart, made as a person makes one.
  const commentButton = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  await selectText(page, sentence)
  await commentButton.click()
  const form = page.getByRole('form', { name: 'Comment on the Report' })
  await form.getByRole('textbox', { name: 'Comment' }).fill('Check this.')
  await form.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(form).toHaveCount(0)
  const highlights = () =>
    page.evaluate(() => [...(CSS.highlights.get('ao-comment') ?? [])].map((r) => r.toString()))
  await expect.poll(highlights).toEqual([sentence])
  // Its offsets count the report's text only, never the chart's.
  const [taken] = await take()
  expect(taken?.anchor?.quote).toBe(sentence)
  const text = await reportText(page)
  expect(text.indexOf(sentence)).toBe(taken?.anchor?.start)

  // Scrolled a little, with other text selected outside the chart.
  await page.evaluate(() => window.scrollTo(0, 120))
  await selectText(page, 'Opening words', 0, 7)
  await expect(commentButton).toBeVisible()
  const before = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    const nodes: Node[] = []
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!node.parentElement?.closest('[data-ao-chart]')) nodes.push(node)
    }
    const range = document.getSelection()?.getComposedRanges({ shadowRoots: [root] })[0]
    const lit = [...(CSS.highlights.get('ao-comment') ?? [])][0] as Range | undefined
    const keep = window as unknown as Record<string, unknown>
    keep.__aoNodes = nodes
    keep.__aoActive = document.activeElement
    keep.__aoSelection = range && [range.startContainer, range.startOffset, range.endContainer, range.endOffset]
    keep.__aoHighlight = lit && [lit.startContainer, lit.startOffset, lit.endContainer, lit.endOffset]
    return { scroll: window.scrollY, nodes: nodes.length }
  })
  expect(before.scroll).toBe(120)

  await patchState(svc, 'live', {
    charts: {
      loss: {
        series: [
          { name: 'train', x: [0, 10, 20, 30, 40], y: [2.5, 1.5, 1.25, 1.1, 1.0] },
          { name: 'validation', x: [0, 10, 20, 30, 40], y: [2.75, 1.75, 1.5, 1.4, 1.35] },
        ],
      },
    },
  })
  // The chart draws the new points.
  await expect(plot).toHaveAttribute('aria-label', /: 2 series, 10 points/)
  await expect(figure(page, 'Training Loss').locator('.ao-chart-legend li')).toHaveText(['train', 'validation'])

  // Nothing else moved: the same text nodes, selection, highlight, focus and scroll.
  const after = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const keep = window as unknown as Record<string, unknown>
    const nodes: Node[] = []
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!node.parentElement?.closest('[data-ao-chart]')) nodes.push(node)
    }
    const old = keep.__aoNodes as Node[]
    const range = document.getSelection()?.getComposedRanges({ shadowRoots: [root] })[0]
    const lit = [...(CSS.highlights.get('ao-comment') ?? [])][0] as Range | undefined
    const same = (a: unknown, b: unknown[] | undefined) =>
      Array.isArray(a) && b !== undefined && a.length === b.length && a.every((v, i) => v === b[i])
    return {
      sameNodes: nodes.length === old.length && nodes.every((n, i) => n === old[i]),
      sameSelection: same(keep.__aoSelection, range && [range.startContainer, range.startOffset, range.endContainer, range.endOffset]),
      sameHighlight: same(keep.__aoHighlight, lit && [lit.startContainer, lit.startOffset, lit.endContainer, lit.endOffset]),
      selected: document.getSelection()?.toString(),
      sameFocus: document.activeElement === keep.__aoActive,
      scroll: window.scrollY,
    }
  })
  expect(after).toEqual({
    sameNodes: true,
    sameSelection: true,
    sameHighlight: true,
    selected: 'Opening',
    sameFocus: true,
    scroll: 120,
  })
  expect(await highlights()).toEqual([sentence])
  await expect(commentButton).toBeVisible()
  expect(await problems()).toEqual([])
})

test('chart_state_change_keeps_focus', async ({ page }) => {
  const problems = await watchForScript(page)
  const own = { id: 'loss', type: 'line', title: 'Training Loss' }
  const good = { charts: { loss: { series: [{ name: 'train', x: [0, 10, 20], y: [2.5, 1.5, 1.25] }] } } }
  await publish(
    svc,
    'focus',
    'report',
    'Focus Report',
    { format: 'markdown', body: ['Words before the chart.', '', block(own), '', 'Words after the chart.'].join('\n') },
    good,
  )
  await pair(page, svc, '/pages/focus')
  const chart = figure(page, 'Training Loss')
  const toggle = chart.locator('button.ao-chart-toggle')
  const plot = chart.locator('svg.ao-chart-plot')
  await expect(plot).toHaveCount(1)
  await toggle.focus()
  const onToggle = 'button.ao-chart-toggle'
  expect(await deepFocus(page)).toMatch(new RegExp(`^${onToggle}`))

  // The chart's state goes (no inline series: waiting), then comes back unreadable.
  await patchState(svc, 'focus', { charts: { loss: null } })
  await expect(chart.locator('.ao-chart-message')).toHaveText('Waiting for data')
  await expect(toggle).toHaveAttribute('aria-disabled', 'true')
  expect(await deepFocus(page)).toMatch(new RegExp(`^${onToggle}`))
  await patchState(svc, 'focus', { charts: { loss: { series: [{ name: 'steps', x: ['a', 'b'], y: [1, 2] }] } } })
  await expect(chart.locator('.ao-chart-message')).toHaveText(/^This chart can't be drawn: /)
  expect(await deepFocus(page)).toMatch(new RegExp(`^${onToggle}`))
  // Pressing it then does nothing.
  await page.keyboard.press('Enter')
  await expect(toggle).toHaveAttribute('aria-expanded', 'false')

  // Drawn again, the table opened and focused: the data going moves focus to the toggle, not the page.
  await patchState(svc, 'focus', good)
  await expect(plot).toHaveCount(1)
  await expect(toggle).not.toHaveAttribute('aria-disabled')
  await page.keyboard.press('Enter')
  const box = chart.locator('.ao-chart-table-box')
  await expect(box.locator('table')).toBeVisible()
  await box.focus()
  expect(await deepFocus(page)).toMatch(/^div\.ao-chart-table-box/)
  const scroll = await page.evaluate(() => window.scrollY)
  await patchState(svc, 'focus', { charts: { loss: null } })
  await expect(chart.locator('.ao-chart-message')).toHaveText('Waiting for data')
  await expect(box).toBeHidden()
  expect(await deepFocus(page)).toMatch(new RegExp(`^${onToggle}`))
  expect(await page.evaluate(() => window.scrollY)).toBe(scroll)
  expect(await problems()).toEqual([])
})

test('chart_waits_then_state_replaces_inline_series', async ({ page }) => {
  const problems = await watchForScript(page)
  const waiting = { id: 'wait', type: 'line', title: 'Waiting Chart' }
  const inline = { id: 'inline', type: 'line', title: 'Inline Chart', series: [{ name: 'own', y: [1, 2, 3] }] }
  await publish(svc, 'waits', 'report', 'Waiting Report', {
    format: 'markdown',
    body: ['First.', '', block(waiting), '', 'Second.', '', block(inline), '', 'Third.'].join('\n'),
  })
  await pair(page, svc, '/pages/waits')
  const wait = figure(page, 'Waiting Chart')
  const own = figure(page, 'Inline Chart')
  await expect(wait.locator('.ao-chart-message')).toHaveText('Waiting for data')
  await expect(wait.locator('svg')).toHaveCount(0)
  await expect(own.locator('.ao-chart-end-label')).toHaveText(['own'])

  // State gains series for the waiting chart: it draws them.
  await patchState(svc, 'waits', { charts: { wait: { series: [{ name: 'arrived', y: [4, 5] }] } } })
  await expect(wait.locator('.ao-chart-message')).toHaveCount(0)
  await expect(wait.locator('.ao-chart-end-label')).toHaveText(['arrived'])
  await expect(own.locator('.ao-chart-end-label')).toHaveText(['own'])

  // State for the inline chart replaces its own series; it never merges.
  await patchState(svc, 'waits', { charts: { inline: { series: [{ name: 'from-state', y: [9, 8, 7, 6] }] } } })
  await expect(own.locator('.ao-chart-end-label')).toHaveText(['from-state'])
  await expect(own.locator('svg.ao-chart-plot')).toHaveAttribute('aria-label', /: 1 series, 4 points/)
  await expect(wait.locator('.ao-chart-end-label')).toHaveText(['arrived'])

  // Removing that state shows the block's own series again.
  await patchState(svc, 'waits', { charts: { inline: null } })
  await expect(own.locator('.ao-chart-end-label')).toHaveText(['own'])
  expect(await problems()).toEqual([])
})

test('chart_type_problems_show_a_message', async ({ page }) => {
  const problems = await watchForScript(page)
  const scatter = { id: 'dots', type: 'scatter', title: 'Many Dots' }
  const line = { id: 'trend', type: 'line', title: 'Text Steps' }
  const log = { id: 'logged', type: 'line', title: 'Log Values', y: { scale: 'log' } }
  await publish(svc, 'types', 'report', 'Type Report', {
    format: 'markdown',
    body: [block(scatter), '', block(line), '', block(log)].join('\n'),
  })
  await pair(page, svc, '/pages/types')
  await expect(figures(page).locator('.ao-chart-message')).toHaveText(['Waiting for data', 'Waiting for data', 'Waiting for data'])

  await patchState(svc, 'types', {
    charts: {
      dots: { series: [1, 2, 3, 4, 5].map((n) => ({ name: `group ${n}`, x: [n, n + 1], y: [n, n * 2] })) },
      trend: { series: [{ name: 'steps', x: ['a', 'b', 'c'], y: [1, 2, 3] }] },
      logged: { series: [{ name: 'values', y: [10, 0, 100] }] },
    },
  })
  const dots = figure(page, 'Many Dots')
  await expect(dots.locator('.ao-chart-legend li')).toHaveText(['group 1', 'group 2', 'group 3'])
  await expect(dots.locator('.ao-chart-notes')).toHaveText("2 more series aren't drawn; scatter charts show at most 3")
  const trend = figure(page, 'Text Steps')
  await expect(trend.locator('.ao-chart-message')).toHaveText(/^This chart can't be drawn: .+/)
  await expect(trend.locator('svg')).toHaveCount(0)
  const logged = figure(page, 'Log Values')
  await expect(logged.locator('svg.ao-chart-plot')).toHaveCount(1)
  await expect(logged.locator('.ao-chart-notes')).toHaveText("1 point at or below zero isn't shown on the log scale")
  expect(await problems()).toEqual([])
})

/** A point in a chart's plot, as a share across and down its plot area, in page pixels. */
async function plotPoint(plot: Locator, across: number, down: number): Promise<{ x: number; y: number }> {
  const area = await plot.evaluate((svg) => {
    const grid = [...svg.querySelectorAll('line.ao-chart-grid')]
    const axis = svg.querySelector('line.ao-chart-axis')
    const n = (el: Element | null | undefined, a: string) => Number(el?.getAttribute(a))
    const ys = grid.map((g) => n(g, 'y1'))
    const box = svg.getBoundingClientRect()
    const scale = box.width / n(svg, 'width')
    return {
      left: box.left + n(axis, 'x1') * scale,
      right: box.left + n(axis, 'x2') * scale,
      top: box.top + Math.min(...ys) * scale,
      bottom: box.top + n(axis, 'y1') * scale,
    }
  })
  return { x: area.left + (area.right - area.left) * across, y: area.top + (area.bottom - area.top) * down }
}

test('chart_hover_reads_out_nearest_values', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'hover', 'report', 'Hover Report', {
    format: 'markdown',
    body: ['Above.', '', block(LINE), '', block(SCATTER), '', 'Below.'].join('\n'),
  })
  await pair(page, svc, '/pages/hover')
  const line = figure(page, 'Training Loss')
  const scatter = figure(page, 'Size and Time')
  await expect(line.locator('svg.ao-chart-plot')).toBeVisible()
  await expect(line.locator('.ao-chart-readout')).toBeHidden()

  // Over the line chart, just right of x = 10: the guide and a read-out of both series there.
  const near10 = await plotPoint(line.locator('svg.ao-chart-plot'), 0.55, 0.5)
  await page.mouse.move(near10.x - 40, near10.y)
  await page.mouse.move(near10.x, near10.y, { steps: 4 })
  const readout = line.locator('.ao-chart-readout')
  await expect(readout).toBeVisible()
  await expect(readout.locator('.ao-chart-readout-heading')).toHaveText('Step 10')
  await expect(readout.locator('.ao-chart-readout-row')).toHaveText([/train\s*1\.5 nats/, /validation\s*1\.75 nats/])
  await expect(line.locator('line.ao-chart-guide')).toHaveCount(1)

  // Over the scatter chart's middle point: it is ringed and read out.
  const middle = await plotPoint(scatter.locator('svg.ao-chart-plot'), 0.5, 0.5)
  await page.mouse.move(middle.x + 30, middle.y + 30)
  await page.mouse.move(middle.x + 3, middle.y + 3, { steps: 4 })
  const dot = scatter.locator('.ao-chart-readout')
  await expect(dot).toBeVisible()
  await expect(dot.locator('.ao-chart-readout-heading')).toHaveText('samples')
  await expect(dot.locator('.ao-chart-readout-row')).toHaveText([/Size\s*5/, /Time\s*50/])
  await expect(scatter.locator('circle.ao-chart-hover-ring')).toHaveCount(1)
  // The line chart's read-out went when the pointer left it.
  await expect(readout).toBeHidden()

  // Leaving hides it; the read-out's place is the only style, set through the CSSOM.
  await page.mouse.move(5, 5)
  await expect(dot).toBeHidden()
  expect(await problems()).toEqual([])
})

test('selection_in_chart_offers_no_comment', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'select', 'report', 'Select Report', {
    format: 'markdown',
    body: ['Words before the chart.', '', block(LINE), '', 'Words after the chart.'].join('\n'),
  })
  await pair(page, svc, '/pages/select')
  const chart = figure(page, 'Training Loss')
  await chart.getByRole('button', { name: 'Show Table' }).click()
  await expect(chart.locator('table td').first()).toBeVisible()
  // The chart can't be selected by hand …
  expect(await page.evaluate(() => {
    const host = document.querySelector('.report-host')?.shadowRoot?.querySelector('[data-ao-chart]')
    return host ? getComputedStyle(host).userSelect : null
  })).toBe('none')
  // Its open table can, so its values can be copied; a comment still can't start or end there.
  expect(await page.evaluate(() => {
    const box = document.querySelector('.report-host')?.shadowRoot?.querySelector('[data-ao-chart] .ao-chart-table-box')
    return box ? getComputedStyle(box).userSelect : null
  })).toBe('text')

  // Report text offers a Comment.
  const commentButton = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  await selectText(page, 'Words before')
  await expect(commentButton).toBeVisible()

  // A selection from the report text to inside the chart's table offers none.
  const ended = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    const start = walker.nextNode()
    const cell = root.querySelector('[data-ao-chart] table td')?.firstChild
    if (!start || !cell) throw new Error('no text')
    document.getSelection()?.setBaseAndExtent(start, 2, cell, 1)
    const range = document.getSelection()?.getComposedRanges({ shadowRoots: [root] })[0]
    return range?.endContainer === cell
  })
  expect(ended).toBe(true)
  await expect(commentButton).toHaveCount(0)

  // Nor does one starting inside it.
  await selectText(page, 'Words after')
  await expect(commentButton).toBeVisible()
  await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const cell = root?.querySelector('[data-ao-chart] table td')?.firstChild
    const after = [...(root?.querySelectorAll('p') ?? [])].pop()?.firstChild
    if (!cell || !after) throw new Error('no text')
    document.getSelection()?.setBaseAndExtent(cell, 0, after, 5)
  })
  await expect(commentButton).toHaveCount(0)
  expect(await problems()).toEqual([])
})

/** The element with focus, looking into the report's shadow root. */
function deepFocus(page: Page): Promise<string> {
  return page.evaluate(() => {
    let el = document.activeElement
    while (el?.shadowRoot?.activeElement) el = el.shadowRoot.activeElement
    if (!(el instanceof HTMLElement) || el === document.body) return 'nothing focused'
    const style = getComputedStyle(el)
    const shown = el.matches(':focus-visible') && style.outlineStyle !== 'none' && parseFloat(style.outlineWidth) > 0
    return `${el.localName}.${el.className}${shown ? ' (marked)' : ''}`
  })
}

test('chart_table_works_from_keyboard', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'keys', 'report', 'Keyboard Report', {
    format: 'markdown',
    body: ['Words before the chart.', '', block(LINE), '', 'Words after the chart.'].join('\n'),
  })
  await pair(page, svc, '/pages/keys')
  const chart = figure(page, 'Training Loss')
  const toggle = chart.locator('button.ao-chart-toggle')
  await expect(toggle).toHaveText('Show Table')

  // Tab from the page's heading to the chart's Show Table button.
  await page.getByRole('heading', { level: 1, name: 'Keyboard Report' }).click()
  const target = 'button.ao-chart-toggle (marked)'
  let reached = false
  for (let i = 0; i < 40 && !reached; i++) {
    await page.keyboard.press('Tab')
    reached = (await deepFocus(page)) === target
  }
  expect(reached).toBe(true)

  // Enter opens the table; focus stays on the button, marked.
  await page.keyboard.press('Enter')
  await expect(toggle).toHaveText('Hide Table')
  await expect(toggle).toHaveAttribute('aria-expanded', 'true')
  await expect(chart.locator('table')).toBeVisible()
  expect(await deepFocus(page)).toBe(target)

  // Space folds it again.
  await page.keyboard.press('Space')
  await expect(toggle).toHaveText('Show Table')
  await expect(toggle).toHaveAttribute('aria-expanded', 'false')
  await expect(chart.locator('table')).toHaveCount(0)
  expect(await deepFocus(page)).toBe(target)
  expect(await problems()).toEqual([])
})

/**
 * How many pixels differ between two screenshots of one size, by more than 16 of 255 in a colour. Chromium
 * draws a rounded corner, such as the focus ring's, a little differently from paint to paint: at most 4 such
 * pixels in 100 runs, where a highlight on the table's caption alone makes 2,914.
 */
function differingPixels(page: Page, a: Buffer, b: Buffer): Promise<number> {
  return page.evaluate(
    async (shots) => {
      const pixels = async (shot: string) => {
        const image = await createImageBitmap(new Blob([Uint8Array.from(atob(shot), (c) => c.charCodeAt(0))], { type: 'image/png' }))
        const canvas = new OffscreenCanvas(image.width, image.height).getContext('2d')
        if (!canvas) throw new Error('no canvas')
        canvas.drawImage(image, 0, 0)
        return canvas.getImageData(0, 0, image.width, image.height).data
      }
      const [one, two] = [await pixels(shots[0]), await pixels(shots[1])]
      if (one.length !== two.length) throw new Error('the screenshots differ in size')
      let count = 0
      for (let i = 0; i < one.length; i += 4) {
        if ([0, 1, 2].some((colour) => Math.abs((one[i + colour] ?? 0) - (two[i + colour] ?? 0)) > 16)) count++
      }
      return count
    },
    [a.toString('base64'), b.toString('base64')] as const,
  )
}

test('comment_across_chart_leaves_chart_unhighlighted', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'across', 'report', 'Across Report', {
    format: 'markdown',
    body: ['Words before the chart.', '', block(LINE), '', 'Words after the chart.'].join('\n'),
  })
  await pair(page, svc, '/pages/across')
  const chart = figure(page, 'Training Loss')
  await chart.getByRole('button', { name: 'Show Table' }).click()
  await expect(chart.locator('table td').first()).toBeVisible()

  // A comment whose quote runs from before the chart to after it: one range across the chart's host.
  await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const paragraphs = [...(root?.querySelectorAll('p') ?? [])]
    const first = paragraphs[0]?.firstChild
    const last = paragraphs[paragraphs.length - 1]?.firstChild
    if (!first || !last) throw new Error('no text')
    document.getSelection()?.setBaseAndExtent(first, 6, last, 5)
  })
  await finishSelection(page)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = page.getByRole('form', { name: 'Comment on the Report' })
  // The quote is the report text on both sides (and the line breaks between blocks), never the chart's.
  await expect(form.locator('.comment-box-quote')).toHaveText(/^before the chart\.\s+Words$/)
  await form.getByRole('textbox', { name: 'Comment' }).fill('Across the chart.')
  // Sent from the keyboard, with the pointer away from the report, so nothing on the chart is hovered.
  await page.mouse.move(5, 5)
  await form.getByRole('button', { name: 'Send', exact: true }).press('Enter')
  await expect(form).toHaveCount(0)
  // Highlighted as one range from the first paragraph to the last, across the chart's host.
  await expect
    .poll(() =>
      page.evaluate(() =>
        [...(CSS.highlights.get('ao-comment') ?? [])].map((r) => [
          r.startContainer.textContent,
          r.startOffset,
          r.endContainer.textContent,
          r.endOffset,
        ]),
      ),
    )
    .toEqual([['Words before the chart.', 6, 'Words after the chart.', 5]])

  // The chart looks the same with the highlight as without it: the highlight paints report text only.
  await page.evaluate(() => document.getSelection()?.removeAllRanges())
  await page.mouse.move(5, 5)
  await expect(report(page).locator('p').first()).toBeVisible()
  // Without the plotted line: Chromium draws it a little differently from paint to paint, and a
  // highlight can't touch it. A chart's paths are its marks, never text, and a highlight paints text.
  await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const sheet = new CSSStyleSheet()
    sheet.replaceSync('[data-ao-chart] path { visibility: hidden !important }')
    root.adoptedStyleSheets = [...root.adoptedStyleSheets, sheet]
  })
  const shot = () => chart.screenshot({ animations: 'disabled' })
  const lit = await shot()
  // The chart is steady: a second shot with the highlight matches the first, so a difference
  // without it is the highlight's.
  expect(await differingPixels(page, await shot(), lit)).toBeLessThan(50)
  const highlight = await page.evaluate(() => {
    const h = CSS.highlights.get('ao-comment')
    CSS.highlights.delete('ao-comment')
    return h
  })
  expect(highlight).toBeTruthy()
  expect(await differingPixels(page, await shot(), lit)).toBeLessThan(50)
  // The text around it is painted: the same check sees a highlight there.
  const words = report(page).locator('p').first()
  const wordsPlain = await words.screenshot()
  await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const p = root?.querySelector('p')?.firstChild
    if (!p) throw new Error('no text')
    const range = document.createRange()
    range.setStart(p, 6)
    range.setEnd(p, 12)
    CSS.highlights.set('ao-comment', new Highlight(range))
  })
  expect(await differingPixels(page, await words.screenshot(), wordsPlain)).toBeGreaterThan(300)
  expect(await problems()).toEqual([])
})
