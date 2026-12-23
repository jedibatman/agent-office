import { type Page, type Route, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  cli,
  fixture,
  holdStore,
  pair,
  publish,
  publishFixture,
  socket,
  startService,
  stopService,
} from './harness'

let svc: Service

test.beforeEach(async () => {
  // The stale-count round holds the store with a test hook.
  svc = await startService({ hooks: true })
})

test.afterEach(async () => {
  await stopService(svc)
})

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

const CANT_UNDO = "This can't be undone."
const ONE_HELD = "1 answer, message or comment hasn't reached the session yet. It'll be discarded."
const HELD_LINE = "reached the session yet"
const SHARED_ROWS = 'Other sessions write rows on this page.'
const DELIVERING = 'An answer is being delivered. Try again in a moment.'
const GONE = 'This page was deleted, or never existed.'

const main = (page: Page) => page.getByRole('main')
const radio = (page: Page, name: string) => page.getByRole('radio', { name, exact: true })
const headerDelete = (page: Page) => page.locator('.page-head').getByRole('button', { name: 'Delete', exact: true })
const confirmStep = (page: Page) => page.getByRole('alertdialog', { name: 'Delete this page?' })
const confirmDelete = (page: Page) => confirmStep(page).getByRole('button', { name: 'Delete', exact: true })
const listed = (page: Page, title: string) => main(page).getByRole('link', { name: title, exact: true })
const stored = (page: Page, id: string) => page.evaluate((key) => localStorage.getItem(key), `ao:staged:${id}`)

let made = 0

/** An agent-made message on `id`, sent over the socket: Held until taken. */
function agentMessage(id: string, version: number, text: string) {
  return socket(svc, 'POST', '/answers', {
    page: id,
    version,
    kind: 'message',
    client_id: `e2e-${Date.now()}-${made++}`,
    data: { text },
  })
}

/** Deletes `id` as `SESSION`'s agent would. */
async function agentDelete(id: string): Promise<void> {
  const out = await cli(svc, 'delete', id, '--session', SESSION)
  expect(out.code).toBe(0)
}

/** Marks the document, so a later check can tell it was never reloaded. */
async function mark(page: Page): Promise<void> {
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })
}

const stillMarked = (page: Page) => page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark === 1)

test('delete_page_from_header_with_confirm', async ({ page, context }) => {
  await publish(svc, 'doomed', 'options', 'Doomed Page', OPTIONS)
  await publish(svc, 'kept', 'options', 'Kept Page', OPTIONS)
  expect((await agentMessage('doomed', 1, 'Before the delete')).status).toBe(200)
  await pair(page, svc, '/pages/doomed')
  await radio(page, 'MySQL').check()
  await expect.poll(() => stored(page, 'doomed')).not.toBeNull()

  const other = await context.newPage()
  await other.goto(`${svc.origin}/`)
  await expect(listed(other, 'Doomed Page').first()).toBeVisible()

  await headerDelete(page).click()
  await expect(confirmStep(page).getByRole('button', { name: 'Cancel', exact: true })).toBeFocused()
  await expect(confirmStep(page)).toContainText(CANT_UNDO)
  await expect(confirmStep(page)).toContainText(ONE_HELD)
  await expect(confirmStep(page)).not.toContainText(SHARED_ROWS)

  const sent = page.waitForRequest((r) => r.method() === 'DELETE' && r.url().endsWith('/api/pages/doomed'))
  await confirmDelete(page).click()
  expect((await sent).postDataJSON()).toEqual({ held_shown: 1 })
  await expect(page).toHaveURL(`${svc.origin}/`)
  await expect(page.getByRole('heading', { name: 'All Pages' })).toBeVisible()
  await expect(listed(page, 'Kept Page').first()).toBeVisible()
  await expect(listed(page, 'Doomed Page')).toHaveCount(0)
  await expect(listed(other, 'Doomed Page')).toHaveCount(0)
  expect(await stored(page, 'doomed')).toBeNull()
  expect((await socket(svc, 'GET', '/pages/doomed')).status).toBe(404)
})

test('deleted_page_is_gone_from_the_list_you_land_on', async ({ page }) => {
  // Enough rows that the pointer, left where the confirm button was, rests on one and holds the list.
  await publish(svc, 'doomed', 'checks', 'Doomed Page')
  for (let i = 0; i < 12; i++) await publish(svc, `kept-${i}`, 'checks', `Kept ${i}`)
  await pair(page, svc, '/pages/doomed')
  await headerDelete(page).click()
  await expect(confirmStep(page)).toContainText(CANT_UNDO)

  // The list opens before any listing read from after the delete has come back.
  let letReads = () => {}
  const mayRead = new Promise<void>((resolve) => (letReads = resolve))
  await page.route('**/api/pages', async (route) => {
    await mayRead
    await route.continue()
  })
  await confirmDelete(page).click()
  await expect(page).toHaveURL(`${svc.origin}/`)
  await expect(listed(page, 'Kept 0')).toBeVisible()
  await expect(page.locator('.held-list:hover')).toHaveCount(1)
  await expect(listed(page, 'Doomed Page')).toHaveCount(0)

  // The late read, told by the new title it brings, puts no row back and counts none as waiting.
  await publish(svc, 'kept-11', 'checks', 'Kept 11 Renamed')
  letReads()
  await expect(listed(page, 'Kept 11 Renamed')).toBeVisible()
  await expect(listed(page, 'Doomed Page')).toHaveCount(0)
  await expect(page.locator('.held-line')).toHaveText('')

  // The list still holds for everything else, and a page published again under the id is listed.
  await publish(svc, 'doomed', 'checks', 'Doomed Again')
  await expect(page.locator('.held-line')).toContainText('1 change waiting')
  await expect(listed(page, 'Doomed Again')).toHaveCount(0)
  await page.mouse.move(2, 2)
  await expect(listed(page, 'Doomed Again')).toBeVisible()
})

test('delete_confirm_refreshes_when_new_answer_arrives', async ({ page }) => {
  // Round 1: a message arrives while the confirm step is open.
  await publish(svc, 'round-one', 'options', 'Round One', OPTIONS)
  await pair(page, svc, '/pages/round-one')
  await headerDelete(page).click()
  await expect(confirmStep(page)).toContainText(CANT_UNDO)
  await expect(confirmStep(page)).not.toContainText(HELD_LINE)
  expect((await agentMessage('round-one', 1, 'Arrived late')).status).toBe(200)
  await expect(confirmStep(page)).toContainText(ONE_HELD)
  await confirmStep(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(confirmStep(page)).toHaveCount(0)

  // Round 2: the message is stored after you confirmed but before the delete
  // ran. The store runs calls in order, so the delete carries the old count.
  await publish(svc, 'round-two', 'options', 'Round Two', OPTIONS)
  await page.goto(`${svc.origin}/pages/round-two`)
  await headerDelete(page).click()
  await expect(confirmStep(page)).toContainText(CANT_UNDO)
  await expect(confirmStep(page)).not.toContainText(HELD_LINE)

  await holdStore(svc, 3_000)
  const message = agentMessage('round-two', 1, 'Racing the delete')
  await page.waitForTimeout(300)
  const refused = page.waitForResponse((r) => r.request().method() === 'DELETE' && r.url().endsWith('/api/pages/round-two'))
  await confirmDelete(page).click()
  const reply = await refused
  expect(reply.status()).toBe(409)
  expect(((await reply.json()) as { code: string }).code).toBe('answers_pending')
  expect((await message).status).toBe(200)

  // Read again: the confirm step stays open with the new count, and the page is still there.
  await expect(confirmStep(page)).toContainText(ONE_HELD)
  await expect(confirmDelete(page)).toBeEnabled()
  await expect(page).toHaveURL(`${svc.origin}/pages/round-two`)
  expect((await socket(svc, 'GET', '/pages/round-two')).status).toBe(200)
})

test('delete_work_page_confirm_names_shared_rows', async ({ page }) => {
  await publishFixture(svc, 'shared-work', fixture('work'), 'Shared Work')
  await publish(svc, 'plain', 'options', 'Plain Page', OPTIONS)
  await pair(page, svc, '/pages/plain')
  await headerDelete(page).click()
  await expect(confirmStep(page)).toContainText(CANT_UNDO)
  await expect(confirmStep(page)).not.toContainText(SHARED_ROWS)
  await confirmStep(page).getByRole('button', { name: 'Cancel' }).click()

  await page.goto(`${svc.origin}/pages/shared-work`)
  await headerDelete(page).click()
  await expect(confirmStep(page)).toContainText(CANT_UNDO)
  await expect(confirmStep(page)).toContainText(SHARED_ROWS)
  // The owner needs no force: the confirm step is the warning.
  await confirmDelete(page).click()
  await expect(page).toHaveURL(`${svc.origin}/`)
  await expect(listed(page, 'Plain Page').first()).toBeVisible()
  // The pointer may rest on the list, which then greys the row in place: no live row is left.
  await expect(main(page).locator('.row:not(.gone)').filter({ hasText: 'Shared Work' })).toHaveCount(0)
})

test('delete_disabled_while_answer_claimed', async ({ page }) => {
  await publish(svc, 'claimed', 'options', 'Claimed Page', OPTIONS)
  expect((await agentMessage('claimed', 1, 'On its way')).status).toBe(200)
  const claim = await socket(svc, 'POST', '/answers/claim', { session: SESSION, max: 10 })
  expect(claim.status).toBe(200)
  const items = (claim.body as { answers: { id: string; token: string }[] }).answers.map(({ id, token }) => ({ id, token }))
  expect(items).toHaveLength(1)

  await pair(page, svc, '/pages/claimed')
  const row = main(page).getByRole('region', { name: 'Answers and Messages' }).getByRole('listitem')
  await expect(row).toContainText('Delivering')
  await headerDelete(page).click()
  await expect(confirmStep(page)).toContainText(DELIVERING)
  await expect(confirmDelete(page)).toBeDisabled()

  // Delivered: the page shows it taken, and Delete comes back.
  expect((await socket(svc, 'POST', '/answers/ack', { items })).status).toBe(200)
  await expect(row).toContainText('Taken')
  await expect(confirmStep(page)).not.toContainText(DELIVERING)
  await expect(confirmStep(page)).not.toContainText(HELD_LINE)
  await expect(confirmDelete(page)).toBeEnabled()
  await confirmDelete(page).click()
  await expect(page).toHaveURL(`${svc.origin}/`)
})

test('open_tab_shows_deleted_notice', async ({ page, context }) => {
  await publish(svc, 'watched', 'options', 'Watched Page', OPTIONS)
  await pair(page, svc, '/pages/watched')
  await radio(page, 'MySQL').check()
  await expect.poll(() => stored(page, 'watched')).not.toBeNull()
  const list = await context.newPage()
  await list.goto(`${svc.origin}/`)
  await expect(listed(list, 'Watched Page').first()).toBeVisible()
  await mark(page)
  await mark(list)
  // Focus on the answer you were choosing.
  await radio(page, 'MySQL').focus()

  await agentDelete('watched')
  await expect(main(page).getByText(GONE)).toBeVisible()
  // The app moved neither the route nor focus: the focused control went with the page.
  await expect(page).toHaveURL(`${svc.origin}/pages/watched`)
  expect(await page.evaluate(() => document.activeElement === null || document.activeElement === document.body)).toBe(true)
  await expect(page.getByRole('heading', { name: 'Watched Page' })).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toHaveCount(0)
  expect(await stored(page, 'watched')).toBeNull()
  await expect(listed(list, 'Watched Page')).toHaveCount(0)
  expect(await stillMarked(page)).toBe(true)
  expect(await stillMarked(list)).toBe(true)

  await main(page).getByRole('link', { name: 'Back to pages' }).click()
  await expect(page).toHaveURL(`${svc.origin}/`)
  await expect(page.getByRole('heading', { name: 'All Pages' })).toBeVisible()
})

test('open_tab_does_not_carry_staged_work_onto_recreated_page', async ({ page }) => {
  await publish(svc, 'again', 'options', 'Again Page', OPTIONS)
  await pair(page, svc, '/pages/again')
  await radio(page, 'MySQL').check()
  await expect.poll(() => stored(page, 'again')).not.toBeNull()
  await mark(page)
  // A confirm step left open on the old page stays, and says the page was replaced.
  await headerDelete(page).click()
  await expect(confirmStep(page)).toBeVisible()

  // The tab's re-read is held until the page is back, so it never sees the
  // 404: the delete and the republish land within one read.
  const held: Route[] = []
  const reads = `${svc.origin}/api/pages/again`
  await page.route(reads, (route) => void held.push(route))
  await agentDelete('again')
  await expect.poll(() => held.length).toBeGreaterThan(0)
  // Version numbering continues from the deleted page.
  expect(await publish(svc, 'again', 'options', 'Again Page', OPTIONS)).toBe(2)
  for (const route of held) await route.continue()
  await page.unroute(reads)
  await expect(page.getByRole('heading', { name: 'Again Page' })).toBeVisible()
  await expect(radio(page, 'MySQL')).not.toBeChecked()
  await expect(radio(page, 'Postgres')).not.toBeChecked()
  await expect(confirmStep(page)).toContainText('This page was replaced')
  await expect(confirmStep(page).getByRole('button')).toHaveText(['Close'])
  const kept = await stored(page, 'again')
  if (kept !== null) expect((JSON.parse(kept) as { values: Record<string, string> }).values).toEqual({})
  expect(await stillMarked(page)).toBe(true)
})

test('unsent_submit_for_deleted_page_is_dropped', async ({ page }) => {
  await publish(svc, 'unsent', 'options', 'Unsent Page', OPTIONS)
  await pair(page, svc, '/pages/unsent')
  const posts: number[] = []
  page.on('response', (r) => {
    if (r.request().method() === 'POST' && r.url().endsWith('/api/pages/unsent/answers')) posts.push(r.status())
  })
  const answers = '**/api/pages/*/answers'
  await page.route(answers, (route) => route.abort())
  await radio(page, 'MySQL').check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(main(page).getByText('Not sent yet')).toBeVisible()

  // Nothing reached the store, so the agent's delete goes through.
  await agentDelete('unsent')
  await expect(main(page).getByText(GONE)).toBeVisible()

  const retried = page.waitForResponse((r) => r.url().endsWith('/api/pages/unsent/answers'), { timeout: 15_000 })
  await page.unroute(answers)
  expect((await retried).status()).toBe(404)
  // Settled: no further try.
  await page.waitForTimeout(2_500)
  expect(posts).toEqual([404])
  await expect(main(page).getByText(GONE)).toBeVisible()
  expect(await stored(page, 'unsent')).toBeNull()
})

test('staged_work_from_deleted_page_is_dropped_on_recreated_page', async ({ page, context }) => {
  await publish(svc, 'left', 'options', 'Left Page', OPTIONS)
  await pair(page, svc, '/')
  // Staged in a tab that is then closed: nothing there sees the delete.
  const closing = await context.newPage()
  await closing.goto(`${svc.origin}/pages/left`)
  await radio(closing, 'MySQL').check()
  await expect.poll(() => stored(closing, 'left')).not.toBeNull()
  await closing.close()
  const old = JSON.parse((await stored(page, 'left')) ?? 'null') as { created: number; values: Record<string, string> }
  expect(old.values).toEqual({ 'q:db': 'my' })

  await agentDelete('left')
  await publish(svc, 'left', 'options', 'Left Page', OPTIONS)
  const created = ((await socket(svc, 'GET', '/pages/left')).body as { created_ms: number }).created_ms
  expect(created).not.toBe(old.created)

  await page.goto(`${svc.origin}/pages/left`)
  await expect(page.getByRole('heading', { name: 'Left Page' })).toBeVisible()
  await expect(radio(page, 'MySQL')).not.toBeChecked()
  // Your next pick replaces the old record.
  await radio(page, 'Postgres').check()
  await expect
    .poll(async () => JSON.parse((await stored(page, 'left')) ?? 'null') as unknown)
    .toMatchObject({ version: 2, created, values: { 'q:db': 'pg' } })
})
