import { type Locator, type Page, type Request, type Route, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  cli,
  codexRecords,
  fixture,
  hook,
  listen,
  openCodexSession,
  pair,
  patchState,
  publish,
  publishFixture,
  restart,
  socket,
  startService,
  stopService,
} from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  // The session's first hook records its folder: its pages read `alpha`.
  await hook(svc, SESSION, 'start')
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
  await listen(svc)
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

  await hook(svc, SESSION, 'prompt')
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
  await listen(svc)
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
  await hook(svc, OTHER, 'start', '/u/repos/beta')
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
  await hook(svc, SESSION, 'prompt')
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

// An idle session nothing listens for (add-listening-display). The browser
// says so once 10 s have passed since the later of the last wait's end and
// the last hook. These tests install Playwright's clock at the real time and
// move it on, so only the browser's clock runs ahead of the service's.

const PLAIN = 'Agent idle'
const UNHEARD = 'Agent idle, not listening'
const STUCK = 'Agent not listening, answer not delivered'
/** Just past the 10 s the browser waits, from a last hook or wait no later than now. */
const PAST_GRACE_MS = 11_000

const allPages = (page: Page) => page.getByRole('main').getByRole('region', { name: 'All Pages' })
/** The All Pages row or card (whichever is shown) titled `title`. */
const item = (page: Page, title: string) =>
  allPages(page).locator('.row, .page-tile').filter({ has: page.getByRole('link', { name: title, exact: true }) })
/** Its agent cell, and the mark in it. */
const agentCell = (loc: Locator) => loc.locator('.row-agent, .tile-agent')
const agentMark = (loc: Locator) => agentCell(loc).getByRole('img')
const headerAgent = (page: Page) => page.locator('.page-head .agent-dot')
const pageCard = (page: Page, title: string) => page.getByRole('dialog', { name: `${title}: details`, exact: true })

/** What a mark draws: `dot`, `icon`, or `icon and warning`. */
const drawn = (loc: Locator) =>
  loc.evaluate((el) => {
    const icons = [...el.querySelectorAll('svg')].map((svg) => svg.getAttribute('width'))
    if (el.querySelector('.dot')) return icons.length === 0 ? 'dot' : 'dot and icon'
    return { '16': 'icon', '16,12': 'icon and warning' }[icons.join()] ?? `icons: ${icons.join()}`
  })

async function expectMark(loc: Locator, name: string, shape: string): Promise<void> {
  await expect(loc).toHaveAccessibleName(name)
  expect(await drawn(loc), name).toBe(shape)
}

async function expectWords(loc: Locator, words: string, shape: string): Promise<void> {
  await expect(loc).toHaveText(words)
  expect(await drawn(loc), words).toBe(shape)
}

/** Opens the page list in its own tab, as a table or as cards. */
async function listTab(page: Page, layout: 'List' | 'Cards'): Promise<Page> {
  const tab = await page.context().newPage()
  await tab.goto(svc.origin)
  await tab.getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name: layout, exact: true }).click()
  await expect(tab.locator('.held-list')).toHaveAttribute('data-layout', layout.toLowerCase())
  return tab
}

/** The boxes of the row and of each of its cells, and the point its mark is centred on. */
const places = (row: Locator) =>
  row.evaluate((el) => {
    const box = (e: Element) => {
      const { left, top, width, height } = e.getBoundingClientRect()
      return { left, top, width, height }
    }
    const mark = box(el.querySelector('.row-agent .dot, .row-agent svg')!)
    return {
      row: box(el),
      cells: [...el.querySelectorAll('[role="cell"]')].map(box),
      mark: { x: mark.left + mark.width / 2, y: mark.top + mark.height / 2 },
    }
  })

/** How far the first SVG of `agent`'s mark is from the left and the top of the box named `within` around it. */
const iconIn = (agent: Locator, within: string) =>
  agent.evaluate((el, selector) => {
    const [icon, box] = [el.querySelector('svg')!.getBoundingClientRect(), el.closest(selector)!.getBoundingClientRect()]
    return { left: icon.left - box.left, top: icon.top - box.top }
  }, within)

/** A message from the person on `page` (an id), sent as their browser does. */
async function sendMessage(from: Page, page: string): Promise<void> {
  const status = await from.evaluate(async (id) => {
    const res = await fetch(`/api/pages/${id}/answers`, {
      method: 'POST',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify({ version: 1, kind: 'message', client_id: `e2e-stuck-${id}`, data: { text: 'Go ahead' } }),
    })
    return res.status
  }, page)
  expect(status).toBe(200)
}

test('idle_session_without_a_wait_shows_unplugged', async ({ page }) => {
  await publish(svc, 'p', 'checks', 'Quiet Page')
  const hangUp = await listen(svc)
  await page.clock.install()
  await pair(page, svc, '/pages/p')
  const cards = await listTab(page, 'Cards')
  const list = await listTab(page, 'List')
  const row = item(list, 'Quiet Page')

  // While a wait is connected: the dot, however much time passes.
  await page.clock.fastForward(PAST_GRACE_MS)
  await expectWords(headerAgent(page), 'Idle', 'dot')
  await expectMark(agentMark(row), PLAIN, 'dot')
  await expectMark(agentMark(item(cards, 'Quiet Page')), PLAIN, 'dot')
  const header = (await page.locator('.made-by').boundingBox())!
  const before = await places(row)
  const title = row.getByRole('link', { name: 'Quiet Page', exact: true })
  await title.focus()

  hangUp()
  await expect
    .poll(async () => ((await socket(svc, 'GET', `/sessions/${SESSION}`)).body as { waiting: boolean }).waiting, { timeout: 20_000 })
    .toBe(false)
  await page.clock.fastForward(PAST_GRACE_MS)
  await expectWords(headerAgent(page), 'Idle, not listening', 'icon')
  await expectMark(agentMark(row), UNHEARD, 'icon')
  await expectMark(agentMark(item(cards, 'Quiet Page')), UNHEARD, 'icon')

  // The icon takes the dot's place: nothing moves, and focus stays.
  expect(await places(row)).toEqual(before)
  expect((await page.locator('.made-by').boundingBox())!.height).toBe(header.height)
  await expect(title).toBeFocused()

  // The words show on pointing, and in the page card.
  for (const tab of [list, cards]) {
    const cell = agentCell(item(tab, 'Quiet Page'))
    await cell.hover()
    await expect(cell.locator('.tip')).toHaveText(UNHEARD)
  }
  await row.locator('.row-age').hover()
  await expect(pageCard(list, 'Quiet Page').locator('.agent-dot')).toContainText('Idle, not listening')
  expect(await drawn(pageCard(list, 'Quiet Page').locator('.agent-dot'))).toBe('icon')
})

test('indicator_follows_the_wait_live', async ({ page }) => {
  // A closed stream can take 15 s to notice, on top of the 11 s here.
  test.setTimeout(60_000)
  await publish(svc, 'p', 'checks', 'Followed Page')
  // Real time, since the browser counts from the service's times: past the 10 s since the last hook.
  await page.waitForTimeout(PAST_GRACE_MS)
  await page.clock.install()
  await pair(page, svc, '/pages/p')
  await expect(headerAgent(page)).toHaveText('Idle, not listening')
  await mark(page)

  const hangUp = await listen(svc)
  await expect(headerAgent(page)).toHaveText('Idle')

  // The page reads again when the wait ends, and the 10 s start there.
  const reread = page.waitForResponse(
    async (r) =>
      r.url() === `${svc.origin}/api/pages/p` &&
      ((await r.json()) as { owner: { not_listening_since_ms: number | null } }).owner.not_listening_since_ms !== null,
    { timeout: 20_000 },
  )
  hangUp()
  await reread
  await page.clock.fastForward(5_000)
  await expect(headerAgent(page)).toHaveText('Idle')
  await page.clock.fastForward(6_000)
  await expect(headerAgent(page)).toHaveText('Idle, not listening')
  expect(await stillMarked(page)).toBe(true)
})

test('undelivered_answer_adds_a_warning', async ({ page }) => {
  await publish(svc, 'other', 'checks', 'Other Page')
  await publish(svc, 'asked', 'checks', 'Asked Page')
  await page.clock.install()
  await pair(page, svc, '/pages/asked')
  const other = await page.context().newPage()
  await other.goto(`${svc.origin}/pages/other`)
  const cards = await listTab(page, 'Cards')
  const list = await listTab(page, 'List')
  await page.clock.fastForward(PAST_GRACE_MS)
  /** Checks what each view says of both pages, and returns where the asked page's icon is in each. */
  const expectAsked = async (name: string, words: string, shape: string) => {
    await expectWords(headerAgent(page), words, shape)
    await expectMark(agentMark(item(list, 'Asked Page')), name, shape)
    await expectMark(agentMark(item(cards, 'Asked Page')), name, shape)
    await item(list, 'Asked Page').locator('.row-age').hover()
    await expect(pageCard(list, 'Asked Page').locator('.agent-dot')).toContainText(words)
    expect(await drawn(pageCard(list, 'Asked Page').locator('.agent-dot'))).toBe(shape)
    const inPageCard = await iconIn(pageCard(list, 'Asked Page').locator('.agent-dot'), '[role="dialog"]')
    await list.mouse.move(5, 5)
    await expect(pageCard(list, 'Asked Page')).toHaveCount(0)

    // The other page has nothing stuck, and both rows' icons line up.
    await expectWords(headerAgent(other), 'Idle, not listening', 'icon')
    await expectMark(agentMark(item(list, 'Other Page')), UNHEARD, 'icon')
    await expectMark(agentMark(item(cards, 'Other Page')), UNHEARD, 'icon')
    const inRow = await iconIn(agentMark(item(list, 'Asked Page')), '.row')
    expect((await iconIn(agentMark(item(list, 'Other Page')), '.row')).left).toBe(inRow.left)
    return {
      row: inRow,
      card: await iconIn(agentMark(item(cards, 'Asked Page')), '.page-tile'),
      pageCard: inPageCard,
      header: await iconIn(headerAgent(page), '.made-by'),
    }
  }

  const before = await expectAsked(UNHEARD, 'Idle, not listening', 'icon')
  await sendMessage(page, 'asked')
  expect(await expectAsked(STUCK, 'Not listening, answer not delivered', 'icon and warning')).toEqual(before)

  // Handed over but not confirmed is still undelivered.
  const claim = await socket(svc, 'POST', '/answers/claim', { session: SESSION, max: 10 })
  expect(claim.status).toBe(200)
  const items = (claim.body as { answers: { id: string; token: string }[] }).answers.map(({ id, token }) => ({ id, token }))
  expect(items).toHaveLength(1)
  expect(await expectAsked(STUCK, 'Not listening, answer not delivered', 'icon and warning')).toEqual(before)

  expect((await socket(svc, 'POST', '/answers/ack', { items })).status).toBe(200)
  expect(await expectAsked(UNHEARD, 'Idle, not listening', 'icon')).toEqual(before)
})

test('closed_pages_keep_the_dot_in_lists', async ({ page }) => {
  await publish(svc, 'open', 'options', 'Open Page', OPTIONS)
  await publish(svc, 'shut', 'options', 'Closed Page', OPTIONS)
  await patchState(svc, 'shut', { closed: true })
  await publish(svc, 'stuck', 'options', 'Closed and Stuck', OPTIONS)
  await patchState(svc, 'stuck', { closed: true })
  await page.clock.install()
  await pair(page, svc, '/pages/shut')
  await sendMessage(page, 'stuck')
  const cards = await listTab(page, 'Cards')
  const list = await listTab(page, 'List')
  await page.clock.fastForward(PAST_GRACE_MS)

  for (const tab of [list, cards]) {
    await expectMark(agentMark(item(tab, 'Open Page')), UNHEARD, 'icon')
    await expectMark(agentMark(item(tab, 'Closed Page')), PLAIN, 'dot')
    await expectMark(agentMark(item(tab, 'Closed and Stuck')), STUCK, 'icon and warning')
  }
  // Pointed at or opened, the closed page still says it.
  await item(list, 'Closed Page').locator('.row-age').hover()
  await expect(pageCard(list, 'Closed Page').locator('.agent-dot')).toContainText('Idle, not listening')
  await expectWords(headerAgent(page), 'Idle, not listening', 'icon')
})

test('restart_with_a_wait_running_stays_idle', async ({ page }) => {
  await publish(svc, 'p', 'checks', 'Restarted Page')
  const waiting = async () => ((await socket(svc, 'GET', `/sessions/${SESSION}`)).body as { waiting: boolean }).waiting
  // The real `wait`. It ends with the test's message, or by itself 30 s after its service has gone.
  const wait = cli(svc, 'wait', '--session', SESSION)
  await expect.poll(waiting).toBe(true)
  await page.clock.install()
  await pair(page, svc, '/pages/p')
  await expect(headerAgent(page)).toHaveText('Idle')
  const { boot } = (await (await page.request.get(`${svc.origin}/api/pages/p`, { headers: { 'X-Agent-Office': '1' } })).json()) as { boot: string }

  // The page reads again from the new service, once with the wait back.
  const reread = page.waitForResponse(async (r) => {
    if (r.url() !== `${svc.origin}/api/pages/p` || r.status() !== 200) return false
    const read = (await r.json()) as { boot: string; owner: { not_listening_since_ms: number | null } }
    return read.boot !== boot && read.owner.not_listening_since_ms === null
  })
  await restart(svc)
  await expect.poll(waiting).toBe(true)
  await reread
  await expect(headerAgent(page)).toHaveText('Idle')
  await page.clock.fastForward(PAST_GRACE_MS)
  await expect(headerAgent(page)).toHaveText('Idle')

  await sendMessage(page, 'p')
  expect(await wait).toEqual({ code: 0, stdout: '{"held":1}\n' })
})

const CODEX_SESSION = '01a2cdd4-fc70-7993-a345-ce9c25805c5d'

test('session_the_service_wakes_reads_idle_while_open', async ({ page }) => {
  // With test hooks on and no program set, no wake runs.
  const woken = await startService({ hooks: true })
  try {
    const close = await openCodexSession(woken, CODEX_SESSION)
    const signal = { session: CODEX_SESSION, host: 'codex', folder: '/u/repos/alpha', records_dir: codexRecords(woken), signal: 'stop_idle' }
    expect((await socket(woken, 'POST', '/signals', signal)).status).toBe(204)
    await publish(woken, 'p', 'checks', 'Codex Page', {}, undefined, CODEX_SESSION, ['--host', 'codex'])
    await page.clock.install()
    await pair(page, woken, '/pages/p')
    await expectWords(headerAgent(page), 'Idle', 'dot')
    // It has no wait and needs none.
    await page.clock.fastForward(PAST_GRACE_MS)
    await expectWords(headerAgent(page), 'Idle', 'dot')

    await close()
    await page.reload()
    await page.clock.fastForward(PAST_GRACE_MS)
    await expectWords(headerAgent(page), 'Idle, not listening', 'icon')

    await mark(page)
    await sendMessage(page, 'p')
    await expectWords(headerAgent(page), 'Not listening, answer not delivered', 'icon and warning')
    expect(await stillMarked(page)).toBe(true)
  } finally {
    await stopService(woken)
  }
})

test('codex_session_opens_only_with_test_hooks', async () => {
  await expect(openCodexSession(svc, CODEX_SESSION)).rejects.toThrow('test hooks')
})
