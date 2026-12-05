import { type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, hook, pair, publish, startService, stopService } from './harness'

// The Cards layout: the Layout switch, the card grid, its previews, hold and motion.

let svc: Service

test.use({ viewport: { width: 1280, height: 600 } })

test.beforeEach(async () => {
  svc = await startService()
  await hook(svc, SESSION, 'session_start')
})

test.afterEach(async () => {
  await stopService(svc)
})

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

const main = (page: Page) => page.getByRole('main')
const heldList = (page: Page) => main(page).locator('.held-list')
const layoutGroup = (page: Page) => main(page).getByRole('group', { name: 'Layout', exact: true })
const layoutButton = (page: Page, name: 'List' | 'Cards') => layoutGroup(page).getByRole('button', { name, exact: true })
const scrollY = (page: Page) => page.evaluate(() => window.scrollY)
const query = (page: Page) => Object.fromEntries(new URL(page.url()).searchParams)
const waitingLink = (page: Page) => page.getByRole('navigation').getByRole('link', { name: /^Waiting on You/ })

/** Twenty waiting pages: enough that both views scroll. */
async function publishMany(): Promise<void> {
  for (let i = 1; i <= 20; i += 1) {
    await publish(svc, `p${i}`, 'options', `Page ${String(i).padStart(2, '0')}`, OPTIONS)
  }
}

/** The Layout group shows `which` pressed, and the held list is drawn in it. */
async function expectLayout(page: Page, which: 'list' | 'cards'): Promise<void> {
  await expect(layoutButton(page, 'List')).toHaveAttribute('aria-pressed', which === 'list' ? 'true' : 'false')
  await expect(layoutButton(page, 'Cards')).toHaveAttribute('aria-pressed', which === 'cards' ? 'true' : 'false')
  await expect(heldList(page)).toHaveAttribute('data-layout', which)
}

/** Each layout button shows a tooltip repeating its name. */
async function expectTooltips(page: Page): Promise<void> {
  const tips = layoutGroup(page).locator('.tip')
  for (const name of ['List', 'Cards'] as const) {
    await layoutButton(page, name).hover()
    await expect(tips).toHaveText([name])
  }
  await page.mouse.move(5, 5)
  await expect(tips).toHaveCount(0)
}

/** Scrolls a little, keeping the switch on screen, and returns where the view sits. */
async function scrollALittle(page: Page): Promise<number> {
  await page.evaluate(() => window.scrollTo(0, 40))
  await expect.poll(() => scrollY(page)).toBe(40)
  return scrollY(page)
}

test('layout_switch_shows_cards_and_is_remembered', async ({ page, context }) => {
  await publishMany()
  const kept = { q: 'Page', show: 'open', sort: 'title' }
  await pair(page, svc, '/?q=Page&show=open&sort=title')
  await expectLayout(page, 'list')
  await expectTooltips(page)

  // Pressing Cards: the grid, focus stays on Cards, no scroll, the query kept.
  const y = await scrollALittle(page)
  await layoutButton(page, 'Cards').click()
  await expectLayout(page, 'cards')
  await expect(layoutButton(page, 'Cards')).toBeFocused()
  expect(await scrollY(page)).toBe(y)
  expect(query(page)).toEqual(kept)
  expect(await page.evaluate(() => localStorage.getItem('ao-layout'))).toBe('cards')

  // Pressing the pressed one does nothing.
  await layoutButton(page, 'Cards').click()
  await expectLayout(page, 'cards')
  expect(await scrollY(page)).toBe(y)

  // Remembered across a reload.
  await page.reload()
  await expectLayout(page, 'cards')
  expect(query(page)).toEqual(kept)

  // And in a new tab of the same browser.
  const other = await context.newPage()
  await other.goto(`${svc.origin}/?q=Page&show=open&sort=title`)
  await expectLayout(other, 'cards')
  expect(query(other)).toEqual(kept)

  // Waiting on You shares the choice and has its own switch.
  await waitingLink(page).click()
  await expect(page).toHaveURL(`${svc.origin}/waiting`)
  await expectLayout(page, 'cards')
  await expectTooltips(page)

  // Switching there, from the keyboard: focus stays, no scroll.
  const wy = await scrollALittle(page)
  await layoutButton(page, 'List').focus()
  await page.keyboard.press('Space')
  await expectLayout(page, 'list')
  await expect(layoutButton(page, 'List')).toBeFocused()
  expect(await scrollY(page)).toBe(wy)
  await layoutButton(page, 'Cards').click()
  await expectLayout(page, 'cards')
  await expect(layoutButton(page, 'Cards')).toBeFocused()
  expect(await scrollY(page)).toBe(wy)
  await layoutButton(page, 'List').click()
  await expectLayout(page, 'list')

  // The other tab picks the change up on its next load, not live.
  await expectLayout(other, 'cards')
  await other.reload()
  await expectLayout(other, 'list')
  expect(query(other)).toEqual(kept)
})

test('layout_defaults_to_list_on_first_visit', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  expect(await page.evaluate(() => localStorage.getItem('ao-layout'))).toBeNull()
  await expectLayout(page, 'list')
  await expect(main(page).getByRole('table').first()).toBeVisible()

  await waitingLink(page).click()
  await expectLayout(page, 'list')
  await expect(main(page).getByRole('table')).toBeVisible()
  expect(await page.evaluate(() => localStorage.getItem('ao-layout'))).toBeNull()
})
