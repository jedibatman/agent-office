import { readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { type Page, expect, test } from '@playwright/test'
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
