import { readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { expect, test } from '@playwright/test'
import { type Service, pair, publish, startService, stopService, watchForScript } from './harness'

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
