import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import AxeBuilder from '@axe-core/playwright'
import { type Locator, type Page, type Route, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  addAsset,
  cli,
  commentControl,
  halt,
  hook,
  newWebApp,
  pair,
  patchState,
  pngBytes,
  publish,
  reply,
  restart,
  runsNewApp,
  selectInReport,
  socket,
  startService,
  stopService,
  watchForScript,
} from './harness'

// A tab whose web app was replaced under it (reload-after-update; browser-ui:
// A Tab Notices a New Web App to No Reload Loop): the bar that says so, and
// when the tab reloads by itself. The new web app is the built one under
// other script names, served from the restart on. What a shell can hold and
// how often one is read are `src/update/*.test.ts`'s.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  await hook(svc, SESSION, 'start')
})

test.afterEach(async () => {
  await stopService(svc)
})

const WORDS = 'Agent Office was updated. Reload to use the new version.'
const WARNING = "Text you typed and haven't sent may be lost."
const FILLER = Array.from({ length: 40 }, (_, i) => `Filler paragraph ${i + 1} keeps the end of the page far below.`).join('\n\n')
const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

const main = (page: Page) => page.getByRole('main')
const topBar = (page: Page) => page.getByRole('banner')
const updateBar = (page: Page) => page.getByRole('region', { name: 'Update', exact: true })
const reloadButton = (page: Page) => updateBar(page).getByRole('button', { name: 'Reload', exact: true })
const messageBox = (page: Page) => page.getByRole('textbox', { name: 'Message', exact: true })
const pinnedCard = (page: Page) => page.getByRole('dialog', { name: /^Thread: / })
const composeBox = (page: Page) => page.getByRole('form', { name: 'Comment on the Report' })
const pageCard = (page: Page) => page.getByRole('dialog', { name: /: details$/ })
const finder = (page: Page) => page.getByRole('dialog', { name: 'Find a page' })
const search = (page: Page) => main(page).getByRole('searchbox')
const heading = (page: Page, name: string) => page.getByRole('heading', { name, level: 1, exact: true })

const frames = (page: Page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))
const scrolled = (page: Page) => page.evaluate(() => window.scrollY)
const rectOf = async (loc: Locator) => {
  await loc.evaluate((el) => Promise.allSettled(el.getAnimations().map((a) => a.finished)).then(() => undefined))
  return loc.evaluate((el) => {
    const { left, top, right, bottom } = el.getBoundingClientRect()
    return { left, top, right, bottom }
  })
}

/** Marks the document, so that a reload is told by the mark being gone. */
const mark = (page: Page) => page.evaluate(() => document.documentElement.setAttribute('data-same-document', ''))
const sameDocument = (page: Page) => page.evaluate(() => document.documentElement.hasAttribute('data-same-document'))

/** The tab was not reloaded, given time to, and says it is out of date. */
async function expectWaiting(page: Page, what?: string): Promise<void> {
  await expect(updateBar(page), what).toBeVisible()
  await page.waitForTimeout(400)
  expect(await sameDocument(page), what).toBe(true)
  await expect(updateBar(page), what).toBeVisible()
}

/** The tab was reloaded, and runs the new web app. */
async function expectReloaded(page: Page): Promise<void> {
  await expect.poll(() => runsNewApp(page).catch(() => false)).toBe(true)
  expect(await sameDocument(page)).toBe(false)
  await expect(topBar(page)).toBeVisible()
  await expect(updateBar(page)).toHaveCount(0)
}

/** The service comes back with a new web app, and `page`, in view, says so. */
async function update(page: Page): Promise<void> {
  await mark(page)
  await newWebApp(page.context(), svc)
  await restart(svc)
  await expect(updateBar(page)).toBeVisible()
  await frames(page)
}

/** What the page is told of being in view or not. */
async function setVisibility(page: Page, state: 'visible' | 'hidden'): Promise<void> {
  await page.evaluate((now) => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => now })
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => now === 'hidden' })
    document.dispatchEvent(new Event('visibilitychange'))
  }, state)
}

async function openReport(page: Page, body = FILLER): Promise<void> {
  await publish(svc, 'rep', 'report', 'Long Report', { format: 'markdown', body })
  await pair(page, svc, '/pages/rep')
  await expect(page.locator('.report-host')).toContainText(body.slice(0, 12))
}

/** Posts an answer of `kind` from the paired page, as its browser would, with no hand on the page. */
async function post(page: Page, id: string, kind: string, data: unknown): Promise<string> {
  const out = await page.evaluate(
    async ([pageId, body]) => {
      const res = await fetch(`/api/pages/${pageId}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      })
      return { status: res.status, body: (await res.json()) as { id: string } }
    },
    [id, { kind, version: 1, client_id: `c-${Date.now()}`, data }] as const,
  )
  expect(out.status, JSON.stringify(out.body)).toBeLessThan(300)
  return out.body.id
}

/** The texts of the messages the agent hasn't taken yet. */
async function take(): Promise<string[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((l) => l.trim() !== '')
    .map((l) => (JSON.parse(l) as { data: { text: string } }).data.text)
}

test('tab_notices_a_new_web_app', async ({ page, context }) => {
  await pair(page, svc)
  const other = await context.newPage()
  await other.goto(`${svc.origin}/settings`)
  await expect(heading(other, 'Settings')).toBeVisible()
  await mark(other)
  await update(page)
  for (const tab of [page, other]) {
    await expect(updateBar(tab)).toContainText(WORDS)
    await expect(updateBar(tab)).not.toContainText(WARNING)
    expect(await sameDocument(tab)).toBe(true)
  }
})

test('restart_with_the_same_web_app_shows_no_bar', async ({ page }) => {
  await pair(page, svc)
  await expect(heading(page, 'Pages')).toBeVisible()
  await mark(page)
  const read = page.waitForResponse((r) => new URL(r.url()).pathname === '/' && r.request().resourceType() === 'fetch')
  await restart(svc)
  expect((await read).ok()).toBe(true)
  await page.waitForTimeout(400)
  await expect(topBar(page)).not.toContainText('Reconnecting…')
  await expect(updateBar(page)).toHaveCount(0)
  expect(await sameDocument(page)).toBe(true)
})

test('update_bar_stays_until_reload', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.clock.install()
  await openReport(page)
  // It loads at idle, and says so in the console when the restart cuts it off.
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'ready')
  await update(page)
  await page.clock.fastForward(30_000)
  await page.evaluate(() => window.scrollTo(0, 100_000))
  await publish(svc, 'rep', 'report', 'Long Report', { format: 'markdown', body: `Another version.\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('Another version.')
  await page.evaluate(() => window.scrollTo(0, 100_000))
  await frames(page)
  expect(await scrolled(page)).toBeGreaterThan(100)
  const [top, bar] = [await rectOf(topBar(page)), await rectOf(updateBar(page))]
  expect([top.top, bar.top, bar.left, bar.right]).toEqual([0, top.bottom, 0, top.right])
  expect(await sameDocument(page)).toBe(true)
  await expect(updateBar(page).getByRole('button')).toHaveCount(1)
  await reloadButton(page).click()
  await expectReloaded(page)
  await expect(page).toHaveURL(`${svc.origin}/pages/rep`)
  await expect(page.locator('.report-host')).toContainText('Another version.')
  // The restart cuts the event stream off, which the browser notes.
  expect((await problems()).filter((p) => !p.startsWith('console: Failed to load resource'))).toEqual([])
})

test('update_bar_leaves_focus_and_text', async ({ page }) => {
  await openReport(page)
  await messageBox(page).focus()
  await page.keyboard.type('Half a mess')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowLeft')
  await update(page)
  await expect(messageBox(page)).toBeFocused()
  await page.keyboard.type('X')
  await expect(messageBox(page)).toHaveValue('Half a meXss')
  await expectWaiting(page)
})

test('update_bar_is_announced_once', async ({ page }) => {
  await openReport(page, `The noted phrase is here.\n\n${FILLER}`)
  await selectInReport(page, 'noted phrase')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await page.keyboard.type('About it.')
  await page.keyboard.press('Enter')
  await expect(pinnedCard(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page)).toHaveCount(0)
  // Every status there is, and each time one is given the words.
  await page.evaluate((words) => {
    const said: string[] = []
    Object.assign(window, { said })
    new MutationObserver((changes) => {
      for (const c of changes) {
        const status = (c.target instanceof Element ? c.target : c.target.parentElement)?.closest('[role="status"], [role="alert"], [aria-live]')
        if (status?.textContent?.includes(words)) said.push(`${status.getAttribute('role')}${status.closest('[popover]') ? ' in a popover' : ''}`)
      }
    }).observe(document, { subtree: true, childList: true, characterData: true })
  }, WORDS)
  await update(page)
  await page.locator('.comment-index').getByRole('button', { name: /^Show/ }).click()
  await expect(pinnedCard(page)).toBeVisible()
  await frames(page)
  expect(await page.evaluate(() => (window as unknown as { said: string[] }).said)).toEqual(['status'])
})

test('update_bar_pushes_the_page_down', async ({ page }) => {
  await openReport(page)
  const before = await rectOf(page.locator('.page-head h1'))
  await update(page)
  expect(await scrolled(page)).toBe(0)
  const [title, bar] = [await rectOf(page.locator('.page-head h1')), await rectOf(updateBar(page))]
  expect(title.top).toBeGreaterThanOrEqual(bar.bottom)
  expect(title.top - before.top).toBeCloseTo(bar.bottom - bar.top, 0)
})

test('update_bar_keeps_your_place', async ({ page }) => {
  for (let i = 1; i <= 14; i++) await publish(svc, `p${i}`, 'options', `Page ${i}`, OPTIONS)
  await page.setViewportSize({ width: 1280, height: 600 })
  await openReport(page, `${FILLER}\n\nThe noted phrase is here.\n\n${FILLER}`)
  /** Where the commented words, or those a box is open on, are in the window. */
  const words = () =>
    page.evaluate(() => {
      const root = document.querySelector('.report-host')!.shadowRoot!
      const p = [...root.querySelectorAll('p')].find((el) => el.textContent?.includes('noted phrase'))!
      return p.getBoundingClientRect().top
    })
  /** Brings them to 200 px from the window's top. */
  const bring = async () => page.evaluate((y) => window.scrollBy(0, y), (await words()) - 200)
  const compose = async () => {
    await bring()
    await selectInReport(page, 'noted phrase')
    await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
    await expect(composeBox(page)).toBeVisible()
  }
  /** Goes out of date with `loc` open, checks that it and `what` stay where they are, and goes back to the built app. */
  const stays = async (name: string, loc: Locator, what: () => Promise<number>) => {
    await frames(page)
    const [box, at, scroll] = [await rectOf(loc), await what(), await scrolled(page)]
    expect(scroll, name).toBeGreaterThan(0)
    const builtAgain = await newWebApp(page.context(), svc)
    await restart(svc)
    await expect(updateBar(page), name).toBeVisible()
    await frames(page)
    const height = (await rectOf(updateBar(page))).bottom - (await rectOf(topBar(page))).bottom
    expect((await scrolled(page)) - scroll, `${name}: the scroll moved with it`).toBeCloseTo(height, 0)
    await expect(loc, name).toBeVisible()
    const now = await rectOf(loc)
    for (const edge of ['left', 'top', 'right', 'bottom'] as const) expect(Math.abs(now[edge] - box[edge]), `${name}: ${edge}`).toBeLessThanOrEqual(1)
    expect(Math.abs((await what()) - at), `${name}: what it is on`).toBeLessThanOrEqual(1)
    await builtAgain()
    await restart(svc)
    await expect(updateBar(page), name).toHaveCount(0)
  }

  await compose()
  await stays('a compose box', composeBox(page), words)
  await page.keyboard.type('About it.')
  await page.keyboard.press('Enter')
  await expect(pinnedCard(page)).toBeVisible()
  await bring()
  await stays('a thread', pinnedCard(page), words)

  await page.goto(`${svc.origin}/`)
  const row = main(page).locator('.row', { hasText: 'Page 6' }).last()
  await row.scrollIntoViewIfNeeded()
  await page.evaluate((y) => window.scrollBy(0, y), (await rectOf(row)).top - 300)
  await row.locator('.row-type').click()
  await expect(pageCard(page)).toBeVisible()
  await stays('a page preview', pageCard(page), async () => (await rectOf(row)).top)
})

test('update_bar_warns_about_typed_text', async ({ page }) => {
  await openReport(page)
  await update(page)
  // A click alone is nothing to lose.
  await page.locator('.page-head h1').click()
  await messageBox(page).click()
  await expect(updateBar(page)).not.toContainText(WARNING)
  await expect(reloadButton(page)).toHaveAccessibleDescription('')
  await page.keyboard.type('H')
  await expect(updateBar(page)).toContainText(`${WORDS} ${WARNING}`)
  // Heard with the button, however you come to it.
  await expect(reloadButton(page)).toHaveAccessibleDescription(WARNING)
})

test('update_bar_keeps_the_box_you_type_in_still', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await page.setViewportSize({ width: 375, height: 900 })
  await pair(page, svc, '/pages/pick')
  await expect(heading(page, 'Pick a Database')).toBeVisible()
  // Room to scroll, as a longer page has.
  await main(page).evaluate((el) => (el.style.minHeight = '1400px'))
  await update(page)
  await messageBox(page).click()
  await frames(page)
  expect(await scrolled(page)).toBe(0)
  const [box, bar] = [await rectOf(messageBox(page)), await rectOf(updateBar(page))]
  await page.keyboard.type('H')
  await expect(updateBar(page)).toContainText(WARNING)
  await frames(page)
  expect((await rectOf(updateBar(page))).bottom, 'the warning takes another line').toBeGreaterThan(bar.bottom + 10)
  expect((await rectOf(messageBox(page))).top).toBeCloseTo(box.top, 0)
})

test('update_bar_fits_320', async ({ page }) => {
  await openReport(page)
  await page.setViewportSize({ width: 320, height: 568 })
  await messageBox(page).fill('Half a message')
  await update(page)
  await expect(updateBar(page)).toContainText(WARNING)
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320)
  const bar = await rectOf(updateBar(page))
  expect([bar.left, bar.right]).toEqual([0, 320])
  for (const part of [updateBar(page).locator('p'), reloadButton(page)]) {
    const at = await rectOf(part)
    expect([at.left >= 0, at.right <= 320, at.top >= bar.top, at.bottom <= bar.bottom], JSON.stringify(at)).toEqual([true, true, true, true])
    expect(await part.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true)
  }
  await reloadButton(page).click({ trial: true })
})

for (const scheme of ['light', 'dark'] as const) {
  test(`update_bar_passes_axe_in_${scheme}`, async ({ browser }) => {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const page = await context.newPage()
    await openReport(page)
    await messageBox(page).fill('Half a message')
    await update(page)
    await expect(updateBar(page)).toContainText(WARNING)
    const { violations } = await new AxeBuilder({ page }).include('.pinned-top').analyze()
    expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([])
    await context.close()
  })
}

test('reply_behind_the_update_bar_raises_the_pill', async ({ page }) => {
  await openReport(page)
  await page.setViewportSize({ width: 1280, height: 500 })
  await messageBox(page).fill('Which one?')
  await messageBox(page).press('Enter')
  await expect(page.locator('.answers')).toContainText('Which one?')
  const taken = await cli(svc, 'take', '--session', SESSION)
  const { id } = JSON.parse(taken.stdout.split('\n')[0]!) as { id: string }
  const rows = page.locator('.answers [data-reply-id]')
  await reply(svc, 'rep', id, 'The first answer.')
  await expect(rows).toHaveCount(1)
  await rows.first().scrollIntoViewIfNeeded()
  await main(page).evaluate((el) => {
    el.style.paddingBottom = '600px'
    document.documentElement.style.overflowAnchor = 'none'
  })
  // The bar comes once the rows are being watched.
  await update(page)
  const [top, bar] = [await rectOf(topBar(page)), await rectOf(updateBar(page))]
  // The next reply lands where the first one's space ends, and is as tall: just behind the update bar's lower edge.
  const first = await rectOf(rows.first())
  await page.evaluate((y) => window.scrollBy(0, y), first.bottom + (first.bottom - first.top) - bar.bottom + 4)
  await frames(page)
  await reply(svc, 'rep', id, 'The second answer.')
  await expect(rows).toHaveCount(2)
  const at = await rectOf(rows.last())
  // All of it is behind the bars, and most of it clear of the top bar: only the update bar hides it.
  const height = at.bottom - at.top
  expect([at.bottom <= bar.bottom, at.bottom - top.bottom > height / 2], `behind the update bar: ${JSON.stringify({ at, bar })}`).toEqual([true, true])
  await expect(page.locator('.reply-pill')).toContainText('The agent replied')
})

test('out_of_date_tab_reloads_on_navigation', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  await expect(heading(page, 'Pages')).toBeVisible()
  await update(page)
  await main(page).getByRole('link', { name: 'Pick a Database', exact: true }).first().click()
  await expectReloaded(page)
  await expect(page).toHaveURL(`${svc.origin}/pages/pick`)
  await expect(heading(page, 'Pick a Database')).toBeVisible()
  await page.goBack()
  await expect(page).toHaveURL(`${svc.origin}/`)
  await expect(heading(page, 'Pages')).toBeVisible()
  await page.goForward()
  await expect(page).toHaveURL(`${svc.origin}/pages/pick`)
  await expect(heading(page, 'Pick a Database')).toBeVisible()
  expect(await runsNewApp(page)).toBe(true)
})

test('back_reloads_an_out_of_date_tab_where_it_leads', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  await main(page).getByRole('link', { name: 'Pick a Database', exact: true }).first().click()
  await expect(heading(page, 'Pick a Database')).toBeVisible()
  await update(page)
  await page.goBack()
  await expectReloaded(page)
  await expect(page).toHaveURL(`${svc.origin}/`)
  await expect(heading(page, 'Pages')).toBeVisible()
  await page.goForward()
  await expect(page).toHaveURL(`${svc.origin}/pages/pick`)
  await expect(heading(page, 'Pick a Database')).toBeVisible()
})

// From a list, and from another page, which the same view goes on to show.
for (const from of ['a_list', 'a_page']) {
  test(`old_app_draws_nothing_on_the_screen_it_reloads_for_from_${from}`, async ({ page }) => {
    await publish(svc, 'other', 'report', 'Other Report', { format: 'markdown', body: 'A short report.' })
    await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
    await pair(page, svc, '/pages/pick')
    await page.getByRole('radio', { name: 'Postgres' }).check()
    await topBar(page).getByRole('link', { name: 'All Pages' }).click()
    await expect(heading(page, 'Pages')).toBeVisible()
    await publish(svc, 'pick', 'options', 'Pick a Database', { questions: [{ ...OPTIONS.questions[0], title: 'Which Database?' }] })
    if (from === 'a_page') {
      await main(page).getByRole('link', { name: 'Other Report', exact: true }).first().click()
      await expect(heading(page, 'Other Report')).toBeVisible()
    }
    await update(page)
    // The new web app takes a while to come.
    await page.route('**/pages/pick', async (route) => {
      if (route.request().isNavigationRequest()) await new Promise((r) => setTimeout(r, 500))
      await route.fallback()
    })
    if (from === 'a_list') await main(page).getByRole('link', { name: 'Pick a Database', exact: true }).first().click()
    else {
      await page.keyboard.press('ControlOrMeta+k')
      await finder(page).getByRole('combobox').fill('Pick a Database')
      await expect(finder(page).getByRole('option')).toHaveCount(1)
      await page.keyboard.press('Enter')
    }
    await expectReloaded(page)
    await expect(heading(page, 'Pick a Database')).toBeVisible()
    await expect(main(page).getByText('Changed', { exact: true })).toBeVisible()
  })
}

test('leaving_for_another_site_is_not_the_background', async ({ page }) => {
  // On the same host, where the browser keeps one process for both.
  const other = createServer((_, res) => res.setHeader('Content-Type', 'text/html').end('<h1>Elsewhere</h1>'))
  await new Promise<void>((resolve) => other.listen(0, '127.0.0.1', resolve))
  const elsewhere = `http://127.0.0.1:${(other.address() as AddressInfo).port}/`
  try {
    await pair(page, svc)
    await expect(heading(page, 'Pages')).toBeVisible()
    await update(page)
    await page.evaluate((to) => location.assign(to), elsewhere)
    await page.waitForTimeout(1_000)
    await expect(page).toHaveURL(elsewhere)
    await expect(heading(page, 'Elsewhere')).toBeVisible()
  } finally {
    other.closeAllConnections()
    other.close()
  }
})

test('navigation_waits_for_the_outbox', async ({ page }) => {
  await openReport(page)
  await update(page)
  await page.route('**/api/pages/rep/answers', (route) => route.abort('connectionrefused'))
  await messageBox(page).fill('Still on its way')
  await messageBox(page).press('Enter')
  await expect(page.locator('.message-outbox')).toContainText('Still on its way')
  await topBar(page).getByRole('link', { name: 'Settings' }).click()
  await expect(heading(page, 'Settings')).toBeVisible()
  await expectWaiting(page)
  await expect(updateBar(page)).toContainText(WARNING)
  await page.unroute('**/api/pages/rep/answers')
  await expect.poll(take, { timeout: 15_000 }).toEqual(['Still on its way'])
  await expect(updateBar(page)).not.toContainText(WARNING)
  await expectWaiting(page)
  // Nothing is left to wait for on the next screen.
  await topBar(page).getByRole('link', { name: 'All Pages' }).click()
  await expectReloaded(page)
})

test('searching_the_list_never_reloads', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  await update(page)
  await search(page).click()
  await page.keyboard.type('Pick a', { delay: 40 })
  await expect(page).toHaveURL(/q=Pick/)
  await expectWaiting(page)
  await expect(search(page)).toBeFocused()
  await expect(search(page)).toHaveValue('Pick a')
})

test('link_to_the_open_page_never_reloads', async ({ page }) => {
  await openReport(page)
  await update(page)
  await messageBox(page).fill('Half a message')
  await page.keyboard.press('ControlOrMeta+k')
  await finder(page).getByRole('combobox').fill('Long Report')
  await expect(finder(page).getByRole('option')).toHaveCount(1)
  await page.keyboard.press('Enter')
  await expect(finder(page)).toBeHidden()
  await expectWaiting(page)
  await expect(page).toHaveURL(`${svc.origin}/pages/rep`)
  await expect(messageBox(page)).toHaveValue('Half a message')
})

test('navigation_waits_for_clear_closed', async ({ page }) => {
  const ids = ['one', 'two', 'three']
  for (const id of ids) {
    await publish(svc, id, 'options', `Closed ${id}`, OPTIONS)
    await patchState(svc, id, { closed: true })
  }
  await pair(page, svc)
  await expect(main(page).getByRole('link', { name: 'Closed one', exact: true }).first()).toBeVisible()
  await update(page)
  const goes: (() => void)[] = []
  await page.route(/\/api\/pages\/(one|two|three)$/, async (route) => {
    if (route.request().method() === 'DELETE') await new Promise<void>((go) => goes.push(go))
    await route.continue()
  })
  await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
  await page.getByRole('alertdialog', { name: 'Clear closed pages?' }).getByRole('button', { name: 'Delete Pages' }).click()
  await expect.poll(() => goes.length).toBe(1)
  await topBar(page).getByRole('link', { name: 'Settings' }).click()
  await expect(heading(page, 'Settings')).toBeVisible()
  await expectWaiting(page, 'on a second screen')
  goes[0]?.()
  await expect.poll(() => goes.length).toBe(2)
  await topBar(page).getByRole('link', { name: /Waiting on You/ }).click()
  await expect(page).toHaveURL(`${svc.origin}/waiting`)
  await expectWaiting(page, 'on a third')
  goes[1]?.()
  await expect.poll(() => goes.length).toBe(3)
  goes[2]?.()
  for (const id of ids) await expect.poll(async () => (await socket(svc, 'GET', `/pages/${id}`)).status).toBe(404)
  await topBar(page).getByRole('link', { name: 'Settings' }).click()
  await expectReloaded(page)
})

test('background_tab_reloads_itself', async ({ page }) => {
  await openReport(page)
  await mark(page)
  // It goes out of date in the background.
  await setVisibility(page, 'hidden')
  const builtAgain = await newWebApp(page.context(), svc)
  await restart(svc)
  await expectReloaded(page)
  await expect(page).toHaveURL(`${svc.origin}/pages/rep`)
  await expect(page.locator('.report-host')).toContainText('Filler paragraph 1')

  // It goes there out of date.
  await builtAgain()
  await page.goto(`${svc.origin}/pages/rep`)
  expect(await runsNewApp(page)).toBe(false)
  await page.evaluate(() => sessionStorage.clear())
  await update(page)
  await expectWaiting(page)
  await setVisibility(page, 'hidden')
  await expectReloaded(page)
  await expect(page).toHaveURL(`${svc.origin}/pages/rep`)
})

const REVIEW = 'The page changed before your answer was saved. Review the marked changes and submit again.'

/**
 * Opens a page with one question, submits a pick that can't reach the service, and goes to another screen and
 * back, so that this view of the page has seen no hand. Returns a function that lets the answer through, to
 * `reply` or to the service.
 */
async function submitAndComeBack(page: Page): Promise<(reply?: Parameters<Route['fulfill']>[0]) => Promise<void>> {
  const answers = '**/api/pages/pick/answers'
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc, '/pages/pick')
  await page.route(answers, (route) => route.abort('connectionrefused'))
  await page.getByRole('radio', { name: 'Postgres' }).check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(page.locator('.outbox-state')).toHaveText('Not sent yet')
  await topBar(page).getByRole('link', { name: 'Settings' }).click()
  await expect(heading(page, 'Settings')).toBeVisible()
  await page.goBack()
  await expect(heading(page, 'Pick a Database')).toBeVisible()
  return async (reply) => {
    await page.unroute(answers)
    if (reply) await page.route(answers, (route) => route.fulfill(reply))
  }
}

/** What can be left in a tab: each opens a page and leaves something in it. Those from `an_unseen_reply` on leave it with no hand on the page as shown. */
const LEFT: Record<string, (page: Page) => Promise<void>> = {
  a_half_written_message: async (page) => {
    // Short, so that going to the box scrolls nothing.
    await openReport(page, 'A short report.')
    await messageBox(page).focus()
    await page.keyboard.type('Half a message')
  },
  an_empty_comment_box: async (page) => {
    await openReport(page)
    await selectInReport(page, 'Filler paragraph 1')
    await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
    await expect(composeBox(page)).toBeVisible()
  },
  a_replying_to_chip: async (page) => {
    await openReport(page, 'A short report.')
    const id = await post(page, 'rep', 'message', { text: 'A message' })
    await cli(svc, 'take', '--session', SESSION)
    await reply(svc, 'rep', id, 'An answer.')
    await page.locator('.answers').getByRole('button', { name: 'Reply: A message', exact: true }).click()
    await expect(page.locator('.reply-chip')).toBeVisible()
    await page.evaluate(() => window.scrollTo(0, 0))
  },
  a_pick_on_a_card: async (page) => {
    await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
    await pair(page, svc, '/pages/pick')
    await page.getByRole('radio', { name: 'Postgres' }).check()
  },
  a_pick_in_the_full_size_view: async (page) => {
    const asset = await addAsset(svc, pngBytes(60, 40, [200, 30, 30, 255]))
    const images = [{ asset, alt: 'A red panel' }]
    await publish(svc, 'pick', 'options', 'Pick a Layout', { questions: [{ id: 'q', title: 'Layout', options: [{ id: 'a', name: 'Alpha', images }] }] })
    await pair(page, svc, '/pages/pick')
    await page.locator('.mockup-thumb').first().click()
    await page.getByRole('button', { name: 'Pick This' }).click()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('radio', { name: 'Alpha' })).toBeChecked()
  },
  an_answer_on_its_way: async (page) => {
    await openReport(page)
    await page.route('**/api/pages/rep/answers', (route) => route.abort('connectionrefused'))
    await messageBox(page).fill('Still on its way')
    await messageBox(page).press('Enter')
    await page.evaluate(() => window.scrollTo(0, 0))
  },
  an_open_dialog: async (page) => {
    await openReport(page)
    await page.keyboard.press('ControlOrMeta+k')
    await expect(finder(page)).toBeVisible()
  },
  a_scrolled_page: async (page) => {
    await openReport(page)
    await page.evaluate(() => window.scrollTo(0, 200))
  },
  an_unseen_reply: async (page) => {
    await openReport(page)
    const id = await post(page, 'rep', 'message', { text: 'A message' })
    await expect(page.locator('.answers')).toContainText('A message')
    await setVisibility(page, 'hidden')
    await cli(svc, 'take', '--session', SESSION)
    await reply(svc, 'rep', id, 'An answer.')
    await expect(page.locator('.answers [data-reply-id]')).toHaveCount(1)
  },
  a_reply_nothing_has_reported_on: async (page) => {
    // As in a tab really in the background, which draws nothing.
    await page.addInitScript(() => {
      window.IntersectionObserver = class {
        observe() {}
        unobserve() {}
        disconnect() {}
        takeRecords() {
          return []
        }
      } as unknown as typeof IntersectionObserver
    })
    await openReport(page)
    const id = await post(page, 'rep', 'message', { text: 'A message' })
    await expect(page.locator('.answers')).toContainText('A message')
    await cli(svc, 'take', '--session', SESSION)
    await reply(svc, 'rep', id, 'An answer.')
    await expect(page.locator('.answers [data-reply-id]')).toHaveCount(1)
    await expect(page.locator('.reply-pill')).toHaveCount(0)
  },
  an_answer_said_to_be_saved: async (page) => {
    const letThrough = await submitAndComeBack(page)
    await letThrough()
    await expect(main(page).getByText('Your answer was saved.')).toBeVisible({ timeout: 15_000 })
  },
  an_answer_said_to_be_refused: async (page) => {
    const letThrough = await submitAndComeBack(page)
    await letThrough({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' })
    await expect(main(page).getByRole('alert')).toHaveText("Your answer wasn't saved (version_gone).", { timeout: 15_000 })
  },
  an_answer_caught_by_a_rewrite: async (page) => {
    const letThrough = await submitAndComeBack(page)
    await patchState(svc, 'pick', { rewriting: true })
    await expect(page.locator('.rewriting-banner')).toBeVisible()
    await letThrough()
    await expect(main(page).getByRole('alert')).toContainText('because the agent was rewriting this page. Your choices are kept.', { timeout: 15_000 })
  },
  what_a_stop_did: async (page) => {
    await publish(svc, 'other', 'report', 'Other Report', { format: 'markdown', body: 'Another short report.' })
    await publish(svc, 'rep', 'report', 'Long Report', { format: 'markdown', body: 'A short report.' })
    // A run of the page's session, as the page's read tells it, and a Stop that takes its time.
    await page.route('**/api/pages/rep', async (route) => {
      const response = await route.fetch()
      const read = (await response.json()) as { unattended: object }
      await route.fulfill({ response, json: { ...read, unattended: { ...read.unattended, run: { id: 'run-1', started_ms: Date.now(), stopped: false } } } })
    })
    let stopped!: () => void
    const done = new Promise<void>((resolve) => (stopped = resolve))
    await page.route('**/api/pages/rep/stop', async (route) => {
      await done
      await route.fulfill({ json: { stopped: true, run: 'run-1', set_aside: 0 } })
    })
    await pair(page, svc, '/pages/other')
    await expect(heading(page, 'Other Report')).toBeVisible()
    await page.keyboard.press('ControlOrMeta+k')
    await finder(page).getByRole('combobox').fill('Long Report')
    await expect(finder(page).getByRole('option')).toHaveCount(1)
    await page.keyboard.press('Enter')
    await expect(heading(page, 'Long Report')).toBeVisible()
    await page.getByRole('button', { name: 'Stop', exact: true }).click()
    await page.getByRole('button', { name: 'Stop Run', exact: true }).click()
    // From page to page and back, which one view shows: the Stop is still its own.
    await page.goBack()
    await expect(heading(page, 'Other Report')).toBeVisible()
    await page.goForward()
    await expect(heading(page, 'Long Report')).toBeVisible()
    stopped()
    await expect(page.locator('.stop-result')).toContainText('Stopped.')
  },
  a_card_marked_changed: async (page) => {
    await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
    await pair(page, svc, '/pages/pick')
    await page.getByRole('radio', { name: 'Postgres' }).check()
    // The pick is kept, and this load has seen no hand.
    await page.goto(`${svc.origin}/pages/pick`)
    await expect(page.getByRole('radio', { name: 'Postgres' })).toBeChecked()
    await publish(svc, 'pick', 'options', 'Pick a Database', { questions: [{ ...OPTIONS.questions[0], title: 'Which Database?' }] })
    await expect(main(page).getByText('Changed', { exact: true })).toBeVisible()
  },
}

for (const [what, leave] of Object.entries(LEFT)) {
  test(`background_tab_with_work_waits_${what}`, async ({ page }) => {
    await leave(page)
    await mark(page)
    // Going out of date in the background, and going there again once it is.
    await setVisibility(page, 'hidden')
    await newWebApp(page.context(), svc)
    await restart(svc)
    await expectWaiting(page)
    await setVisibility(page, 'visible')
    await setVisibility(page, 'hidden')
    await expectWaiting(page)
  })
}

test('background_tab_with_a_type_line_waits', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc, '/pages/pick')
  await expect(page.getByRole('radio', { name: 'Postgres' })).toBeEnabled()
  await mark(page)
  await setVisibility(page, 'hidden')
  // It could be sent as it is: nothing but the line holds Submit.
  await publish(svc, 'pick', 'blocks', 'Pick a Database', { blocks: [{ type: 'toggle', id: 'ship', label: 'Ship It', default: true }] })
  const line = main(page).locator('.type-line')
  await expect(line).toContainText('The agent changed this page from Options to Blocks.')
  await newWebApp(page.context(), svc)
  await restart(svc)
  await expectWaiting(page)
  await setVisibility(page, 'visible')
  await setVisibility(page, 'hidden')
  await expectWaiting(page)
  await setVisibility(page, 'visible')
  await expect(line).toContainText('The agent changed this page from Options to Blocks.')
  await expect(page.locator('.submit-row button.primary')).toBeDisabled()
})

test('refusal_is_told_before_a_background_reload', async ({ page, context }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc, '/pages/pick')
  await page.getByRole('radio', { name: 'Postgres' }).check()
  // The service is out of the tab's reach, and is slow to read the page once it is back.
  let away = true
  await page.route('**/api/**', async (route) => {
    if (away) return route.abort('connectionrefused')
    if (route.request().method() === 'GET' && route.request().url().endsWith('/api/pages/pick')) await new Promise((r) => setTimeout(r, 300))
    await route.continue()
  })
  await newWebApp(context, svc)
  await restart(svc)
  await expect(topBar(page)).toContainText('Reconnecting…')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(page.locator('.outbox-state')).toHaveText('Not sent yet')
  await publish(svc, 'pick', 'options', 'Pick a Database', { ...OPTIONS, summary: 'Second version.' })
  await topBar(page).getByRole('link', { name: 'Settings' }).click()
  await expect(heading(page, 'Settings')).toBeVisible()
  await page.goBack()
  await expect(page).toHaveURL(`${svc.origin}/pages/pick`)
  await mark(page)
  await setVisibility(page, 'hidden')
  away = false
  await expect(main(page).getByRole('status').filter({ hasText: REVIEW })).toBeVisible({ timeout: 15_000 })
  await expectWaiting(page)
  await expect(page.getByRole('radio', { name: 'Postgres' })).toBeChecked()
})

test('tab_in_view_is_not_reloaded', async ({ page }) => {
  await pair(page, svc)
  await expect(heading(page, 'Pages')).toBeVisible()
  await update(page)
  await expectWaiting(page)
  await restart(svc)
  await expect(topBar(page)).not.toContainText('Reconnecting…')
  await page.waitForTimeout(1_500)
  await expectWaiting(page)
})

test('no_reload_while_reconnecting', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  await expect(heading(page, 'Pages')).toBeVisible()
  await update(page)
  await halt(svc)
  await expect(topBar(page)).toContainText('Reconnecting…')
  await topBar(page).getByRole('link', { name: 'Settings' }).click()
  await expect(page).toHaveURL(`${svc.origin}/settings`)
  await expectWaiting(page, 'on another screen')
  await setVisibility(page, 'hidden')
  await expectWaiting(page, 'in the background')
  // Back up, it is judged again.
  await restart(svc)
  await expectReloaded(page)
  await expect(page).toHaveURL(`${svc.origin}/settings`)
})

test('reloads_once_for_the_same_web_app', async ({ page, context }) => {
  await pair(page, svc)
  await expect(heading(page, 'Pages')).toBeVisible()
  // What an open tab reads names another app than any load gets.
  await newWebApp(context, svc, 'checks')
  let loads = 0
  page.on('load', () => loads++)
  await setVisibility(page, 'hidden')
  await restart(svc)
  await expect.poll(() => loads).toBe(1)
  await expect(updateBar(page)).toBeVisible()
  await setVisibility(page, 'hidden')
  await restart(svc)
  await expect(topBar(page)).not.toContainText('Reconnecting…')
  await page.waitForTimeout(1_000)
  await topBar(page).getByRole('link', { name: 'Settings' }).click()
  await expect(heading(page, 'Settings')).toBeVisible()
  await page.waitForTimeout(400)
  expect(loads).toBe(1)
  await expect(updateBar(page)).toBeVisible()
})
