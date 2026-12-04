import { expect, test } from '@playwright/test'
import { type Service, fixture, pair, publishFixture, startService, stopService } from './harness'

// The roadmap's load target: under 200 ms at the 95th percentile over 20
// loads. Measure it against the release binary (AO_BIN=target/release/agent-office).

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

const LOADS = 20
const LIMIT_MS = 200
/** The plan fixture's first section heading. */
const FIRST_HEADING = '1. Gate the Ingress'

/** The value at rank `n` (1-based) of `sorted` (ascending). */
function rank(sorted: number[], n: number): number {
  const v = sorted[n - 1]
  if (v === undefined) throw new Error(`no rank ${n} in ${sorted.length} values`)
  return v
}

test('page_load_p95_under_200ms', async ({ context, page }) => {
  await publishFixture(svc, 'perf-plan', fixture('plan'))
  await pair(page, svc, '/pages/perf-plan')
  await page.close()

  // In every new document: note `performance.now()` (milliseconds since
  // `performance.timeOrigin`) the first time the heading is in the DOM and visible.
  await context.addInitScript((text: string) => {
    const w = window as unknown as { __aoHeadingAt?: number }
    const check = () => {
      if (w.__aoHeadingAt !== undefined) return
      for (const h of document.querySelectorAll('h2')) {
        if (h.textContent?.trim() === text && h.checkVisibility()) {
          w.__aoHeadingAt = performance.now()
          observer.disconnect()
          return
        }
      }
    }
    const observer = new MutationObserver(check)
    observer.observe(document, { childList: true, subtree: true, characterData: true, attributes: true })
  }, FIRST_HEADING)

  const times: number[] = []
  for (let i = 0; i < LOADS; i++) {
    const tab = await context.newPage()
    await tab.goto(`${svc.origin}/pages/perf-plan`, { waitUntil: 'commit' })
    const handle = await tab.waitForFunction(() => (window as unknown as { __aoHeadingAt?: number }).__aoHeadingAt, null, {
      timeout: 5_000,
    })
    times.push((await handle.jsonValue()) as number)
    await tab.close()
  }

  const sorted = [...times].sort((a, b) => a - b)
  const median = (rank(sorted, LOADS / 2) + rank(sorted, LOADS / 2 + 1)) / 2
  // Nearest rank: the 19th of 20.
  const p95 = rank(sorted, Math.ceil(0.95 * LOADS))
  const ms = (n: number) => n.toFixed(1)
  console.log(
    `page load over ${LOADS} loads (${process.env.AO_BIN ?? 'target/debug/agent-office'}): ` +
      `min ${ms(rank(sorted, 1))} ms, median ${ms(median)} ms, p95 ${ms(p95)} ms, max ${ms(rank(sorted, LOADS))} ms`,
  )
  expect(p95).toBeLessThan(LIMIT_MS)
})
