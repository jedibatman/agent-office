import { type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, fixture, hook, pair, patchState, publish, publishFixture, startService, stopService } from './harness'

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

const finder = (page: Page) => page.getByRole('dialog', { name: 'Find a page' })
const box = (page: Page) => finder(page).getByRole('combobox', { name: 'Find a page' })
const results = (page: Page) => finder(page).getByRole('listbox', { name: 'Pages' })
const options = (page: Page) => results(page).getByRole('option')
/** The results' titles, in order. */
const titles = (page: Page) => results(page).locator('.finder-title')
const highlighted = (page: Page) => results(page).getByRole('option', { selected: true })

/** The highlighted option's title, after checking the box points at that option. */
async function highlightedTitle(page: Page): Promise<string> {
  const option = highlighted(page)
  await expect(option).toHaveCount(1)
  const id = await option.getAttribute('id')
  await expect(box(page)).toHaveAttribute('aria-activedescendant', id ?? '')
  return (await option.locator('.finder-title').textContent()) ?? ''
}

test('finder_opens_page_from_keyboard', async ({ page }) => {
  // A waiting page, made first, still lists first; then by last change.
  await publish(svc, 'plan-ask', 'options', 'Plan Question', OPTIONS)
  await publish(svc, 'plan-two', 'checks', 'Plan Two')
  await publish(svc, 'plan-three', 'checks', 'Plan Three')
  await publish(svc, 'other', 'checks', 'Something Else')
  await pair(page, svc)
  await expect(page.getByRole('main').getByRole('link', { name: 'Something Else', exact: true })).toBeVisible()

  // Shift or Alt with the key doesn't open it; Command-K does, and Escape closes it.
  await page.keyboard.press('Control+Shift+K')
  await page.keyboard.press('Control+Alt+K')
  await expect(finder(page)).toBeHidden()
  await page.keyboard.press('Meta+K')
  await expect(finder(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(finder(page)).toBeHidden()
  // The key's own default is prevented on every platform, not only where it edits text.
  const prevented = await page.evaluate(() => {
    const e = new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, cancelable: true })
    document.body.dispatchEvent(e)
    return e.defaultPrevented
  })
  expect(prevented).toBe(true)
  await expect(finder(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(finder(page)).toBeHidden()

  await page.keyboard.press('Control+K')
  await expect(finder(page)).toBeVisible()
  await expect(box(page)).toBeFocused()
  await expect(box(page)).toHaveAttribute('placeholder', 'Find a page')
  await expect(finder(page).getByRole('status')).toHaveText('')
  await expect(finder(page)).toContainText('Up and Down to move, Enter to open, Esc to close')
  // Every page at first, waiting first, each with its owner's label and age.
  await expect(titles(page)).toHaveText(['Plan Question', 'Something Else', 'Plan Three', 'Plan Two'])
  await expect(options(page).first()).toContainText('alpha')
  await expect(options(page).first()).toContainText('just now')
  expect(await highlightedTitle(page)).toBe('Plan Question')

  await page.keyboard.type('plan')
  await expect(titles(page)).toHaveText(['Plan Question', 'Plan Three', 'Plan Two'])
  expect(await highlightedTitle(page)).toBe('Plan Question')
  // Pressing the keys again while it is open changes nothing: not the box's
  // text (the key's own editing default would delete to the line's end).
  await box(page).evaluate((el: HTMLInputElement) => el.setSelectionRange(0, 0))
  await page.keyboard.press('Control+K')
  await expect(box(page)).toBeFocused()
  await expect(box(page)).toHaveValue('plan')
  await page.keyboard.press('End')
  await page.keyboard.press('ArrowDown')
  expect(await highlightedTitle(page)).toBe('Plan Three')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  // The last row stays highlighted at the end; Up goes back.
  expect(await highlightedTitle(page)).toBe('Plan Two')
  await page.keyboard.press('ArrowUp')
  expect(await highlightedTitle(page)).toBe('Plan Three')

  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(`${svc.origin}/pages/plan-three`)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Plan Three')
  await expect(finder(page)).toBeHidden()

  // No match says so.
  await page.keyboard.press('Control+K')
  await expect(box(page)).toHaveValue('')
  await page.keyboard.type('zebra')
  await expect(options(page)).toHaveCount(0)
  await expect(finder(page).getByRole('status')).toHaveText('No pages match.')

  // Selecting the box's text by dragging out onto the backdrop keeps the finder open.
  const at = await box(page).boundingBox()
  if (!at) throw new Error('no box')
  await page.mouse.move(at.x + at.width - 5, at.y + at.height / 2)
  await page.mouse.down()
  await page.mouse.move(5, 5, { steps: 5 })
  await page.mouse.up()
  await expect(finder(page)).toBeVisible()
  await expect(box(page)).toHaveValue('zebra')
  // A click on the backdrop itself closes it.
  await page.mouse.click(5, 5)
  await expect(finder(page)).toBeHidden()
})

test('finder_escape_returns_focus', async ({ page }) => {
  const draft = fixture('draft')
  await publishFixture(svc, 'draft', draft)
  await pair(page, svc, '/pages/draft')
  const text = page.getByRole('textbox', { name: 'Text of Lower Trace Sampling on Lab-02' })
  await page.locator('section.draft').first().getByRole('button', { name: 'Edit Text' }).click()
  await text.click()
  await page.keyboard.type('My words.')
  const before = await text.inputValue()

  await page.keyboard.press('Control+K')
  await expect(finder(page)).toBeVisible()
  await expect(box(page)).toBeFocused()
  await page.keyboard.type('trace')
  await page.keyboard.press('Escape')

  await expect(finder(page)).toBeHidden()
  await expect(text).toBeFocused()
  await expect(text).toHaveValue(before)
  await expect(page).toHaveURL(`${svc.origin}/pages/draft`)
})

test('finder_keeps_highlight_when_list_changes', async ({ page }) => {
  await publish(svc, 'fa', 'checks', 'Find A')
  await publish(svc, 'fb', 'checks', 'Find B')
  await publish(svc, 'fc', 'checks', 'Find C')
  await pair(page, svc)
  const nav = page.locator('nav.nav')
  await expect(nav).toContainText('Waiting on You (0)')

  await page.keyboard.press('Control+K')
  await expect(titles(page)).toHaveText(['Find C', 'Find B', 'Find A'])
  await page.keyboard.press('ArrowDown')
  expect(await highlightedTitle(page)).toBe('Find B')

  // The pointer rests on the results while a waiting page arrives that sorts first.
  await options(page).nth(2).hover()
  const topBefore = (await options(page).first().boundingBox())?.y
  await publish(svc, 'fw', 'options', 'Find Waiting', OPTIONS)
  // The header reads the same listing: once it shows the page, the finder has it too.
  await expect(nav).toContainText('Waiting on You (1)')
  await expect(titles(page)).toHaveText(['Find C', 'Find B', 'Find A'])
  expect((await options(page).first().boundingBox())?.y).toBe(topBefore)
  expect(await highlightedTitle(page)).toBe('Find B')

  // Once the pointer leaves the results the new order shows, the highlight still on the same page.
  await box(page).hover()
  await expect(titles(page)).toHaveText(['Find Waiting', 'Find C', 'Find B', 'Find A'])
  expect(await highlightedTitle(page)).toBe('Find B')

  // The highlighted page going away moves the highlight to the first row.
  const status = await page.evaluate(async () => {
    const res = await fetch('/api/pages/fb', {
      method: 'DELETE',
      credentials: 'same-origin',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      body: JSON.stringify({ held_shown: 0 }),
    })
    return res.status
  })
  expect(status).toBe(200)
  await expect(titles(page)).toHaveText(['Find Waiting', 'Find C', 'Find A'])
  expect(await highlightedTitle(page)).toBe('Find Waiting')
})

test('finder_row_shows_type_icon_and_closed_pill', async ({ page }) => {
  await publish(svc, 'shut', 'options', 'Shut Question', OPTIONS)
  await patchState(svc, 'shut', { closed: true })
  await pair(page, svc)
  await expect(page.getByRole('main').getByRole('link', { name: 'Shut Question', exact: true })).toBeVisible()
  await page.keyboard.press('Control+K')
  const option = options(page).filter({ hasText: 'Shut Question' })
  await expect(option).toContainText('Closed')
  await expect(option.getByRole('img', { name: 'Options page' })).toHaveCount(1)
})
