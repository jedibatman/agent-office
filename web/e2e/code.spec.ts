import { readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { type Locator, type Page, type Route, expect, test } from '@playwright/test'
import { ulid } from 'ulid'
import {
  type Service,
  commentControl,
  finishSelection,
  fixture,
  pair,
  publish,
  publishFixture,
  reply,
  startService,
  stopService,
  watchForScript,
} from './harness'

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

/** A two-file diff: two hunks 18 lines apart, then a rename with one hunk. */
const DIFF_TWO = [
  'diff --git a/web/app.ts b/web/app.ts',
  'index 1111111..2222222 100644',
  '--- a/web/app.ts',
  '+++ b/web/app.ts',
  '@@ -1,4 +1,4 @@',
  ' const a = 1',
  '-const b = 2',
  '+const b = 3',
  ' const c = 4',
  ' const d = 5',
  '@@ -23,4 +23,5 @@',
  ' const w = 23',
  ' const x = 24',
  '+const extra = 0',
  ' const y = 25',
  ' const z = 26',
  'diff --git a/old/name.rs b/new/name.rs',
  'similarity index 80%',
  'rename from old/name.rs',
  'rename to new/name.rs',
  'index 3333333..4444444 100644',
  '--- a/old/name.rs',
  '+++ b/new/name.rs',
  '@@ -1,3 +1,3 @@',
  ' fn main() {',
  '-    println!("old");',
  '+    println!("new");',
  ' }',
].join('\n')

/** A file whose hunk removes two lines and adds three. */
const DIFF_SPLIT = [
  'diff --git a/web/split.ts b/web/split.ts',
  '--- a/web/split.ts',
  '+++ b/web/split.ts',
  '@@ -1,4 +1,5 @@',
  ' const keep = 1',
  '-const one = 1',
  '-const two = 2',
  '+const uno = 1',
  '+const dos = 2',
  '+const tres = 3',
  ' const end = 9',
].join('\n')

/** Seven one-line changes, so files six and seven start collapsed. */
const DIFF_SEVEN = Array.from({ length: 7 }, (_, i) =>
  [`diff --git a/f${i + 1}.ts b/f${i + 1}.ts`, `--- a/f${i + 1}.ts`, `+++ b/f${i + 1}.ts`, '@@ -1,2 +1,2 @@', ' keep', `-was ${i + 1}`, `+now ${i + 1}`].join('\n'),
).join('\n')

const fence = (lang: string, text: string) => `\`\`\`${lang}\n${text}\n\`\`\``

/** Publishes the plan fixture as `id` with `summary` as its summary. */
function planWithSummary(id: string, summary: string): Promise<number> {
  const plan = fixture('plan')
  plan.data.summary = summary
  return publishFixture(svc, id, plan, 'A Plan With Code')
}

/** Waits until the page's code views are drawn, the highlighter has settled and no view is waiting for colour. */
async function settled(page: Page): Promise<void> {
  await expect(page.locator('.code-view, .diff-view').first()).toBeAttached()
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

// Diffs (D6 to D8, D11, D12, D17).

const summaryDiff = (page: Page) => page.locator('.page-head .summary .diff-view')
const diffFile = (view: Locator, n: number) => view.locator('.diff-file').nth(n)

test('diff_draws_file_by_file', async ({ page }) => {
  await planWithSummary('diff-1', `A diff.\n\n${fence('diff', DIFF_TWO)}`)
  await pair(page, svc, '/pages/diff-1')
  await settled(page)
  const view = summaryDiff(page)
  await expect(view).toHaveAttribute('data-ao-colour', 'done')
  await expect(view.locator('.diff-file')).toHaveCount(2)
  const [first, second] = [diffFile(view, 0), diffFile(view, 1)]
  await expect(first.locator('.diff-path')).toHaveText('web/app.ts')
  await expect(first.locator('.diff-counts')).toHaveText('+2 -1')
  await expect(second.locator('.diff-path')).toHaveText('old/name.rs → new/name.rs')
  await expect(second.locator('.diff-counts')).toHaveText('+1 -1')
  await expect(first.locator('.diff-gap')).toHaveText(['18 unchanged lines'])
  // Marks are the rows' own text; rows sit on their tints with their edges.
  const added = first.locator('.diff-row.diff-added').first()
  const removed = first.locator('.diff-row.diff-removed').first()
  expect(await added.textContent()).toBe('+const b = 3\n')
  expect(await removed.textContent()).toBe('-const b = 2\n')
  const look = (loc: Locator, token: string, edge: string) =>
    loc.evaluate(
      (el, [t, e]) => {
        const probe = document.createElement('span')
        el.append(probe)
        probe.style.backgroundColor = `var(--ao-${t})`
        probe.style.color = `var(--ao-${e})`
        const want = getComputedStyle(probe)
        const out = { bg: getComputedStyle(el).backgroundColor === want.backgroundColor, edge: getComputedStyle(el).boxShadow.includes(want.color) }
        probe.remove()
        return out
      },
      [token, edge] as const,
    )
  expect(await look(added, 'diff-added', 'working')).toEqual({ bg: true, edge: true })
  expect(await look(removed, 'diff-removed', 'danger')).toEqual({ bg: true, edge: true })
  expect(await first.locator('.code-token').count()).toBeGreaterThan(0)
  expect(await second.locator('.code-token').count()).toBeGreaterThan(0)
  // Line numbers are CSS, from the rows' attributes.
  await expect(removed).toHaveAttribute('data-o', '2')
  expect(await removed.evaluate((el) => getComputedStyle(el, '::before').content)).not.toMatch(/^(none|normal)$/)
})

test('split_toggle_shows_old_and_new_side_by_side', async ({ page }) => {
  await planWithSummary('split-1', `A diff.\n\n${fence('diff', `${DIFF_SPLIT}\n${DIFF_TWO}`)}`)
  await pair(page, svc, '/pages/split-1')
  await settled(page)
  const view = summaryDiff(page)
  const file = diffFile(view, 0)
  const split = file.getByRole('button', { name: 'Split', exact: true })
  await expect(split).toHaveAttribute('aria-pressed', 'false')
  await split.click()
  await expect(split).toHaveAttribute('aria-pressed', 'true')
  const boxes = (loc: Locator) => loc.evaluateAll((els) => els.map((el) => el.getBoundingClientRect().toJSON() as DOMRect))
  const old = await boxes(file.locator('.diff-old .diff-row'))
  const now = await boxes(file.locator('.diff-new .diff-row'))
  expect(old).toHaveLength(2)
  expect(now).toHaveLength(3)
  for (const i of [0, 1]) {
    expect(old[i]!.right, `removed ${i} left of added ${i}`).toBeLessThanOrEqual(now[i]!.left + 0.5)
    expect(Math.abs(old[i]!.top - now[i]!.top), `pair ${i} level`).toBeLessThan(0.5)
  }
  // The third added line faces an empty cell: no old row at its height.
  expect(old.some((b) => Math.abs(b.top - now[2]!.top) < 0.5)).toBe(false)
  // Context on both sides, level.
  const ctx = file.locator('.diff-ctx').first()
  const [left, right] = await boxes(ctx.locator('.diff-row'))
  expect(left!.right).toBeLessThanOrEqual(right!.left + 0.5)
  expect(Math.abs(left!.top - right!.top)).toBeLessThan(0.5)
  await expect(ctx.locator('.diff-copy')).toBeVisible()
  // The other files stay unified.
  await expect(diffFile(view, 1).getByRole('button', { name: 'Split', exact: true })).toHaveAttribute('aria-pressed', 'false')
  await expect(diffFile(view, 1).locator('.diff-copy').first()).toBeHidden()
})

test('copy_puts_the_file_patch_on_the_clipboard', async ({ context, page }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: svc.origin })
  const files = DIFF_SEVEN.split(/(?=^diff --git )/m).slice(0, 3)
  await planWithSummary('copy-d', `A diff.\n\n${fence('diff', files.join('').replace(/\n$/, ''))}`)
  await pair(page, svc, '/pages/copy-d')
  await settled(page)
  const file = diffFile(summaryDiff(page), 1)
  await file.getByRole('button', { name: 'Copy' }).click()
  await expect(file.getByRole('button', { name: 'Copied' })).toBeVisible()
  await expect(file.getByRole('status')).toHaveText('Copied')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(files[1])
  // The fence's last file lost its final line break to Markdown; the copy has it, so `git apply` takes it.
  const last = diffFile(summaryDiff(page), 2)
  await last.getByRole('button', { name: 'Copy' }).click()
  await expect(last.getByRole('button', { name: 'Copied' })).toBeVisible()
  expect(files[2]!.endsWith('\n')).toBe(true)
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(files[2])
})

test('markdown_diff_fence_draws_the_diff_view', async ({ page }) => {
  await publish(svc, 'talk-d', 'checks', 'A Page With A Reply')
  await pair(page, svc, '/pages/talk-d')
  const asked = await page.evaluate(async () => {
    const res = await fetch('/api/pages/talk-d/answers', {
      method: 'POST',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      body: JSON.stringify({ kind: 'message', version: 1, client_id: crypto.randomUUID(), data: { text: 'What changed?' } }),
    })
    return ((await res.json()) as { id: string }).id
  })
  await reply(svc, 'talk-d', asked, `This changed:\n\n${fence('diff', DIFF_TWO)}`)
  const view = page.locator('.thread-reply-text .diff-view')
  await expect(view).toHaveCount(1)
  await expect(view.locator('.diff-file')).toHaveCount(2)
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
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
    body: `${pythonReport()}\n${fence('diff', DIFF_SPLIT)}\n\n\`\`\`chart\n${JSON.stringify(chart)}\n\`\`\`\n`,
  })
  await pair(page, svc, '/pages/rep-1')
  const view = reportView(page)
  await expect(view).toHaveCount(1)
  const diff = reportHost(page).locator('[data-ao-code] .diff-view')
  await expect(diff).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await diff.locator('.code-token').count()).toBeGreaterThan(0)
  await expect(diff.locator('.diff-row.diff-added')).toHaveCount(3)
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
  await publish(svc, 'wait-1', 'report', 'A Report With A Comment', {
    format: 'markdown',
    body: `${pythonReport()}\n${fence('diff', DIFF_TWO)}\n`,
  })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'wait-1', 'return f"hi {name}"')
  const release = await holdHighlighter(page)
  // The diff's `.rs` file needs the Rust grammar, held back on its own.
  let releaseRust!: () => void
  const rustGate = new Promise<void>((resolve) => (releaseRust = resolve))
  await page.route('**/assets/rust-*.js', async (route: Route) => {
    await rustGate
    await route.continue()
  })
  await page.goto(`${svc.origin}/pages/wait-1`)
  const diff = reportHost(page).locator('[data-ao-code] .diff-view')
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'pending')
  // While the code is plain, no highlight. Checked well inside the 3 s cap, so
  // the test doesn't depend on how long the cap is.
  await page.waitForTimeout(300)
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'pending')
  expect(await highlighted(page)).toEqual([])
  release()
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await reportView(page).locator('.code-token').count()).toBeGreaterThan(0)
  // The Python is coloured, but the diff still waits for Rust: still no highlight.
  await expect(diff).toHaveAttribute('data-ao-colour', 'pending')
  expect(await highlighted(page)).toEqual([])
  releaseRust()
  await expect(diff).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await diffFile(diff, 1).locator('.code-token').count()).toBeGreaterThan(0)
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
})

test('failed_highlighter_leaves_code_plain_and_paints_comments_soon', async ({ page }) => {
  // The highlighter's chunk can't load: views end done and plain, and comments paint without waiting out the cap.
  await publish(svc, 'fail-1', 'report', 'A Report With A Comment', {
    format: 'markdown',
    body: `${pythonReport()}\n${fence('diff', DIFF_TWO)}\n`,
  })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'fail-1', 'return f"hi {name}"')
  await page.route('**/assets/shiki-*.js', (route: Route) => route.abort())
  const start = Date.now()
  await page.goto(`${svc.origin}/pages/fail-1`)
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'failed', { timeout: 15_000 })
  await expect.poll(() => highlighted(page), { timeout: 15_000 }).toEqual([anchor.quote])
  expect(Date.now() - start, 'comments painted well before the 3 s cap').toBeLessThan(2_000)
  const views = reportHost(page).locator('[data-ao-code] .code-view, [data-ao-code] .diff-view')
  await expect(views).toHaveCount(2)
  for (const view of await views.all()) await expect(view).toHaveAttribute('data-ao-colour', 'done')
  await expect(reportHost(page).locator('.code-token')).toHaveCount(0)
  await expect(reportView(page).locator('pre code')).toHaveText(PYTHON)
})

test('diff_in_report_keeps_comment_offsets', async ({ page }) => {
  await publish(svc, 'diff-r', 'report', 'A Report With A Diff', {
    format: 'markdown',
    body: `Intro paragraph.\n\n${fence('diff', DIFF_TWO)}\n\nA paragraph after.\n`,
  })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'diff-r', '+const extra = 0')
  await page.goto(`${svc.origin}/pages/diff-r`)
  const diff = reportHost(page).locator('[data-ao-code] .diff-view')
  await expect(diff).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  expect(await shadowText(page)).toBe(await plainText(page, 'diff-r'))
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
  const split = diffFile(diff, 0).getByRole('button', { name: 'Split', exact: true })
  for (const pressed of ['true', 'false']) {
    await split.click()
    await expect(split).toHaveAttribute('aria-pressed', pressed)
    expect((await shadowText(page)).slice(anchor.start, anchor.end)).toBe(anchor.quote)
    await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
  }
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

/** Selects `text` in the report by setting the selection over the first text node that holds it, and finishes the selection. */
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
  await finishSelection(page)
}

test('late_colour_keeps_a_selection_in_progress', async ({ page }) => {
  await publish(svc, 'sel-1', 'report', 'A Report With Code', { format: 'markdown', body: pythonReport() })
  await pair(page, svc, '/')
  const commentButton = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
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
    const placed = await commentControl(page).boundingBox()
    release()
    await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
    expect(await reportView(page).locator('.code-token').count()).toBeGreaterThan(0)
    await page.waitForTimeout(200)
    // The selection the reader sees is still the quote.
    expect(await page.evaluate(() => document.getSelection()?.toString())).toBe(quote)
    await expect(commentButton).toBeVisible()
    // At the same place: colouring moves no text, and the control is never moved by it.
    expect(await commentControl(page).boundingBox()).toEqual(placed)
    await commentButton.click()
    await expect(page.getByRole('form', { name: 'Comment on the Report' }).locator('.comment-box-quote')).toHaveText(quote)
  }
})

test('late_colour_keeps_a_selection_made_by_clicks', async ({ page }) => {
  await publish(svc, 'sel-2', 'report', 'A Report With Code', { format: 'markdown', body: pythonReport() })
  await pair(page, svc, '/')
  const commentButton = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  // The pointer goes up before the browser says the selection changed.
  for (const [clicks, quote] of [
    [2, 'return'],
    [3, 'return f"hi {name}"'],
  ] as const) {
    await page.unrouteAll()
    const release = await holdHighlighter(page)
    await page.goto(`${svc.origin}/pages/sel-2`)
    await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'pending')
    // Past the 3-second wait the report is filled with its code still plain.
    await page.waitForTimeout(3_500)
    const at = await reportView(page).evaluate((view) => {
      const walker = document.createTreeWalker(view, NodeFilter.SHOW_TEXT)
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const start = (node.nodeValue ?? '').indexOf('return')
        if (start < 0) continue
        const range = document.createRange()
        range.setStart(node, start)
        range.setEnd(node, start + 'return'.length)
        range.startContainer.parentElement?.scrollIntoView({ block: 'center' })
        const box = range.getBoundingClientRect()
        return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
      }
      throw new Error('no return')
    })
    await page.mouse.click(at.x, at.y, { clickCount: clicks })
    await expect(commentButton).toBeVisible()
    const placed = await commentControl(page).boundingBox()
    release()
    await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
    expect(await reportView(page).locator('.code-token').count()).toBeGreaterThan(0)
    await page.waitForTimeout(200)
    expect(await page.evaluate(() => document.getSelection()?.toString().trim())).toBe(quote)
    expect(await commentControl(page).boundingBox()).toEqual(placed)
    await commentButton.click()
    await expect(page.getByRole('form', { name: 'Comment on the Report' }).locator('.comment-box-quote')).toHaveText(quote)
  }
})

test('comment_on_folded_code_unfolds_its_view', async ({ page }) => {
  await publish(svc, 'fold-r', 'report', 'A Report With Long Code', {
    format: 'markdown',
    body: `Before the code.\n\n\`\`\`ts\n${tsLines(45)}\n\`\`\`\n\n${fence('diff', DIFF_SEVEN)}\n\nAfter the code.\n`,
  })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'fold-r', 'const zanzibar = 30')
  const sixth = await commentOn(page, 'fold-r', '+now 6')
  await page.goto(`${svc.origin}/pages/fold-r`)
  const view = reportView(page)
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await expect(view.getByRole('button', { name: 'Show first 20 lines' })).toHaveAttribute('aria-expanded', 'true')
  await expect(view.locator('.code-row[data-n="30"]')).toBeVisible()
  // The sixth file of the diff opened; the seventh stays collapsed.
  const diff = reportHost(page).locator('[data-ao-code] .diff-view')
  await expect(diffFile(diff, 5).locator('.diff-toggle')).toHaveAttribute('aria-expanded', 'true')
  await expect(diffFile(diff, 5).locator('.diff-row.diff-added')).toBeVisible()
  await expect(diffFile(diff, 6).locator('.diff-toggle')).toHaveAttribute('aria-expanded', 'false')
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote, sixth.quote])
})

test('comment_on_the_last_shown_line_leaves_the_fold_closed', async ({ page }) => {
  // A comment on line 20, its line break included, ends where the fold starts: it touches no folded text.
  await publish(svc, 'fold-e', 'report', 'A Report With Long Code', {
    format: 'markdown',
    body: `Before the code.\n\n\`\`\`ts\n${tsLines(45)}\n\`\`\`\n\nAfter the code.\n`,
  })
  await pair(page, svc, '/')
  const anchor = await commentOn(page, 'fold-e', 'const line20 = 20\n')
  await page.goto(`${svc.origin}/pages/fold-e`)
  const view = reportView(page)
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await expect.poll(() => highlighted(page)).toEqual([anchor.quote])
  await expect(view.getByRole('button', { name: 'Show all 45 lines' })).toHaveAttribute('aria-expanded', 'false')
  await expect(view.locator('.code-row[data-n="21"]')).toBeHidden()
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
  await publish(svc, 'ctl-1', 'report', 'A Report With Code', {
    format: 'markdown',
    body: `${pythonReport('Words before the code.')}\n${fence('diff', DIFF_TWO)}\n`,
  })
  await pair(page, svc, '/pages/ctl-1')
  await expect(reportView(page)).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  const commentButton = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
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
  // Nor one that starts on a diff's "unchanged lines" marker.
  await selectReportText(page, 'Words before')
  await expect(commentButton).toBeVisible()
  const started = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const gap = root?.querySelector('[data-ao-code] .diff-gap')
    const marker = gap ? document.createTreeWalker(gap, NodeFilter.SHOW_TEXT).nextNode() : null
    const end = root?.querySelector('[data-ao-code] .diff-file:last-child .diff-row:not([data-ao-ui])')?.firstChild?.firstChild
    if (!root || !marker || !end) throw new Error('no marker')
    document.getSelection()?.setBaseAndExtent(marker, 1, end, 1)
    return document.getSelection()?.getComposedRanges({ shadowRoots: [root] })[0]?.startContainer === marker
  })
  expect(started).toBe(true)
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

/** About 63 KB of TypeScript in about 1,600 lines: under the colour caps, slow to highlight. */
function bigTypeScript(seed: number): string {
  const out: string[] = []
  for (let i = 0, size = 0; size < 63_000; i++) {
    const line = `export const value${seed}_${i} = compute(${i}, 'text ${i}') // note ${i}`
    out.push(line)
    size += line.length + 1
  }
  return out.join('\n')
}

/**
 * The longest task colouring may take. On GitHub's shared Linux machines one fence takes up to
 * 310 ms and all seven about 1,280 ms, so 500 still tells one per task from all in one. Its Macs are
 * fast enough for 250, and there all seven take little more than 500.
 */
const LONGEST_MS = process.env.CI && process.platform !== 'darwin' ? 500 : 250

test('large_code_colours_without_long_tasks', async ({ page }) => {
  // D21: seven large fences colour one per task, so no task runs long.
  await page.addInitScript(() => {
    const w = window as unknown as { aoLong: { start: number; duration: number }[] }
    w.aoLong = []
    new PerformanceObserver((list) => {
      for (const e of list.getEntries()) w.aoLong.push({ start: e.startTime, duration: e.duration })
    }).observe({ type: 'longtask', buffered: true })
  })
  const body = Array.from({ length: 7 }, (_, i) => `Part ${i + 1}.\n\n${fence('typescript', bigTypeScript(i))}\n`).join('\n')
  await publish(svc, 'big-1', 'report', 'A Report With Large Code', { format: 'markdown', body })
  await pair(page, svc, '/')
  const release = await holdHighlighter(page)
  await page.goto(`${svc.origin}/pages/big-1`)
  const views = reportHost(page).locator('[data-ao-code] .code-view')
  await expect(views).toHaveCount(7)
  await expect(reportHost(page).locator('[data-ao-colour="pending"]')).toHaveCount(7)
  // Long tasks from here on belong to colouring, not to the first draw.
  await page.waitForTimeout(500)
  const from = await page.evaluate(() => performance.now())
  release()
  await expect(reportHost(page).locator('[data-ao-colour="done"]')).toHaveCount(7, { timeout: 30_000 })
  expect(await views.last().locator('.code-token').count()).toBeGreaterThan(0)
  await page.waitForTimeout(200)
  const long = await page.evaluate(
    (t) => (window as unknown as { aoLong: { start: number; duration: number }[] }).aoLong.filter((e) => e.start >= t),
    from,
  )
  const longest = Math.max(0, ...long.map((e) => e.duration))
  expect(longest, `long tasks while colouring: ${JSON.stringify(long)}`).toBeLessThan(LONGEST_MS)
})

test('highlighter_starts_without_request_idle_callback', async ({ page }) => {
  // As in Safari, which has no requestIdleCallback.
  await page.addInitScript(() => {
    delete (window as { requestIdleCallback?: unknown }).requestIdleCallback
  })
  const problems = await watchForScript(page)
  await planWithSummary('idle-1', `Before.\n\n${fence('ts', 'const a = 1')}\n`)
  await pair(page, svc, '/pages/idle-1')
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'ready', { timeout: 15_000 })
  await expect(summaryView(page)).toHaveAttribute('data-ao-colour', 'done')
  expect(await summaryView(page).locator('.code-token').count()).toBeGreaterThan(0)
  expect(await problems()).toEqual([])
})
