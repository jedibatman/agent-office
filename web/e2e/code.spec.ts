import { readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { type Locator, type Page, type Route, expect, test } from '@playwright/test'
import { ulid } from 'ulid'
import { type Service, fixture, pair, publish, publishFixture, startService, stopService, watchForScript } from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

const DIST = fileURLToPath(new URL('../dist', import.meta.url))

/** Every file under `dir`, at any depth. */
function files(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true, recursive: true })
    .filter((e) => e.isFile())
    .map((e) => join(e.parentPath, e.name))
}

test('wasm_compiles_and_eval_stays_blocked_under_the_csp', async ({ page }) => {
  await publish(svc, 'wasm-1', 'checks', 'A Page For WebAssembly')
  await pair(page, svc, '/pages/wasm-1')
  await expect(page.getByRole('heading', { name: 'A Page For WebAssembly' })).toBeVisible()
  const result = await page.evaluate(() => {
    const outcome = (f: () => unknown) => {
      try {
        f()
        return 'ran'
      } catch (e) {
        return e instanceof Error ? e.name : String(e)
      }
    }
    // The smallest module: the magic number and version 1.
    const bytes = new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00])
    // DevTools lets code it evaluates use eval, so everything runs later, in
    // a task of the page's own.
    return new Promise<{ wasm: string; eval: string; fn: string }>((resolve) =>
      setTimeout(() => {
        const calls = { eval: outcome(() => globalThis.eval('1')), fn: outcome(() => new Function('return 1')) }
        WebAssembly.compile(bytes).then(
          (module) => resolve({ wasm: module instanceof WebAssembly.Module ? 'compiled' : 'not a module', ...calls }),
          (e: unknown) => resolve({ wasm: e instanceof Error ? `${e.name}: ${e.message}` : String(e), ...calls }),
        )
      }),
    )
  })
  expect(result).toEqual({ wasm: 'compiled', eval: 'EvalError', fn: 'EvalError' })
})

test('app_load_reports_no_csp_violation_with_the_highlighter', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'highlighter-1', 'checks', 'A Page While The Highlighter Loads')
  await pair(page, svc, '/pages/highlighter-1')
  await expect(page.getByRole('heading', { name: 'A Page While The Highlighter Loads' })).toBeVisible()
  // Settles one way or the other, then must read `ready`.
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', /^(ready|failed)$/, { timeout: 15_000 })
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'ready')
  expect(await problems()).toEqual([])
})

test('build_ships_no_wasm_file', () => {
  const built = files(DIST)
  expect(built.some((f) => f.endsWith('.js'))).toBe(true)
  expect(built.filter((f) => f.endsWith('.wasm'))).toEqual([])
})

/** `n` lines of TypeScript; line `i` declares `line<i>`, and line 30 holds the word `zanzibar`. */
function tsLines(n: number): string {
  return Array.from({ length: n }, (_, i) => (i === 29 ? `const zanzibar = ${i + 1}` : `const line${i + 1} = ${i + 1}`)).join('\n')
}

/** Publishes the plan fixture as `id` with `summary` as its summary. */
function planWithSummary(id: string, summary: string): Promise<number> {
  const plan = fixture('plan')
  plan.data.summary = summary
  return publishFixture(svc, id, plan, 'A Plan With Code')
}

/** Waits until the page's code views are drawn, the highlighter has settled and no view is waiting for colour. */
async function settled(page: Page): Promise<void> {
  await expect(page.locator('.code-view').first()).toBeAttached()
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', /^(ready|failed)$/, { timeout: 15_000 })
  await expect(page.locator('[data-ao-colour="pending"]')).toHaveCount(0, { timeout: 15_000 })
}

const summaryView = (page: Page) => page.locator('.page-head .summary .code-view')

test('markdown_fence_draws_a_coloured_code_view', async ({ page }) => {
  const problems = await watchForScript(page)
  await planWithSummary('fence-1', 'Two fences.\n\n```ts\nconst answer: number = 42\n```\n\n```\nno language here\n```')
  await pair(page, svc, '/pages/fence-1')
  await expect(summaryView(page)).toHaveCount(2)
  await settled(page)
  const [ts, plain] = [summaryView(page).nth(0), summaryView(page).nth(1)]
  await expect(ts).toHaveAttribute('data-ao-colour', 'done')
  expect(await ts.locator('.code-token').count()).toBeGreaterThan(0)
  await expect(ts.getByRole('button', { name: 'Copy' })).toBeVisible()
  await expect(ts.locator('pre code')).toHaveText('const answer: number = 42')
  // No line numbers on a fence.
  expect(await ts.locator('.code-row').first().evaluate((el) => getComputedStyle(el, '::before').content)).toMatch(/^(none|normal)$/)
  await expect(plain).toHaveAttribute('data-ao-colour', 'done')
  await expect(plain.locator('.code-token')).toHaveCount(0)
  await expect(plain.locator('pre code')).toHaveText('no language here')
  // Nothing carries a style attribute.
  await expect(page.locator('.code-view [style], .code-view[style]')).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('code_is_coloured_in_light_and_dark', async ({ page }) => {
  await planWithSummary('colour-1', '```ts\nconst answer: number = 42 // the answer\n```')
  const seen: Record<string, string[]> = {}
  await pair(page, svc, '/pages/colour-1')
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme })
    await page.reload()
    await settled(page)
    const tokens = summaryView(page).locator('.code-token')
    expect(await tokens.count()).toBeGreaterThan(1)
    // Each coloured token draws its theme colour for the mode: the class's variable, as rgb.
    const drawn = await tokens.evaluateAll((els, mode) => {
      const rgb = (hex: string) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(', ')})`
      return els.map((el) => {
        const style = getComputedStyle(el)
        const want = style.getPropertyValue(`--code-${mode}`).trim()
        return { want: want ? rgb(want) : 'plain', got: style.color }
      })
    }, scheme)
    for (const { want, got } of drawn) if (want !== 'plain') expect(got).toBe(want)
    seen[scheme] = drawn.map((d) => d.got)
  }
  expect(seen.light).not.toEqual(seen.dark)
})

test('long_code_folds_behind_show_all', async ({ page }) => {
  const code = tsLines(45)
  await planWithSummary('fold-1', `A long fence.\n\n\`\`\`ts\n${code}\n\`\`\``)
  await pair(page, svc, '/pages/fold-1')
  const view = summaryView(page)
  await settled(page)
  const rows = view.locator('.code-row')
  const shown = () => rows.evaluateAll((els) => els.filter((el) => el.checkVisibility()).length)
  await expect(rows).toHaveCount(45)
  expect(await shown()).toBe(20)
  const toggle = view.getByRole('button', { name: 'Show all 45 lines' })
  await expect(toggle).toHaveAttribute('aria-expanded', 'false')
  await toggle.click()
  const less = view.getByRole('button', { name: 'Show first 20 lines' })
  await expect(less).toHaveAttribute('aria-expanded', 'true')
  await expect(rows).toHaveCount(45)
  expect(await shown()).toBe(45)
  await less.click()
  await expect(view.getByRole('button', { name: 'Show all 45 lines' })).toHaveAttribute('aria-expanded', 'false')
  await expect(rows).toHaveCount(45)
  expect(await shown()).toBe(20)
  await expect(view.locator('pre code')).toHaveText(code)
})

test('find_in_page_reveals_a_folded_line', async ({ page }) => {
  await planWithSummary('find-1', `A long fence.\n\n\`\`\`ts\n${tsLines(45)}\n\`\`\``)
  await pair(page, svc, '/pages/find-1')
  await settled(page)
  const view = summaryView(page)
  const line30 = view.locator('.code-row[data-n="30"]')
  await expect(line30).toBeAttached()
  expect(await line30.evaluate((el) => el.checkVisibility())).toBe(false)
  // A text fragment names a word only on line 30; the browser's find reveals it.
  // Each try is a new document (a fragment change alone would not search), and
  // the fragment can be matched before the rows draw: then ask again once.
  const url = `${svc.origin}/pages/find-1#:~:text=zanzibar`
  const visible = () => line30.evaluate((el) => el.checkVisibility())
  for (let attempt = 0; attempt < 2; attempt++) {
    await page.goto(`${svc.origin}/`)
    await expect(page.getByRole('main')).toBeVisible()
    await page.goto(url)
    await settled(page)
    const found = await expect
      .poll(visible, { timeout: 3_000 })
      .toBe(true)
      .then(() => true, () => false)
    if (found) break
  }
  await expect.poll(() => line30.evaluate((el) => el.checkVisibility())).toBe(true)
  await expect(view.getByRole('button', { name: 'Show first 20 lines' })).toHaveAttribute('aria-expanded', 'true')
})

test('copy_puts_the_source_on_the_clipboard', async ({ context, page }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: svc.origin })
  const code = tsLines(45)
  await planWithSummary('copy-1', `A long fence.\n\n\`\`\`ts\n${code}\n\`\`\``)
  await pair(page, svc, '/pages/copy-1')
  await settled(page)
  const view = summaryView(page)
  await view.getByRole('button', { name: 'Copy' }).click()
  await expect(view.getByRole('button', { name: 'Copied' })).toBeVisible()
  await expect(view.getByRole('status')).toHaveText('Copied')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(code)
  // Still folded: Copy took every line anyway.
  await expect(view.getByRole('button', { name: 'Show all 45 lines' })).toBeVisible()
})

test('selecting_across_code_copies_only_the_code', async ({ page }) => {
  const code = tsLines(25)
  await planWithSummary('select-1', `Before the fence.\n\n\`\`\`ts\n${code}\n\`\`\`\n\nAfter the fence.`)
  await pair(page, svc, '/pages/select-1')
  await settled(page)
  const view = summaryView(page)
  await view.getByRole('button', { name: 'Show all 25 lines' }).click()
  // Select from the paragraph before to the one after, as a drag would.
  const text = await page.locator('.page-head .summary').evaluate((md) => {
    const paras = md.querySelectorAll(':scope > p')
    const range = document.createRange()
    range.setStart(paras[0]!.firstChild!, 0)
    range.setEnd(paras[1]!.firstChild!, paras[1]!.firstChild!.textContent!.length)
    const selection = getSelection()!
    selection.removeAllRanges()
    selection.addRange(range)
    return selection.toString()
  })
  expect(text).toContain('const line1 = 1')
  expect(text).toContain('const line25 = 25')
  for (const label of ['Copy', 'Show all', 'Show first']) expect(text).not.toContain(label)
})

// Reports: fences in the shadow root, and comment anchors over them (D14, D15, D19).

const reportHost = (page: Page) => page.locator('.report-host')
const reportView = (page: Page) => reportHost(page).locator('[data-ao-code] .code-view')

/** The ranges of the comment highlight, as text. */
function highlighted(page: Page): Promise<string[]> {
  return page.evaluate(() => [...(CSS.highlights.get('ao-comment') ?? [])].map((r) => r.toString()))
}

/** The text of the report's shadow root, as its text nodes hold it, outside what the views add. */
function shadowText(page: Page): Promise<string> {
  return page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, (node) =>
      node instanceof Element
        ? node.hasAttribute('data-ao-ui') || node.hasAttribute('data-ao-chart')
          ? NodeFilter.FILTER_REJECT
          : NodeFilter.FILTER_SKIP
        : NodeFilter.FILTER_ACCEPT,
    )
    let text = ''
    for (let node = walker.nextNode(); node; node = walker.nextNode()) text += node.nodeValue ?? ''
    return text
  })
}

/**
 * The report's text as it was drawn before code views: the text nodes of the
 * service's `report_html`, read here from the HTML itself, so the anchor is
 * the one an old comment holds.
 */
async function plainText(page: Page, id: string): Promise<string> {
  const html = await page.evaluate(async (pageId) => {
    const res = await fetch(`/api/pages/${pageId}`, { headers: { 'X-Agent-Office': '1' } })
    return ((await res.json()) as { report_html: string }).report_html
  }, id)
  return html
    .replace(/<[^>]*>/g, '')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, '&')
}

/** Comments on `quote` in report `id` (version 1) through the browser's route, as the page does; returns the anchor. */
async function commentOn(page: Page, id: string, quote: string): Promise<{ start: number; end: number; quote: string }> {
  const text = await plainText(page, id)
  const start = text.indexOf(quote)
  expect(start, `"${quote}" in the report`).toBeGreaterThanOrEqual(0)
  expect(text.indexOf(quote, start + 1), 'the quote is unique').toBe(-1)
  const anchor = { start, end: start + quote.length, quote }
  const status = await page.evaluate(
    async ([pageId, body]) => {
      const res = await fetch(`/api/pages/${pageId}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      })
      return res.status
    },
    [id, { kind: 'comment', version: 1, client_id: ulid(), data: { text: 'About this line.' }, anchor }] as const,
  )
  expect(status).toBeLessThan(300)
  return anchor
}

/** Holds every request for the highlighter's chunk until `release` is called. */
async function holdHighlighter(page: Page): Promise<() => void> {
  let release!: () => void
  const gate = new Promise<void>((resolve) => (release = resolve))
  await page.route('**/assets/shiki-*.js', async (route: Route) => {
    await gate
    await route.continue()
  })
  return release
}

const PYTHON = 'def greet(name):\n    return f"hi {name}"\n'
const pythonReport = (before = 'Intro paragraph before the code.') =>
  `${before}\n\n\`\`\`python\n${PYTHON}\`\`\`\n\nA paragraph after the code.\n`

test('report_fence_is_coloured_without_csp_violation', async ({ page }) => {
  const problems = await watchForScript(page)
  const chart = { id: 'loss', type: 'line', title: 'Training Loss', series: [{ name: 'train', y: [3, 2, 1.5] }] }
  await publish(svc, 'rep-1', 'report', 'A Report With Code', {
    format: 'markdown',
    body: `${pythonReport()}\n\`\`\`chart\n${JSON.stringify(chart)}\n\`\`\`\n`,
  })
  await pair(page, svc, '/pages/rep-1')
  const view = reportView(page)
  await expect(view).toHaveCount(1)
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await view.locator('.code-token').count()).toBeGreaterThan(0)
  await expect(view.locator('pre code')).toHaveText(PYTHON)
  await expect(view.getByRole('button', { name: 'Copy' })).toBeVisible()
  await expect(reportHost(page).locator('figure.ao-chart svg.ao-chart-plot')).toHaveCount(1)
  // The view draws on surface in the shadow root, as in the app.
  expect(await view.evaluate((el) => getComputedStyle(el).borderTopStyle)).toBe('solid')
  await expect(reportHost(page).locator('[style]')).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('html_report_code_stays_uncoloured', async ({ page }) => {
  await publish(svc, 'html-1', 'report', 'An HTML Report', {
    format: 'html',
    body: '<p>Some code:</p><pre><code class="language-rust">fn main() {}</code></pre>',
  })
  await pair(page, svc, '/pages/html-1')
  await expect(reportHost(page).locator('pre')).toHaveText('fn main() {}')
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'ready', { timeout: 15_000 })
  await expect(reportHost(page).locator('[data-ao-code], .code-view, .code-token')).toHaveCount(0)
  await expect(reportHost(page).getByRole('button', { name: 'Copy' })).toHaveCount(0)
})

test('comment_anchor_on_report_code_keeps_its_offsets', async ({ page }) => {
  await publish(svc, 'old-1', 'report', 'A Report With A Comment', { format: 'markdown', body: pythonReport() })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'old-1', 'return f"hi {name}"')
  await page.goto(`${svc.origin}/pages/old-1`)
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await reportView(page).locator('.code-token').count()).toBeGreaterThan(0)
  // The text at the old offsets is the quote, and the highlight covers exactly it.
  expect((await shadowText(page)).slice(anchor.start, anchor.end)).toBe(anchor.quote)
  expect(await shadowText(page)).toBe(await plainText(page, 'old-1'))
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
})

test('comment_highlight_lands_after_code_is_coloured', async ({ page }) => {
  await publish(svc, 'wait-1', 'report', 'A Report With A Comment', { format: 'markdown', body: pythonReport() })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'wait-1', 'return f"hi {name}"')
  const release = await holdHighlighter(page)
  await page.goto(`${svc.origin}/pages/wait-1`)
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'pending')
  await page.waitForTimeout(1_000)
  // While the code is plain, no highlight.
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'pending')
  expect(await highlighted(page)).toEqual([])
  release()
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await reportView(page).locator('.code-token').count()).toBeGreaterThan(0)
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
})

test('late_colour_repaints_comment_highlights', async ({ page }) => {
  await publish(svc, 'late-1', 'report', 'A Report With A Comment', { format: 'markdown', body: pythonReport() })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'late-1', 'return f"hi {name}"')
  const release = await holdHighlighter(page)
  await page.goto(`${svc.origin}/pages/late-1`)
  // After 3 seconds the highlight is on the plain code.
  await expect.poll(() => highlighted(page), { timeout: 6_000 }).toEqual([anchor.quote])
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'pending')
  await expect(reportView(page).locator('.code-token')).toHaveCount(0)
  release()
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await reportView(page).locator('.code-token').count()).toBeGreaterThan(0)
  // The recolour replaced the text nodes; the highlight was painted again over the new ones.
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
  const live = await page.evaluate(() => [...(CSS.highlights.get('ao-comment') ?? [])].every((r) => r.startContainer.isConnected))
  expect(live).toBe(true)
})

/** Selects `text` in the report by setting the selection over the first text node that holds it. */
async function selectReportText(page: Page, text: string): Promise<void> {
  await page.evaluate((wanted) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const at = (node.nodeValue ?? '').indexOf(wanted)
      if (at >= 0) {
        document.getSelection()?.setBaseAndExtent(node, at, node, at + wanted.length)
        return
      }
    }
    throw new Error(`text not found: ${wanted}`)
  }, text)
}

test('late_colour_keeps_a_selection_in_progress', async ({ page }) => {
  await publish(svc, 'sel-1', 'report', 'A Report With Code', { format: 'markdown', body: pythonReport() })
  await pair(page, svc, '/')
  const commentButton = page.getByRole('button', { name: 'Comment', exact: true })
  // A selection beside the code, then one inside it, whose text nodes the colour replaces.
  for (const quote of ['A paragraph after the code.', 'return f"hi {name}"']) {
    await page.unrouteAll()
    const release = await holdHighlighter(page)
    await page.goto(`${svc.origin}/pages/sel-1`)
    await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'pending')
    // Past the 3-second wait the report is filled with its code still plain: select.
    await page.waitForTimeout(3_500)
    await selectReportText(page, quote)
    await expect(commentButton).toBeVisible()
    release()
    await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
    expect(await reportView(page).locator('.code-token').count()).toBeGreaterThan(0)
    await page.waitForTimeout(200)
    // The selection the reader sees is still the quote.
    expect(await page.evaluate(() => document.getSelection()?.toString())).toBe(quote)
    await expect(commentButton).toBeVisible()
    await commentButton.click()
    await expect(page.getByRole('form', { name: 'Comment on the Report' }).locator('.answer-quote')).toHaveText(quote)
  }
})

test('comment_on_folded_code_unfolds_its_view', async ({ page }) => {
  await publish(svc, 'fold-r', 'report', 'A Report With Long Code', {
    format: 'markdown',
    body: `Before the code.\n\n\`\`\`ts\n${tsLines(45)}\n\`\`\`\n\nAfter the code.\n`,
  })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'fold-r', 'const zanzibar = 30')
  await page.goto(`${svc.origin}/pages/fold-r`)
  const view = reportView(page)
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await expect(view.getByRole('button', { name: 'Show first 20 lines' })).toHaveAttribute('aria-expanded', 'true')
  await expect(view.locator('.code-row[data-n="30"]')).toBeVisible()
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
})

test('code_collapsed_again_stays_collapsed', async ({ page }) => {
  await publish(svc, 'fold-s', 'report', 'A Report With Long Code', {
    format: 'markdown',
    body: `Before the code.\n\n\`\`\`ts\n${tsLines(45)}\n\`\`\`\n\nAfter the code.\n`,
  })
  await pair(page, svc, '/')
  const first = await commentOn(page, 'fold-s', 'const zanzibar = 30')
  await page.goto(`${svc.origin}/pages/fold-s`)
  const view = reportView(page)
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await expect.poll(() => highlighted(page)).toEqual([first.quote])
  // The reader folds the code again; a later answer repaints the comments but leaves it folded.
  await view.getByRole('button', { name: 'Show first 20 lines' }).click()
  await expect(view.getByRole('button', { name: 'Show all 45 lines' })).toHaveAttribute('aria-expanded', 'false')
  const second = await commentOn(page, 'fold-s', 'After the code.')
  await expect.poll(() => highlighted(page)).toEqual([first.quote, second.quote])
  await page.waitForTimeout(200)
  await expect(view.getByRole('button', { name: 'Show all 45 lines' })).toHaveAttribute('aria-expanded', 'false')
  await expect(view.locator('.code-row[data-n="30"]')).toBeHidden()
})

test('selection_in_code_controls_offers_no_comment', async ({ page }) => {
  await publish(svc, 'ctl-1', 'report', 'A Report With Code', { format: 'markdown', body: pythonReport('Words before the code.') })
  await pair(page, svc, '/pages/ctl-1')
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  const commentButton = page.getByRole('button', { name: 'Comment', exact: true })
  await selectReportText(page, 'Words before')
  await expect(commentButton).toBeVisible()
  // A selection in its code is fine …
  await selectReportText(page, 'greet')
  await expect(commentButton).toBeVisible()
  // … one that ends on the view's Copy button offers none.
  const ended = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const start = document.createTreeWalker(root, NodeFilter.SHOW_TEXT).nextNode()
    const copy = root.querySelector('[data-ao-code] .code-copy')?.firstChild
    if (!start || !copy) throw new Error('no text')
    document.getSelection()?.setBaseAndExtent(start, 2, copy, 2)
    return document.getSelection()?.getComposedRanges({ shadowRoots: [root] })[0]?.endContainer === copy
  })
  expect(ended).toBe(true)
  await expect(commentButton).toHaveCount(0)
})

const allPages = (page: Page) => page.getByRole('main').getByRole('region', { name: 'All Pages' })
const pageRow = (page: Page, name: string): Locator =>
  allPages(page).locator('.row').filter({ has: page.getByRole('link', { name, exact: true }) })

test('report_preview_draws_code_still', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'prev-1', 'report', 'A Report To Preview', {
    format: 'markdown',
    body: `Before the code.\n\n\`\`\`ts\n${tsLines(45)}\n\`\`\`\n\nAfter the code.\n`,
  })
  await pair(page, svc)
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'ready', { timeout: 15_000 })
  await pageRow(page, 'A Report To Preview').locator('.row-type').click()
  const card = page.getByRole('dialog', { name: 'A Report To Preview: details', exact: true })
  const body = card.locator('.preview-frame .preview-report')
  await expect(body).toContainText('After the code.')
  const view = body.locator('[data-ao-code] .code-view')
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await view.locator('.code-token').count()).toBeGreaterThan(0)
  // Folded, and nothing in it can take focus.
  await expect(view.locator('[data-ao-fold]')).toHaveAttribute('hidden', 'until-found')
  const reachable = await view.evaluate((el) =>
    [...el.querySelectorAll('button, pre, [tabindex]')].filter(
      (e) => (e as HTMLElement).tabIndex >= 0 && !(e as HTMLButtonElement).disabled,
    ).length,
  )
  expect(reachable).toBe(0)
  await expect(card.locator('.preview-frame')).toHaveAttribute('inert', '')
  expect(await problems()).toEqual([])
})
