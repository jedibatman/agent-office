import { type Page, expect, test } from '@playwright/test'
import { type Service, pair, publish, restart, startService, stopService } from './harness'

const CSP =
  "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue"

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** Marks the document, so a later check can tell it was never reloaded. */
async function mark(page: Page): Promise<void> {
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })
}

async function stillMarked(page: Page): Promise<boolean> {
  return page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark === 1)
}

const allPages = (page: Page) => page.getByRole('heading', { name: 'All Pages' })

/** Records which pages opened the event stream. */
function watchStreams(pages: Page[]): Map<Page, number> {
  const opened = new Map<Page, number>(pages.map((p) => [p, 0]))
  for (const p of pages) {
    p.on('request', (r) => {
      if (new URL(r.url()).pathname === '/api/events') opened.set(p, (opened.get(p) ?? 0) + 1)
    })
  }
  return opened
}

test('pairs_from_fragment_and_wipes_it', async ({ page }) => {
  // Every request as sent (a fragment never leaves the browser), and the
  // address bar at the moment the code is posted.
  const sent: string[] = []
  page.on('request', (r) => {
    const url = new URL(r.url())
    sent.push(url.pathname + url.search)
  })
  let code = ''
  let hashWhenPosted: string | undefined
  await page.route('**/api/pair', async (route) => {
    code = (JSON.parse(route.request().postData() ?? '{}') as { code?: string }).code ?? ''
    hashWhenPosted = await page.evaluate(() => location.hash)
    await route.continue()
  })

  await pair(page, svc)
  await expect(allPages(page)).toBeVisible()
  expect(code).toHaveLength(43)
  expect(hashWhenPosted).toBe('')
  expect(await page.evaluate(() => location.hash)).toBe('')
  expect(page.url()).toBe(`${svc.origin}/`)
  expect(sent.filter((u) => u.includes(code))).toEqual([])
  const kept = await page.evaluate(() =>
    JSON.stringify([history.state, { ...localStorage }, { ...sessionStorage }]),
  )
  expect(kept).not.toContain(code)
})

test('unpaired_browser_sees_pairing_notice', async ({ page }) => {
  await publish(svc, 'plan-1', 'checks', 'Quarterly Secret Plan')
  await page.goto(`${svc.origin}/pages/plan-1`)
  await expect(page.getByRole('heading', { name: 'Not Paired' })).toBeVisible()
  await expect(page.getByText('agent-office open')).toBeVisible()
  await expect(page.getByText('Quarterly Secret Plan')).toHaveCount(0)
  expect(await page.content()).not.toContain('Quarterly Secret Plan')
})

test('new_page_appears_live', async ({ page }) => {
  await pair(page, svc)
  await expect(allPages(page)).toBeVisible()
  await mark(page)
  await publish(svc, 'fresh-1', 'checks', 'A Page Published Live')
  await expect(page.getByRole('link', { name: /A Page Published Live/ })).toBeVisible()
  expect(await stillMarked(page)).toBe(true)
})

test('service_restart_catches_up', async ({ page }) => {
  await publish(svc, 'restart-1', 'checks', 'Before The Restart')
  await pair(page, svc, '/pages/restart-1')
  await expect(page.getByRole('heading', { name: 'Before The Restart' })).toBeVisible()
  await mark(page)
  await restart(svc)
  await publish(svc, 'restart-1', 'checks', 'After The Restart')
  await expect(page.getByRole('heading', { name: 'After The Restart' })).toBeVisible({ timeout: 15_000 })
  expect(await stillMarked(page)).toBe(true)
})

test('eight_tabs_all_update_live', async ({ page, context }) => {
  await pair(page, svc)
  await expect(allPages(page)).toBeVisible()
  const tabs = [page]
  for (let i = 1; i < 8; i++) {
    const tab = await context.newPage()
    await tab.goto(`${svc.origin}/`)
    // Each tab's own read completes even with the others open.
    await expect(allPages(tab)).toBeVisible()
    tabs.push(tab)
  }
  for (const tab of tabs) await mark(tab)
  await publish(svc, 'eight-1', 'checks', 'Seen By Every Tab')
  for (const tab of tabs) {
    await expect(tab.getByRole('link', { name: /Seen By Every Tab/ })).toBeVisible()
    expect(await stillMarked(tab)).toBe(true)
  }
  // One more read in the last tab still completes: the stream holds one connection, not eight.
  await tabs[7]?.reload()
  await expect(allPages(tabs[7] as Page)).toBeVisible()
})

test('closing_leader_tab_hands_stream_over', async ({ page, context }) => {
  const b = await context.newPage()
  const c = await context.newPage()
  const opened = watchStreams([page, b, c])
  await pair(page, svc)
  await expect(allPages(page)).toBeVisible()
  await expect.poll(() => opened.get(page)).toBe(1)
  for (const tab of [b, c]) {
    await tab.goto(`${svc.origin}/`)
    await expect(allPages(tab)).toBeVisible()
  }
  expect(opened.get(b)).toBe(0)
  expect(opened.get(c)).toBe(0)

  await page.close()
  await expect.poll(() => (opened.get(b) ?? 0) + (opened.get(c) ?? 0)).toBe(1)
  await publish(svc, 'handover-1', 'checks', 'After The Handover')
  for (const tab of [b, c]) {
    await expect(tab.getByRole('link', { name: /After The Handover/ })).toBeVisible()
  }
})

test('csp_header_is_exact_on_the_shell', async ({ page }) => {
  await page.addInitScript(() => {
    const seen: string[] = []
    ;(window as unknown as { __aoViolations: string[] }).__aoViolations = seen
    document.addEventListener('securitypolicyviolation', (e) => {
      seen.push(`${e.violatedDirective} ${e.blockedURI}`)
    })
  })
  const consoleErrors: string[] = []
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(m.text())
  })
  page.on('pageerror', (e) => consoleErrors.push(e.message))

  // Each document starts its own list, so read it before leaving.
  const violations: string[] = []
  const collect = async () => {
    violations.push(...(await page.evaluate(() => (window as unknown as { __aoViolations: string[] }).__aoViolations)))
  }

  const shell = await page.goto(`${svc.origin}/`)
  expect(shell?.headers()['content-security-policy']).toBe(CSP)
  await expect(page.getByRole('heading', { name: 'Not Paired' })).toBeVisible()
  await collect()

  // Load the whole app, paired, with a page drawn and then the list.
  await publish(svc, 'csp-1', 'checks', 'A Page Under The CSP')
  await pair(page, svc, '/pages/csp-1')
  await expect(page.getByRole('heading', { name: 'A Page Under The CSP' })).toBeVisible()
  await collect()
  await page.goto(`${svc.origin}/`)
  await expect(page.getByRole('link', { name: /A Page Under The CSP/ })).toBeVisible()
  await collect()

  expect(violations).toEqual([])
  expect(consoleErrors.filter((t) => /Content Security Policy|Trusted Type|TrustedHTML|TrustedScript/i.test(t))).toEqual([])

  // A real asset: the app's own module script.
  const src = await page.locator('script[type="module"]').first().getAttribute('src')
  expect(src).toMatch(/^\/assets\/.+\.js$/)
  const asset = await page.request.get(`${svc.origin}${src}`)
  expect(asset.status()).toBe(200)
  expect(asset.headers()['content-type']).toBe('text/javascript')
  expect(asset.headers()['cache-control']).toBe('public, max-age=31536000, immutable')
  expect(asset.headers()['content-security-policy']).toBe(CSP)
})
