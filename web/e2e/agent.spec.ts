import { type Page, type Request, type Route, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  fixture,
  hook,
  pair,
  patchState,
  publish,
  publishFixture,
  startService,
  stopService,
} from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  // The session's first hook records its folder: its pages read `alpha`.
  await hook(svc, SESSION, 'session_start')
})

test.afterEach(async () => {
  await stopService(svc)
})

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}
const OTHER = 'e2e-other-session'

const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const madeBy = (page: Page) => page.locator('.page-head .made-by')
const messageBox = (page: Page) => page.getByRole('textbox', { name: 'Message', exact: true })
const nav = (page: Page) => page.locator('nav.nav')
const toasts = (page: Page) => page.getByRole('status', { name: 'Notifications' }).locator('.toast')

/** The plan fixture with enough sections that its message box starts out of view. */
function longPlan() {
  const plan = fixture('plan')
  const sections = (plan.data.sections as unknown[]).slice()
  for (let i = 4; i <= 16; i++) {
    sections.push({ heading: `${i}. More Work`, body: `Step ${i}. ${'A line of plan text that takes room. '.repeat(6)}` })
  }
  return { ...plan, data: { ...plan.data, sections } }
}

/** Marks the document, so a later check can tell it was never reloaded. */
async function mark(page: Page): Promise<void> {
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })
}

const stillMarked = (page: Page) => page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark === 1)

test('agent_indicator_follows_turn_live', async ({ page, context }) => {
  await publish(svc, 'p', 'checks', 'Turn Page')
  await pair(page, svc, '/pages/p')
  const list = await context.newPage()
  await list.goto(svc.origin)
  const header = page.locator('.page-head .agent-dot')
  // The header shows a dot and its word; the row's agent cell a dot named by the state.
  const cell = list.getByRole('region', { name: 'All Pages' }).locator('.row').filter({ hasText: 'Turn Page' }).locator('.row-agent')
  const row = cell.getByRole('img')
  await expect(header).toHaveText('Idle')
  await expect(row).toHaveAccessibleName('Agent idle')
  await expect(header.locator('.dot')).toHaveCount(1)
  await expect(cell.locator('.dot')).toHaveCount(1)
  await expect(cell).toHaveText('')
  await mark(page)
  await mark(list)

  await hook(svc, SESSION, 'user_prompt_submit')
  await expect(header).toHaveText('Working')
  await expect(row).toHaveAccessibleName('Agent working')

  await hook(svc, SESSION, 'stop_idle')
  await expect(header).toHaveText('Idle')
  await expect(row).toHaveAccessibleName('Agent idle')
  expect(await stillMarked(page)).toBe(true)
  expect(await stillMarked(list)).toBe(true)
})

test('page_header_shows_made_by_line', async ({ page }) => {
  await publish(svc, 'made', 'options', 'Made Page', OPTIONS)
  await patchState(svc, 'made', { status: 'Thinking it over' })
  await page.clock.install()
  await pair(page, svc, '/pages/made')
  await expect(heading(page)).toHaveText('Made Page')
  await expect(madeBy(page)).toHaveText('By alpha · Idle · changed just now')

  await page.clock.fastForward('01:00')
  await expect(madeBy(page)).toHaveText('By alpha · Idle · changed 1 min ago')
  // The label, never the folder.
  await expect(page.locator('.page-head')).not.toContainText('/u/repos')
})

test('message_button_focuses_message_box', async ({ page }) => {
  await publishFixture(svc, 'long', longPlan(), 'Long Plan')
  await pair(page, svc, '/pages/long')
  await expect(heading(page)).toHaveText('Long Plan')
  const box = messageBox(page)
  await expect(box).not.toBeInViewport()
  await expect(box).not.toBeFocused()

  await page.getByRole('button', { name: 'Message', exact: true }).click()
  await expect(box).toBeFocused()
  await expect(box).toBeInViewport()
  await expect(page).toHaveURL(`${svc.origin}/pages/long`)
})

test('read_error_shows_try_again_that_reads_again', async ({ page }) => {
  await publish(svc, 'flaky', 'checks', 'Flaky Page')
  const url = `${svc.origin}/api/pages/flaky`
  const gets: Request[] = []
  page.on('request', (r) => {
    if (r.method() === 'GET' && r.url() === url) gets.push(r)
  })
  // Failing reads are held until the clock is paused, so the tracker's
  // retry timer is set on a clock that never moves.
  let release!: () => void
  const paused = new Promise<void>((r) => (release = r))
  let open = 0
  const fail = async (route: Route) => {
    open += 1
    await paused
    await route.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ code: 'internal', detail: 'injected' }) })
    open -= 1
  }
  await page.route(url, fail)
  await page.clock.install()
  const firstRead = page.waitForRequest((r) => r.method() === 'GET' && r.url() === url)
  const stream = page.waitForResponse(`${svc.origin}/api/events`)
  await pair(page, svc, '/pages/flaky')
  await firstRead
  // Pause a second ahead of the page's own clock: Node's clock and the time the
  // command takes to reach a busy page can eat a smaller margin.
  await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 1_000)
  release()
  await stream

  const tryAgain = page.getByRole('button', { name: 'Try Again', exact: true })
  await expect(page.getByText("The page couldn't be read (internal).")).toBeVisible()
  await expect(tryAgain).toBeVisible()
  await expect.poll(() => open).toBe(0)
  await page.unroute(url, fail)

  // With the clock paused, nothing reads again by itself.
  const before = gets.length
  await new Promise((r) => setTimeout(r, 1_500))
  expect(gets.length).toBe(before)
  await expect(tryAgain).toBeVisible()

  await tryAgain.click()
  await expect(heading(page)).toHaveText('Flaky Page')
  expect(gets.length).toBeGreaterThan(before)
})

test('live_changes_never_move_focus_or_route', async ({ page, context }) => {
  await publishFixture(svc, 'a', longPlan(), 'Typing Page')
  await publish(svc, 'c', 'options', 'Doomed Question', OPTIONS)
  await publish(svc, 'd', 'checks', 'Pin Me')
  await hook(svc, OTHER, 'session_start', '/u/repos/beta')
  await pair(page, svc, '/pages/a')
  await expect(heading(page)).toHaveText('Typing Page')
  // The plan and the doomed question wait on you.
  await expect(nav(page)).toContainText('Waiting on You (2)')
  const other = await context.newPage()
  await other.goto(svc.origin)
  const allPages = other.getByRole('region', { name: 'All Pages' })
  await expect(allPages.getByRole('link', { name: 'Pin Me', exact: true })).toBeVisible()

  const box = messageBox(page)
  await box.click()
  await page.keyboard.type('Hello world')
  // The caret sits after "Hello ".
  for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowLeft')
  const snap = () =>
    page.evaluate(() => {
      const w = window as unknown as { __aoFocused?: Element | null }
      w.__aoFocused ??= document.activeElement
      const el = document.activeElement as HTMLTextAreaElement | null
      return {
        same: document.activeElement === w.__aoFocused,
        start: el?.selectionStart,
        end: el?.selectionEnd,
        scrollY: Math.round(window.scrollY),
        url: location.href,
        dialogs: document.querySelectorAll('dialog[open]').length,
      }
    })
  const before = await snap()
  expect(before).toMatchObject({ same: true, start: 6, end: 6, dialogs: 0, url: `${svc.origin}/pages/a` })
  expect(before.scrollY).toBeGreaterThan(0)
  await mark(page)

  // Another session publishes a page that starts waiting.
  await publish(svc, 'b', 'options', 'Other Question', OPTIONS, undefined, OTHER)
  await expect(toasts(page).filter({ hasText: 'Other Question' })).toBeVisible()
  await expect(nav(page)).toContainText('Waiting on You (3)')

  // This page's session changes its turn.
  await hook(svc, SESSION, 'user_prompt_submit')
  await expect(madeBy(page)).toContainText('Working')

  // Another page is pinned in the second tab; this tab reads the list again.
  const reread = page.waitForResponse(
    (r) => new URL(r.url()).pathname === '/api/pages' && r.request().method() === 'GET',
  )
  await allPages.getByRole('button', { name: 'Pin Pin Me', exact: true }).click()
  await expect(allPages.getByRole('button', { name: 'Pin Pin Me', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await reread

  // A third page is deleted.
  const status = await other.evaluate(async () => {
    const res = await fetch('/api/pages/c', {
      method: 'DELETE',
      credentials: 'same-origin',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      body: JSON.stringify({ held_shown: 0 }),
    })
    return res.status
  })
  expect(status).toBe(200)
  await expect(nav(page)).toContainText('Waiting on You (2)')

  expect(await snap()).toEqual(before)
  await expect(box).toHaveValue('Hello world')
  expect(await stillMarked(page)).toBe(true)
  // Typing goes on where the caret was.
  await page.keyboard.type('big ')
  await expect(box).toHaveValue('Hello big world')
})
