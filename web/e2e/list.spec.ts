import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Locator, type Page, type Request, expect, test } from '@playwright/test'
import { parse } from 'yaml'
import {
  SESSION,
  type Service,
  cli,
  failOpening,
  fixture,
  hook,
  opened,
  pair,
  patchState,
  pin,
  publish,
  publishFixture,
  socket,
  startService,
  stopService,
} from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  // The session's first hook records its folder: every row reads `alpha`.
  await hook(svc, SESSION, 'start')
})

test.afterEach(async () => {
  await stopService(svc)
})

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}
const CLOSED = { closed: true }
const ONE_HELD = "1 answer, message or comment hasn't reached the session yet. It'll be discarded."
const NOT_REACHED = "an answer hasn't reached its session yet"

const main = (page: Page) => page.getByRole('main')
const allSection = (page: Page) => main(page).getByRole('region', { name: 'All Pages' })
const allRows = (page: Page) => allSection(page).locator('.row')
// By class: an inert (greyed) row is left out of the accessibility tree.
const allTitles = (page: Page) => allRows(page).locator('.row-title')
const heldList = (page: Page) => main(page).locator('.held-list')
const changesLine = (page: Page) => heldList(page).getByText(/^\d+ changes? waiting$/)
const search = (page: Page) => main(page).getByRole('searchbox', { name: 'Search pages' })
const filter = (page: Page) => main(page).getByRole('combobox', { name: 'Filter' })
const sort = (page: Page) => main(page).getByRole('combobox', { name: 'Sort' })
const rowButton = (page: Page, name: string) => allSection(page).getByRole('button', { name, exact: true })
/** Pin toggles in All Pages that are pressed (pinned). */
const pressedPins = (page: Page) => allSection(page).getByRole('button', { name: /^Pin /, pressed: true })
const listed = (page: Page, title: string) => main(page).getByRole('link', { name: title, exact: true })
const query = (page: Page) => Object.fromEntries(new URL(page.url()).searchParams)
/** A point in the header, outside every list. */
const leaveList = (page: Page) => page.mouse.move(5, 5)

let made = 0

/** An agent-made message on `id`, sent over the socket: Held until taken. */
function agentMessage(id: string, version: number, text: string) {
  return socket(svc, 'POST', '/answers', {
    page: id,
    version,
    kind: 'message',
    client_id: `e2e-list-${Date.now()}-${made++}`,
    data: { text },
  })
}

/** Marks the document, so a later check can tell it was never reloaded. */
async function mark(page: Page): Promise<void> {
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })
}

const stillMarked = (page: Page) => page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark === 1)

/** Every `DELETE /api/pages/...` the page sends, in order. */
function watchDeletes(page: Page): Request[] {
  const sent: Request[] = []
  page.on('request', (r) => {
    if (r.method() === 'DELETE' && new URL(r.url()).pathname.startsWith('/api/pages/')) sent.push(r)
  })
  return sent
}

const pathOf = (r: Request) => new URL(r.url()).pathname

/** Publishes a question page and closes it: only question pages close. */
async function closedPage(id: string, title: string): Promise<void> {
  await publish(svc, id, 'options', title, OPTIONS)
  await patchState(svc, id, CLOSED)
}

test('list_row_shows_state_owner_and_age', async ({ page }) => {
  const long = `A very long title that goes on and on ${'and further still '.repeat(8)}to the end`
  await publish(svc, 'long', 'checks', long)
  await publishFixture(svc, 'shut', fixture('plan'), 'Shut Plan')
  await patchState(svc, 'shut', CLOSED)
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)

  await page.clock.install()
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Pick a Database', 'Shut Plan', long])
  const [first, second, third] = [allRows(page).nth(0), allRows(page).nth(1), allRows(page).nth(2)]
  await expect(first).toContainText('Waiting')
  await expect(first.getByRole('img', { name: 'Options page', exact: true })).toBeVisible()
  await expect(second.getByRole('img', { name: 'Plan page', exact: true })).toBeVisible()
  await expect(third.getByRole('img', { name: 'Checks page', exact: true })).toBeVisible()
  await expect(first).not.toContainText('Closed')
  await expect(first.getByText('alpha', { exact: true })).toHaveAttribute('title', SESSION.slice(0, 8))
  await expect(first).toContainText('just now')
  await expect(second).toContainText('Closed')
  await expect(second).not.toContainText('Waiting')
  await expect(third).not.toContainText('Waiting')
  await expect(third).not.toContainText('Closed')
  // Waiting pages show in Waiting on You too.
  await expect(main(page).getByRole('region', { name: 'Waiting on You' }).getByRole('link')).toHaveText(['Pick a Database'])

  // Ages follow the clock, with no new read.
  await page.clock.fastForward('05:00')
  await expect(first).toContainText('5 min ago')
  await expect(second).toContainText('5 min ago')

  // Pin and Delete are named with the page's title.
  await expect(rowButton(page, 'Pin Pick a Database')).toBeVisible()
  await expect(rowButton(page, 'Delete Pick a Database')).toBeVisible()
  await expect(rowButton(page, `Pin ${long}`)).toBeVisible()

  // One line high: the long title is cut short on screen, whole for assistive technology.
  const heights = await Promise.all([first, third].map(async (r) => (await r.boundingBox())?.height ?? 0))
  expect(heights[1]).toBeGreaterThan(0)
  expect(Math.abs(heights[1]! - heights[0]!)).toBeLessThanOrEqual(1)
  const title = allSection(page).getByRole('link', { name: long, exact: true })
  await expect(title).toBeVisible()
  expect(await title.evaluate((a) => a.scrollWidth > a.clientWidth)).toBe(true)
})

const DESIGN_MD = fileURLToPath(new URL('../../DESIGN.md', import.meta.url))

/** A light-mode colour token from DESIGN.md as the browser computes it: `rgb(r, g, b)`. */
function token(name: string): string {
  const front = /^---\n([\s\S]*?)\n---\n/.exec(readFileSync(DESIGN_MD, 'utf8'))?.[1] ?? ''
  const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(
    (parse(front) as { colors: { light: Record<string, string> } }).colors.light[name] ?? '',
  )
  if (!hex) throw new Error(`colors.light.${name} is not #RRGGBB`)
  return `rgb(${hex
    .slice(1)
    .map((h) => parseInt(h, 16))
    .join(', ')})`
}

const css = (el: Locator, prop: string) => el.evaluate((e, p) => getComputedStyle(e).getPropertyValue(p), prop)

/** Whether the point at the middle of `el` hits `el` itself (or inside it): nothing clips or covers it. */
const unclipped = (el: Locator) =>
  el.evaluate((e) => {
    const r = e.getBoundingClientRect()
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)
    return r.width > 0 && r.bottom <= window.innerHeight && r.right <= window.innerWidth && !!hit && e.contains(hit)
  })

test('list_is_a_table_with_fixed_columns', async ({ page }) => {
  await hook(svc, 'e2e-short-repo', 'start', '/u/repos/x')
  await hook(svc, 'e2e-long-repo', 'start', '/u/repos/a-repository-with-a-very-long-name-indeed')
  const titles = ['Short', 'A title that is forty characters in all.', `${'A long title that keeps going '.repeat(5).slice(0, 119)}.`]
  expect(titles.map((t) => t.length)).toEqual([5, 40, 120])
  await publish(svc, 't120', 'checks', titles[2]!, {}, undefined, 'e2e-long-repo')
  await closedPage('t40', titles[1]!)
  await publish(svc, 't5', 'options', titles[0]!, OPTIONS, undefined, 'e2e-short-repo')
  await pair(page, svc)

  const table = allSection(page).getByRole('table')
  await expect(table).toBeVisible()
  for (const name of ['Page', 'Repo', 'State', 'Agent', 'Age']) {
    await expect(table.getByRole('columnheader', { name, exact: true })).toBeVisible()
  }
  await expect(allTitles(page)).toHaveText(titles)
  await expect(table.getByRole('rowgroup')).toHaveCount(2)

  // Each column starts at the same pixel on every row, the heading row too.
  const lefts = await table.getByRole('row').evaluateAll((rows) =>
    rows.map((r) =>
      Array.from(r.querySelectorAll(':scope > [role="cell"], :scope > [role="columnheader"]')).map((c) =>
        Math.round(c.getBoundingClientRect().left),
      ),
    ),
  )
  expect(lefts).toHaveLength(4)
  const [head, ...body] = lefts
  expect(body[0]).toHaveLength(9)
  for (const row of body) expect(row).toEqual(body[0])
  // The heading row has one Actions heading over the open, pin and delete columns.
  expect(head).toEqual(body[0]!.slice(0, 7))
  await expect(table.getByRole('columnheader', { name: 'Actions', exact: true })).toHaveAttribute('aria-colspan', '3')

  // One line each: the long title and repo end in an ellipsis on screen.
  const heights = await allRows(page).evaluateAll((rows) => rows.map((r) => Math.round(r.getBoundingClientRect().height)))
  expect(new Set(heights).size).toBe(1)
  const long = allSection(page).getByRole('link', { name: titles[2]!, exact: true })
  expect(await long.evaluate((a) => a.scrollWidth > a.clientWidth)).toBe(true)
  const repo = allRows(page).nth(2).getByText('a-repository-with-a-very-long-name-indeed', { exact: true })
  expect(await repo.evaluate((a) => a.scrollWidth > a.clientWidth)).toBe(true)
})

test('rows_are_striped_and_waiting_rows_have_an_edge', async ({ page }) => {
  await closedPage('shut', 'Closed Row')
  await publish(svc, 'plain', 'checks', 'Plain Row')
  await publish(svc, 'ask', 'options', 'Waiting Row', OPTIONS)
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Waiting Row', 'Plain Row', 'Closed Row'])
  await leaveList(page)
  const [first, second, third] = [allRows(page).nth(0), allRows(page).nth(1), allRows(page).nth(2)]

  await expect.poll(() => css(first, 'background-color')).toBe(token('surface'))
  await expect.poll(() => css(second, 'background-color')).toBe(token('stripe'))
  await expect.poll(() => css(third, 'background-color')).toBe(token('surface'))
  // The heading row reads in `muted`.
  const heading = allSection(page).getByRole('columnheader', { name: 'Page', exact: true })
  expect(await css(heading, 'color')).toBe(token('muted'))

  // Hover raises a row to `stripe-hover`.
  await third.hover()
  await expect.poll(() => css(third, 'background-color')).toBe(token('stripe-hover'))
  await second.hover()
  await expect.poll(() => css(second, 'background-color')).toBe(token('stripe-hover'))

  // The waiting row has a 3 px `waiting` bar on its left edge; the others none.
  expect(await css(first, 'box-shadow')).toBe(`${token('waiting')} 3px 0px 0px 0px inset`)
  expect(await css(second, 'box-shadow')).toBe('none')
  expect(await css(third, 'box-shadow')).toBe('none')
})

test('pin_is_one_toggle_with_pressed_state', async ({ page }) => {
  await publish(svc, 'other', 'checks', 'Other Page')
  await publish(svc, 'target', 'checks', 'Target Page')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Target Page', 'Other Page'])
  const row = allRows(page).first()
  const toggle = rowButton(page, 'Pin Target Page')
  await expect(row.getByRole('button', { name: /pin/i })).toHaveCount(1)
  await expect(toggle).toHaveAttribute('aria-pressed', 'false')

  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-pressed', 'true')
  await expect(row.getByRole('button', { name: /pin/i })).toHaveCount(1)
  await expect(allSection(page).getByRole('button', { name: /^Unpin/ })).toHaveCount(0)
  await expect(allSection(page).getByText('Pinned', { exact: true })).toHaveCount(0)
  // Pressed, the pin's icon is filled with `primary`.
  await expect.poll(() => css(toggle.locator('svg'), 'fill')).toBe(token('primary'))

  // Pressed again, it unpins.
  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-pressed', 'false')
  await expect.poll(() => css(toggle.locator('svg'), 'fill')).toBe('none')
})

test('icon_cells_have_names_and_tooltips', async ({ page }) => {
  await publishFixture(svc, 'plan', fixture('plan'), 'The Plan')
  await hook(svc, SESSION, 'prompt')
  await pair(page, svc)
  const row = allRows(page).first()
  const type = row.getByRole('cell').filter({ has: page.getByRole('img', { name: 'Plan page', exact: true }) })
  const agent = row.getByRole('cell').filter({ has: page.getByRole('img', { name: 'Agent working', exact: true }) })
  await expect(type).toHaveCount(1)
  await expect(agent).toHaveCount(1)
  const tips = row.locator('.tip')
  await expect(tips).toHaveCount(0)

  for (const [cell, text] of [
    [type, 'Plan page'],
    [agent, 'Agent working'],
    [row.getByRole('cell').filter({ has: page.getByRole('button', { name: 'Pin The Plan', exact: true }) }), 'Pin'],
    [row.getByRole('cell').filter({ has: page.getByRole('button', { name: 'Delete The Plan', exact: true }) }), 'Delete'],
  ] as const) {
    await cell.hover()
    await expect(tips).toHaveText([text])
    // Shown whole: no cell clips it.
    expect(await unclipped(tips.first()), `${text} tooltip clipped`).toBe(true)
  }
  await leaveList(page)
  await expect(tips).toHaveCount(0)
})

test('list_shows_skeleton_until_first_listing', async ({ page }) => {
  await publish(svc, 'late', 'checks', 'Late Page')
  let open!: () => void
  let gate = new Promise<void>((resolve) => (open = resolve))
  let held = 0
  await page.route(`${svc.origin}/api/pages`, async (route) => {
    if (route.request().method() === 'GET') {
      held += 1
      await gate
    }
    await route.continue()
  })
  await pair(page, svc)
  await expect.poll(() => held).toBeGreaterThan(0)

  const skeleton = main(page).locator('.list-skeleton')
  await expect(skeleton.locator('.skeleton-row')).toHaveCount(6)
  await expect(skeleton.locator('.row-head')).toContainText('Page')
  await expect(main(page).getByRole('status').filter({ hasText: 'Loading pages' })).toHaveCount(1)
  await expect(main(page).getByText('Loading…')).toHaveCount(0)
  await expect(allTitles(page)).toHaveCount(0)

  open()
  await expect(allTitles(page)).toHaveText(['Late Page'])
  await expect(skeleton).toHaveCount(0)
  await expect(main(page).getByRole('status').filter({ hasText: 'Loading pages' })).toHaveCount(0)

  // Waiting on You shows the same skeleton while its first listing is delayed.
  gate = new Promise<void>((resolve) => (open = resolve))
  await page.goto(`${svc.origin}/waiting`)
  await expect(main(page).locator('.list-skeleton .skeleton-row')).toHaveCount(6)
  open()
  await expect(main(page).getByText('Nothing is waiting on you.')).toBeVisible()
})

test('list_filter_sort_and_search_follow_url', async ({ page }) => {
  await closedPage('c2', 'Plan Alpha')
  await closedPage('c1', 'Plan Bravo')
  await closedPage('c3', 'Old Notes')
  await publish(svc, 'o1', 'checks', 'Plan Open')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Plan Open', 'Old Notes', 'Plan Bravo', 'Plan Alpha'])
  await expect(filter(page)).toHaveValue('all')
  await expect(sort(page)).toHaveValue('changed')
  expect(query(page)).toEqual({})

  await filter(page).selectOption({ label: 'Closed' })
  await expect(allTitles(page)).toHaveText(['Old Notes', 'Plan Bravo', 'Plan Alpha'])
  await sort(page).selectOption({ label: 'A to Z' })
  await expect(allTitles(page)).toHaveText(['Old Notes', 'Plan Alpha', 'Plan Bravo'])
  await search(page).pressSequentially('plan')
  await expect(allTitles(page)).toHaveText(['Plan Alpha', 'Plan Bravo'])
  await expect.poll(() => query(page)).toEqual({ show: 'closed', sort: 'title', q: 'plan' })

  await page.reload()
  await expect(allTitles(page)).toHaveText(['Plan Alpha', 'Plan Bravo'])
  await expect(filter(page)).toHaveValue('closed')
  await expect(sort(page)).toHaveValue('title')
  await expect(search(page)).toHaveValue('plan')

  // Typing replaced its entry; the filter and sort each pushed one.
  await page.goBack()
  await expect.poll(() => query(page)).toEqual({ show: 'closed' })
  await expect(allTitles(page)).toHaveText(['Old Notes', 'Plan Bravo', 'Plan Alpha'])
  await expect(filter(page)).toHaveValue('closed')
  await expect(sort(page)).toHaveValue('changed')
  await expect(search(page)).toHaveValue('')
})

test('pinned_pages_sort_first', async ({ page }) => {
  await publish(svc, 'old', 'checks', 'Oldest Page')
  await publish(svc, 'mid', 'checks', 'Middle Page')
  await publish(svc, 'new', 'checks', 'Newest Page')
  await pair(page, svc)
  await sort(page).selectOption({ label: 'Newest' })
  await expect(allTitles(page)).toHaveText(['Newest Page', 'Middle Page', 'Oldest Page'])
  await expect(pressedPins(page)).toHaveCount(0)

  await pin(page, 'old', true)
  await expect(allTitles(page)).toHaveText(['Oldest Page', 'Newest Page', 'Middle Page'])
  await expect(allRows(page).first().getByRole('button', { name: 'Pin Oldest Page', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await expect(pressedPins(page)).toHaveCount(1)

  await sort(page).selectOption({ label: 'A to Z' })
  await expect(allTitles(page)).toHaveText(['Oldest Page', 'Middle Page', 'Newest Page'])
  await filter(page).selectOption({ label: 'Open' })
  await expect(allTitles(page)).toHaveText(['Oldest Page', 'Middle Page', 'Newest Page'])
})

test('search_with_no_match_offers_clear', async ({ page }) => {
  await publish(svc, 'r1', 'checks', 'First Report')
  await publish(svc, 'r2', 'checks', 'Second Report')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Second Report', 'First Report'])
  await expect(main(page).getByText('No pages match.')).toHaveCount(0)

  await search(page).pressSequentially('zzqx')
  await expect(allTitles(page)).toHaveCount(0)
  await expect(main(page).getByText('No pages match.')).toBeVisible()
  await main(page).getByRole('button', { name: 'Clear Search' }).click()
  await expect(allTitles(page)).toHaveText(['Second Report', 'First Report'])
  await expect(search(page)).toHaveValue('')
  await expect.poll(() => query(page)).toEqual({})
  await expect(main(page).getByText('No pages match.')).toHaveCount(0)
})

test('pin_from_row_moves_page_first_in_every_tab', async ({ page, context }) => {
  await publish(svc, 'p1', 'checks', 'First Page')
  await publish(svc, 'p2', 'checks', 'Second Page')
  await publish(svc, 'p3', 'checks', 'Third Page')
  await pair(page, svc)
  const other = await context.newPage()
  await other.goto(`${svc.origin}/`)
  for (const tab of [page, other]) {
    await expect(allTitles(tab)).toHaveText(['Third Page', 'Second Page', 'First Page'])
    await mark(tab)
  }

  const sent = page.waitForRequest((r) => r.method() === 'PUT' && r.url().endsWith('/api/pages/p1/pin'))
  await rowButton(page, 'Pin First Page').click()
  expect((await sent).postDataJSON()).toEqual({ pinned: true })
  for (const tab of [page, other]) {
    await expect(allTitles(tab)).toHaveText(['First Page', 'Third Page', 'Second Page'])
    await expect(allRows(tab).first().getByRole('button', { name: 'Pin First Page', exact: true })).toHaveAttribute('aria-pressed', 'true')
    expect(await stillMarked(tab)).toBe(true)
  }
  const stored = (await socket(svc, 'GET', '/pages')).body as { pages: { id: string; pinned_ms: number | null }[] }
  expect(stored.pages.find((p) => p.id === 'p1')?.pinned_ms).not.toBeNull()
})

test('delete_from_row_uses_confirm_step_and_stays_on_list', async ({ page, context }) => {
  await publish(svc, 'doomed', 'options', 'Doomed Page', OPTIONS)
  await publish(svc, 'kept', 'checks', 'Kept Page')
  expect((await agentMessage('doomed', 1, 'Before the delete')).status).toBe(200)
  await pair(page, svc)
  const other = await context.newPage()
  await other.goto(`${svc.origin}/`)
  await expect(listed(other, 'Doomed Page').first()).toBeVisible()

  const confirmStep = page.getByRole('alertdialog', { name: 'Delete this page?' })
  await rowButton(page, 'Delete Doomed Page').click()
  await expect(confirmStep.getByRole('button', { name: 'Cancel', exact: true })).toBeFocused()
  await expect(confirmStep).toContainText(ONE_HELD)

  const sent = page.waitForRequest((r) => r.method() === 'DELETE' && r.url().endsWith('/api/pages/doomed'))
  await confirmStep.getByRole('button', { name: 'Delete', exact: true }).click()
  expect((await sent).postDataJSON()).toEqual({ held_shown: 1 })
  for (const tab of [page, other]) {
    await expect(listed(tab, 'Doomed Page')).toHaveCount(0)
    await expect(listed(tab, 'Kept Page')).toBeVisible()
  }
  await expect(confirmStep).toHaveCount(0)
  expect(page.url()).toBe(`${svc.origin}/`)
  // Focus went to the list view's heading.
  await expect(main(page).getByRole('heading', { level: 1, name: 'Pages', exact: true })).toBeFocused()
  expect((await socket(svc, 'GET', '/pages/doomed')).status).toBe(404)
})

test('clear_closed_removes_only_closed_unpinned_delivered_pages', async ({ page }) => {
  await closedPage('done', 'Closed Done')
  await closedPage('kept-pin', 'Closed Pinned')
  await publish(svc, 'kept-held', 'options', 'Closed Held', OPTIONS)
  expect((await agentMessage('kept-held', 1, 'Not taken yet')).status).toBe(200)
  await patchState(svc, 'kept-held', CLOSED)
  await publish(svc, 'open', 'checks', 'Open Page')
  await pair(page, svc)
  await pin(page, 'kept-pin', true)
  await expect(allRows(page).first().getByRole('button', { name: 'Pin Closed Pinned', exact: true })).toHaveAttribute('aria-pressed', 'true')
  const deletes = watchDeletes(page)

  await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
  const step = page.getByRole('alertdialog', { name: 'Clear closed pages?' })
  await expect(step.getByRole('button', { name: 'Cancel', exact: true })).toBeFocused()
  await expect(step.getByRole('list', { name: /will be deleted/ }).getByRole('listitem')).toHaveText(['Closed Done'])
  const kept = step.getByRole('list', { name: /^Kept, because an answer hasn't reached its session yet/ })
  await expect(kept.getByRole('listitem')).toHaveText(['Closed Held'])
  await expect(kept.getByRole('link', { name: 'Closed Held' })).toBeVisible()
  await expect(step).not.toContainText('Closed Pinned')
  await expect(step).not.toContainText('Open Page')

  await step.getByRole('button', { name: 'Delete Pages' }).click()
  await expect(main(page).getByText('Deleted 1 page.')).toBeVisible()
  await expect(step).toHaveCount(0)
  // You stayed with the step: focus goes to what it did.
  await expect(main(page).locator('.clear-result')).toBeFocused()
  expect(deletes.map(pathOf)).toEqual(['/api/pages/done'])
  expect(deletes[0]!.postDataJSON()).toEqual({ held_shown: 0 })

  // The step has closed: the pointer may rest over the list, which then holds.
  await leaveList(page)
  await expect(listed(page, 'Closed Done')).toHaveCount(0)
  for (const title of ['Closed Pinned', 'Closed Held', 'Open Page']) await expect(listed(page, title).first()).toBeVisible()
  expect((await socket(svc, 'GET', '/pages/done')).status).toBe(404)
  for (const id of ['kept-pin', 'kept-held', 'open']) expect((await socket(svc, 'GET', `/pages/${id}`)).status).toBe(200)
})

test('clear_closed_reports_page_refused_after_new_answer', async ({ page }) => {
  await closedPage('first-closed', 'First Closed')
  await closedPage('second-closed', 'Second Closed')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Second Closed', 'First Closed'])
  const deletes = watchDeletes(page)

  await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
  const step = page.getByRole('alertdialog', { name: 'Clear closed pages?' })
  const doomed = step.getByRole('list', { name: /will be deleted/ }).getByRole('listitem')
  await expect(doomed).toHaveText(['Second Closed', 'First Closed'])

  // The message lands after the step shows; the tab's re-read is held, so
  // the step still lists the page when you confirm.
  let held = 0
  let open!: () => void
  const gate = new Promise<void>((resolve) => (open = resolve))
  await page.route(`${svc.origin}/api/pages`, async (route) => {
    held += 1
    await gate
    await route.continue()
  })
  expect((await agentMessage('first-closed', 1, 'Arrived late')).status).toBe(200)
  await expect.poll(() => held).toBeGreaterThan(0)
  await expect(doomed).toHaveText(['Second Closed', 'First Closed'])

  const refused = page.waitForResponse((r) => r.request().method() === 'DELETE' && r.url().endsWith('/api/pages/first-closed'))
  await step.getByRole('button', { name: 'Delete Pages' }).click()
  const reply = await refused
  expect(reply.status()).toBe(409)
  expect(((await reply.json()) as { code: string }).code).toBe('answers_pending')
  await expect(main(page).getByText('Deleted 1 page.')).toBeVisible()
  await expect(main(page).getByText(`First Closed: not deleted (${NOT_REACHED})`)).toBeVisible()
  expect(deletes.map(pathOf)).toEqual(['/api/pages/second-closed', '/api/pages/first-closed'])
  for (const r of deletes) expect(r.postDataJSON()).toEqual({ held_shown: 0 })

  open()
  // The step has closed: the pointer may rest over the list, which then holds.
  await leaveList(page)
  await expect(listed(page, 'Second Closed')).toHaveCount(0)
  await expect(listed(page, 'First Closed').first()).toBeVisible()
  expect((await socket(svc, 'GET', '/pages/first-closed')).status).toBe(200)
  // Refused, and not tried again with a new count.
  await page.waitForTimeout(500)
  expect(deletes).toHaveLength(2)
})

test('list_holds_order_while_pointer_inside', async ({ page }) => {
  await publish(svc, 'ra', 'checks', 'Row A')
  await publish(svc, 'rb', 'checks', 'Row B')
  await publish(svc, 'rc', 'checks', 'Row C')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Row C', 'Row B', 'Row A'])
  await expect(changesLine(page)).toBeHidden()
  const topBefore = (await allRows(page).first().boundingBox())?.y

  await allRows(page).nth(1).hover()
  await publish(svc, 'rd', 'checks', 'Row D')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(allTitles(page)).toHaveText(['Row C', 'Row B', 'Row A'])
  // The count line had its space kept: nothing moved when it showed.
  expect((await allRows(page).first().boundingBox())?.y).toBe(topBefore)

  await leaveList(page)
  await expect(allTitles(page)).toHaveText(['Row D', 'Row C', 'Row B', 'Row A'])
  await expect(changesLine(page)).toBeHidden()

  // Show Now applies them with the pointer still inside; focus, on Show Now, goes to the list.
  // A question page lands in Waiting on You and All Pages: still one change.
  await allRows(page).nth(1).hover()
  await publish(svc, 're', 'options', 'Row E', OPTIONS)
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(allTitles(page)).toHaveText(['Row D', 'Row C', 'Row B', 'Row A'])
  await heldList(page).getByRole('button', { name: 'Show Now' }).click()
  await expect(allTitles(page)).toHaveText(['Row E', 'Row D', 'Row C', 'Row B', 'Row A'])
  await expect(main(page).getByRole('region', { name: 'Waiting on You' }).locator('.row-title')).toHaveText(['Row E'])
  await expect(changesLine(page)).toBeHidden()
  await expect(heldList(page)).toBeFocused()
  // Still held: the next change waits again.
  await allRows(page).nth(1).hover()
  await publish(svc, 'rf', 'checks', 'Row F')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(allTitles(page)).toHaveText(['Row E', 'Row D', 'Row C', 'Row B', 'Row A'])
})

test('own_pin_and_search_apply_while_held', async ({ page }) => {
  await publish(svc, 'apple', 'checks', 'Apple Report')
  await publish(svc, 'berry', 'checks', 'Berry Report')
  await publish(svc, 'cherry', 'checks', 'Cherry Report')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Cherry Report', 'Berry Report', 'Apple Report'])

  await allRows(page).nth(1).hover()
  await publish(svc, 'delta', 'checks', 'Delta Notes')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(allTitles(page)).toHaveText(['Cherry Report', 'Berry Report', 'Apple Report'])

  // Your own pin applies everything waiting, and focus stays on the row's control.
  await rowButton(page, 'Pin Apple Report').click()
  await expect(allTitles(page)).toHaveText(['Apple Report', 'Delta Notes', 'Cherry Report', 'Berry Report'])
  await expect(rowButton(page, 'Pin Apple Report')).toBeFocused()
  await expect(rowButton(page, 'Pin Apple Report')).toHaveAttribute('aria-pressed', 'true')
  await expect(changesLine(page)).toBeHidden()

  // Search applies at once, the pointer still on the list.
  await allRows(page).first().hover()
  await search(page).focus()
  await search(page).pressSequentially('notes')
  await expect(allTitles(page)).toHaveText(['Delta Notes'])

  // Leaving with the pointer releases a waiting change and leaves focus in the search box.
  await allRows(page).first().hover()
  await publish(svc, 'echo', 'checks', 'Echo Notes')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(allTitles(page)).toHaveText(['Delta Notes'])
  await leaveList(page)
  await expect(allTitles(page)).toHaveText(['Echo Notes', 'Delta Notes'])
  await expect(search(page)).toBeFocused()
})

test('deleted_row_greys_in_place_while_held', async ({ page }) => {
  await publish(svc, 'ga', 'checks', 'Grey A')
  await publish(svc, 'gb', 'checks', 'Grey B')
  await publish(svc, 'gc', 'checks', 'Grey C')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Grey C', 'Grey B', 'Grey A'])

  await allRows(page).first().hover()
  expect((await cli(svc, 'delete', 'gb', '--session', SESSION)).code).toBe(0)
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(allTitles(page)).toHaveText(['Grey C', 'Grey B', 'Grey A'])
  const gone = allRows(page).nth(1)
  await expect(gone).toHaveClass(/\bgone\b/)
  await expect(gone).toHaveAttribute('inert', '')

  // Not clickable: a click on its title goes nowhere.
  const box = await gone.locator('.row-title').boundingBox()
  expect(box).not.toBeNull()
  await page.mouse.click(box!.x + 5, box!.y + box!.height / 2)
  await page.waitForTimeout(300)
  expect(page.url()).toBe(`${svc.origin}/`)
  await expect(allTitles(page)).toHaveText(['Grey C', 'Grey B', 'Grey A'])

  await leaveList(page)
  await expect(allTitles(page)).toHaveText(['Grey C', 'Grey A'])
  await expect(changesLine(page)).toBeHidden()
})

test('deleted_row_keeps_keyboard_focus_while_held', async ({ page }) => {
  await publish(svc, 'ka', 'checks', 'Key A')
  await publish(svc, 'kb', 'checks', 'Key B')
  await publish(svc, 'kc', 'checks', 'Key C')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])
  await leaveList(page)
  const pins: Request[] = []
  page.on('request', (r) => {
    if (r.method() === 'PUT') pins.push(r)
  })

  // Keyboard only: focus on the second row's Pin, the pointer outside.
  await rowButton(page, 'Pin Key B').focus()
  expect((await cli(svc, 'delete', 'kb', '--session', SESSION)).code).toBe(0)
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  const gone = allRows(page).nth(1)
  await expect(gone).toHaveClass(/\bgone\b/)
  for (const role of ['link', 'pin', 'delete']) {
    await expect(gone.locator(`[data-role="${role}"]`)).toHaveAttribute('aria-disabled', 'true')
    await expect(allRows(page).nth(0).locator(`[data-role="${role}"]`)).not.toHaveAttribute('aria-disabled')
  }
  await expect(gone).not.toHaveAttribute('aria-disabled')
  // Focus stays where it was, so the hold and the rows stay too.
  await page.waitForTimeout(300)
  expect(await page.evaluate(() => document.activeElement?.getAttribute('aria-label'))).toBe('Pin Key B')
  await expect(allTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])

  // Its controls do nothing.
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(pins).toHaveLength(0)
  expect(page.url()).toBe(`${svc.origin}/`)

  // Moving on (past its Delete) makes it inert; focus is on the next row and the hold goes on.
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await expect(gone).toHaveAttribute('inert', '')
  expect(await page.evaluate(() => document.activeElement?.closest('.row')?.textContent ?? '')).toContain('Key A')
  await expect(allTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])
})

test('clear_closed_list_holds_and_keeps_changed_pages', async ({ page }) => {
  await closedPage('cc-a', 'Clear A')
  await closedPage('cc-b', 'Clear B')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Clear B', 'Clear A'])
  const deletes = watchDeletes(page)

  await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
  const step = page.getByRole('alertdialog', { name: 'Clear closed pages?' })
  const doomed = step.getByRole('list', { name: /will be deleted/ }).getByRole('listitem')
  await expect(doomed).toHaveText(['Clear B', 'Clear A'])

  // An agent reopens one listed page, then closes a new one: the step's
  // list stays as it was when it opened.
  await publish(svc, 'cc-a', 'options', 'Clear A', OPTIONS)
  await closedPage('cc-c', 'Clear C')
  await leaveList(page)
  await expect(listed(page, 'Clear C')).toBeVisible()
  await expect(doomed).toHaveText(['Clear B', 'Clear A'])

  await step.getByRole('button', { name: 'Delete Pages' }).click()
  await expect(main(page).getByText('Deleted 1 page.')).toBeVisible()
  await expect(main(page).getByText('Clear A: not deleted (it changed after this step opened)')).toBeVisible()
  expect(deletes.map(pathOf)).toEqual(['/api/pages/cc-b'])
  expect((await socket(svc, 'GET', '/pages/cc-a')).status).toBe(200)
  expect((await socket(svc, 'GET', '/pages/cc-c')).status).toBe(200)
})

test('listing_ignores_sessions_that_own_no_listed_page', async ({ page }) => {
  await publish(svc, 'own', 'checks', 'Owned Page')
  // The listing is read at start and again once the event stream opens: let
  // both land before counting, or the second is counted as a new read.
  let reads = 0
  let streamOpen = false
  let readAfterOpen = false
  const sentAfterOpen = new Set<Request>()
  const isListing = (r: Request) => r.method() === 'GET' && new URL(r.url()).pathname === '/api/pages'
  page.on('response', (r) => {
    if (new URL(r.url()).pathname === '/api/events' && r.ok()) streamOpen = true
  })
  page.on('request', (r) => {
    if (!isListing(r)) return
    reads += 1
    if (streamOpen) sentAfterOpen.add(r)
  })
  page.on('requestfinished', (r) => {
    if (sentAfterOpen.has(r)) readAfterOpen = true
  })
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Owned Page'])
  await expect.poll(() => readAfterOpen).toBe(true)
  reads = 0

  await hook(svc, 'e2e-stranger', 'start')
  await hook(svc, 'e2e-stranger', 'prompt')
  await page.waitForTimeout(500)
  expect(reads).toBe(0)

  await hook(svc, SESSION, 'prompt')
  await expect.poll(() => reads).toBeGreaterThan(0)
  await expect(allRows(page).first().locator('.row-agent').getByRole('img')).toHaveAccessibleName('Agent working')
})

test('clear_closed_result_leaves_focus_you_moved', async ({ page }) => {
  await closedPage('slow-one', 'Slow One')
  await closedPage('slow-two', 'Slow Two')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Slow Two', 'Slow One'])

  // The deletes wait until you have moved on to the search box.
  let open!: () => void
  const gate = new Promise<void>((resolve) => (open = resolve))
  let sent = 0
  await page.route('**/api/pages/slow-*', async (route) => {
    if (route.request().method() !== 'DELETE') return route.fallback()
    sent += 1
    await gate
    await route.continue()
  })
  await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
  await page.getByRole('alertdialog', { name: 'Clear closed pages?' }).getByRole('button', { name: 'Delete Pages' }).click()
  await expect.poll(() => sent).toBe(1)
  await search(page).focus()
  open()
  await expect(main(page).getByText('Deleted 2 pages.')).toBeVisible()
  await expect(search(page)).toBeFocused()
})

test('stale_own_pin_never_releases_hold_later', async ({ page, context }) => {
  await publish(svc, 'sa', 'checks', 'Stale A')
  await publish(svc, 'sb', 'checks', 'Stale B')
  await publish(svc, 'sc', 'checks', 'Stale C')
  await pair(page, svc)
  const other = await context.newPage()
  await other.goto(`${svc.origin}/`)
  await expect(allTitles(page)).toHaveText(['Stale C', 'Stale B', 'Stale A'])

  // This tab's reads wait while another tab undoes the pin made here.
  let open!: () => void
  let gate = new Promise<void>((resolve) => (open = resolve))
  let held = 0
  await page.route(`${svc.origin}/api/pages`, async (route) => {
    held += 1
    await gate
    await route.continue()
  })
  await allRows(page).nth(1).hover()
  await rowButton(page, 'Pin Stale A').click()
  await expect.poll(() => held).toBeGreaterThan(0)
  await pin(other, 'sa', false)
  open()
  // The listing never showed the pin: the hold stays, the row in place.
  await expect(rowButton(page, 'Pin Stale A')).toHaveAttribute('aria-pressed', 'false')
  await expect(allTitles(page)).toHaveText(['Stale C', 'Stale B', 'Stale A'])

  // The hold ends (focus, on Pin, leaves too); a later hold must not be released by that old pin.
  await search(page).focus()
  await leaveList(page)
  await expect(allTitles(page)).toHaveText(['Stale C', 'Stale B', 'Stale A'])
  await allRows(page).nth(1).hover()
  await publish(svc, 'sd', 'checks', 'Stale D')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await pin(other, 'sa', true)
  await expect(heldList(page).getByText('2 changes waiting', { exact: true })).toBeVisible()
  await expect(allTitles(page)).toHaveText(['Stale C', 'Stale B', 'Stale A'])
  await expect(allRows(page).nth(2).getByRole('button', { name: 'Pin Stale A', exact: true })).toHaveAttribute('aria-pressed', 'true')
})

// Open a row's session (add-open-in-claude): an icon button before Pin.

/** Two desktop sessions and the line the opener gets for each. */
const DESK_A = { session: 'e2e-desk-a', ref: 'local_e2e-a', line: 'open location "claude://claude.ai/epitaxy/local_e2e-a"' }
const DESK_B = { session: 'e2e-desk-b', ref: 'local_e2e-b', line: 'open location "claude://claude.ai/epitaxy/local_e2e-b"' }

const reports = (desk: typeof DESK_A) => hook(svc, desk.session, 'start', undefined, undefined, desk.ref)

test('row_opens_the_session', async ({ page }) => {
  await reports(DESK_A)
  await reports(DESK_B)
  await publish(svc, 'ask', 'options', 'Asks You', OPTIONS, undefined, DESK_A.session)
  await publish(svc, 'plain', 'checks', 'Plain Checks', {}, undefined, DESK_B.session)
  await pair(page, svc)
  const open = rowButton(page, 'Open in Claude: Plain Checks')
  await expect(open).toBeVisible()

  // Its tooltip is the label, and resting on it opens no page card.
  await open.hover()
  const tip = allSection(page).locator('.tip')
  await expect(tip).toHaveText('Open in Claude')
  expect(await unclipped(tip)).toBe(true)
  await page.waitForTimeout(800)
  await expect(page.getByRole('dialog')).toHaveCount(0)

  await open.click()
  await expect.poll(() => opened(svc)).toEqual([DESK_B.line])
  await expect(open).toBeFocused()

  // The row in Waiting on You opens its own session.
  const waiting = main(page).getByRole('region', { name: 'Waiting on You' })
  await waiting.getByRole('button', { name: 'Open in Claude: Asks You', exact: true }).click()
  await expect.poll(() => opened(svc)).toEqual([DESK_B.line, DESK_A.line])
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(main(page).getByRole('alert')).toHaveCount(0)
  expect(page.url()).toBe(`${svc.origin}/`)
})

test('rows_keep_columns_without_a_link', async ({ page }) => {
  await reports(DESK_A)
  await publish(svc, 'desk', 'checks', 'From the Desktop', {}, undefined, DESK_A.session)
  await publish(svc, 'term', 'checks', 'From a Terminal')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['From a Terminal', 'From the Desktop'])

  const lefts = await allRows(page).evaluateAll((rows) =>
    rows.map((r) => [...r.querySelectorAll('[role="cell"], [data-role="pin"], [data-role="delete"]')].map((c) => c.getBoundingClientRect().left)),
  )
  expect(lefts[0]).toHaveLength(11)
  expect(lefts[1]).toEqual(lefts[0])

  // The empty place holds nothing: from the title, Tab goes to Pin.
  const terminal = allRows(page).nth(0)
  await expect(terminal.locator('.row-open')).toBeEmpty()
  await expect(allRows(page).nth(1).locator('.row-open').getByRole('button')).toHaveCount(1)
  await terminal.locator('.row-title').focus()
  await page.keyboard.press('Tab')
  await expect(rowButton(page, 'Pin From a Terminal')).toBeFocused()
})

test('row_says_when_opening_fails', async ({ page }) => {
  await reports(DESK_A)
  await publish(svc, 'desk', 'checks', 'From the Desktop', {}, undefined, DESK_A.session)
  await pair(page, svc)
  const open = rowButton(page, 'Open in Claude: From the Desktop')
  const problem = allRows(page).getByRole('alert')

  failOpening(svc, true)
  await open.click()
  await expect(problem).toHaveText('Not opened (open_failed)')
  await expect(open).toBeFocused()

  // Pin shares the line: pressing it clears the message.
  await rowButton(page, 'Pin From the Desktop').click()
  await expect(problem).toHaveCount(0)
})

test('taken_over_row_keeps_focus_on_its_open_button', async ({ page }) => {
  await reports(DESK_A)
  await publish(svc, 'desk', 'checks', 'Changes Hands', {}, undefined, DESK_A.session)
  await pair(page, svc)
  const open = allRows(page).nth(0).locator('[data-role="open"]')
  await open.focus()
  await publish(svc, 'desk', 'checks', 'Changes Hands', {}, undefined, 'e2e-terminal')
  await expect(open).toHaveAttribute('aria-disabled', 'true')
  await expect(open).toBeFocused()
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(opened(svc)).toEqual([])

  await page.keyboard.press('Tab')
  await expect(rowButton(page, 'Pin Changes Hands')).toBeFocused()
  await expect(open).toHaveCount(0)
})

test('deleted_row_keeps_focus_on_its_open_button', async ({ page }) => {
  // Each page is its session's only one, so the listing drops the session with it.
  await reports(DESK_A)
  await hook(svc, DESK_B.session, 'start')
  await publish(svc, 'late', 'checks', 'Late Page', {}, undefined, DESK_B.session)
  await publish(svc, 'only', 'checks', 'Only Page', {}, undefined, DESK_A.session)
  await publish(svc, 'other', 'checks', 'Other Page')
  await pair(page, svc)
  await expect(allTitles(page)).toHaveText(['Other Page', 'Only Page', 'Late Page'])
  await leaveList(page)

  const open = allRows(page).nth(1).locator('[data-role="open"]')
  await open.focus()
  expect((await cli(svc, 'delete', 'only', '--session', DESK_A.session)).code).toBe(0)
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(open).toHaveAttribute('aria-disabled', 'true')
  await expect(open).toBeFocused()
  // Its owner's other cells stay as last seen too.
  await expect(allRows(page).nth(1).locator('.row-agent .agent-dot')).toHaveCount(1)

  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(opened(svc)).toEqual([])
  await expect(main(page).getByRole('alert')).toHaveCount(0)

  // The same for a session whose first id arrives while the list is held: no release ever saw it.
  await rowButton(page, 'Pin Late Page').focus()
  const late = allRows(page).nth(2).locator('[data-role="open"]')
  await expect(late).toHaveCount(0)
  await reports(DESK_B)
  await late.focus()
  expect((await cli(svc, 'delete', 'late', '--session', DESK_B.session)).code).toBe(0)
  await expect(heldList(page).getByText('2 changes waiting', { exact: true })).toBeVisible()
  await expect(late).toHaveAttribute('aria-disabled', 'true')
  await expect(late).toBeFocused()
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(opened(svc)).toEqual([])
})

test('rewriting_page_is_tagged_and_not_waiting', async ({ page }) => {
  // Its session can be opened, so every button shows beside the tag.
  await hook(svc, SESSION, 'start', undefined, undefined, 'local_e2e-rewriting')
  const title = 'Pick a Database for Everything the Office Keeps, This Year and in All the Years After It'
  await publish(svc, 'other', 'options', 'Other Question', OPTIONS)
  await publish(svc, 'redo', 'options', title, OPTIONS)
  await closedPage('shut', 'Shut Question')
  await pair(page, svc)
  await mark(page)
  const waitingTitles = main(page).getByRole('region', { name: 'Waiting on You' }).locator('.row-title')
  const count = (n: number) => page.getByRole('link', { name: `Waiting on You (${n})` })
  const row = allRows(page).filter({ has: page.getByRole('link', { name: title, exact: true }) })
  await leaveList(page)
  await expect(waitingTitles).toHaveText([title, 'Other Question'])
  await expect(count(2)).toBeVisible()
  await expect(row.locator('.row-state')).toHaveText('Waiting')

  await patchState(svc, 'redo', { rewriting: true, status: 'Starting over.' })
  await expect(waitingTitles).toHaveText(['Other Question'])
  await expect(count(1)).toBeVisible()
  await expect(row.locator('.row-state')).toHaveText('Rewriting')
  await expect(row).not.toHaveClass(/\bwaiting\b/)

  // It isn't closed, so it is under Open, and under neither Waiting nor Closed.
  for (const [label, titles] of [
    ['Open', [title, 'Other Question']],
    ['Waiting', ['Other Question']],
    ['Closed', ['Shut Question']],
    ['All', [title, 'Shut Question', 'Other Question']],
  ] as const) {
    await filter(page).selectOption({ label })
    await expect(allTitles(page), label).toHaveText([...titles])
  }

  // The page card, and the finder's result and pane.
  await row.locator('.row-age').hover()
  const card = page.getByRole('dialog', { name: `${title}: details`, exact: true })
  await expect(card.locator('.card-facts .tag')).toHaveText('Rewriting')
  await leaveList(page)
  await expect(card).toHaveCount(0)
  await page.keyboard.press('ControlOrMeta+K')
  const finder = page.getByRole('dialog', { name: 'Find a page' })
  await page.keyboard.type('Pick a')
  const found = finder.getByRole('option', { name: /Pick a Database/ })
  await expect(found.locator('.finder-state')).toHaveText('Rewriting')
  await expect(finder.locator('.finder-pane .card-facts .tag')).toHaveText('Rewriting')

  /** What the tag in `box`, a row, card or result, lies over or sticks out of. */
  const over = (box: Locator) =>
    box.evaluate((el) => {
      const tag = el.querySelector('.tag.rewriting')!.getBoundingClientRect()
      const around = el.getBoundingClientRect()
      const others = [...el.querySelectorAll('.icon, .dot, button, [class$="-title"], [class$="-owner"], [class$="-age"]')]
      return [
        ...(tag.left < around.left || tag.right > around.right ? ['the edge'] : []),
        ...others
          .filter((o) => {
            const r = o.getBoundingClientRect()
            return r.width > 0 && r.left < tag.right && r.right > tag.left && r.top < tag.bottom && r.bottom > tag.top
          })
          .map((o) => o.getAttribute('class')),
      ]
    })
  expect(await over(found), 'in the finder').toEqual([])
  await page.keyboard.press('Escape')

  // The tag fits its place at every width, in both layouts.
  for (const layout of ['List', 'Cards'] as const) {
    await main(page).getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name: layout, exact: true }).click()
    const box = layout === 'List' ? row : allSection(page).locator('.page-tile', { has: page.getByRole('link', { name: title, exact: true }) })
    for (const width of [1920, 1280, 1000, 768, 767, 375, 320]) {
      await page.setViewportSize({ width, height: 900 })
      await expect(box.locator('.row-state, .tile-state')).toHaveText('Rewriting')
      expect(await over(box), `${layout} at ${width}`).toEqual([])
    }
  }
  expect(await stillMarked(page), 'never reloaded').toBe(true)
})

test('list_follows_a_type_change', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await publish(svc, 'other', 'options', 'Other Question', OPTIONS)
  await pair(page, svc)
  await mark(page)
  await leaveList(page)
  const waitingTitles = main(page).getByRole('region', { name: 'Waiting on You' }).locator('.row-title')
  const row = allRows(page).filter({ has: page.getByRole('link', { name: 'Pick a Database', exact: true }) })
  const icon = (name: string) => row.locator('.row-type').getByRole('img', { name, exact: true })
  await expect(icon('Options page')).toBeVisible()
  await expect(waitingTitles).toHaveText(['Other Question', 'Pick a Database'])

  // Another kind of question still waits on you.
  await publish(svc, 'pick', 'plan', 'Pick a Database', { sections: [{ heading: 'Steps', body: 'Move over.' }], ...OPTIONS })
  await expect(icon('Plan page')).toBeVisible()
  await expect(row.locator('.row-type').getByRole('img')).toHaveCount(1)
  await expect(waitingTitles).toHaveText(['Pick a Database', 'Other Question'])
  await expect(row.locator('.row-state')).toHaveText('Waiting')
  // A report asks nothing.
  await publish(svc, 'pick', 'report', 'Pick a Database', { format: 'markdown', body: 'Postgres it is.' })
  await expect(icon('Report page')).toBeVisible()
  await expect(waitingTitles).toHaveText(['Other Question'])
  await expect(row).not.toContainText('Waiting')
  // Its tile and its card say the same.
  await main(page).getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name: 'Cards', exact: true }).click()
  const tile = allSection(page).locator('.page-tile', { has: page.getByRole('link', { name: 'Pick a Database', exact: true }) })
  await expect(tile.getByRole('img', { name: 'Report page', exact: true })).toBeVisible()
  await publish(svc, 'pick', 'decisions', 'Pick a Database', { asks: [{ id: 'db', name: 'Database', change: 'Use Postgres.', reason: 'We know it.', ifRejected: 'MySQL stays.' }] })
  await expect(tile.getByRole('img', { name: 'Decisions page', exact: true })).toBeVisible()
  expect(await stillMarked(page), 'never reloaded').toBe(true)
})
