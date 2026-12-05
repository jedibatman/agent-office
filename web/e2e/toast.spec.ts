import { type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, hook, pair, publish, startService, stopService } from './harness'

let svc: Service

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

const toastRegion = (page: Page) => page.getByRole('status', { name: 'Notifications' })
const toasts = (page: Page) => toastRegion(page).locator('.toast')
const toastFor = (page: Page, title: string) => toasts(page).filter({ hasText: title })
const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const messageBox = (page: Page) => page.getByRole('textbox', { name: 'Message', exact: true })
const nav = (page: Page) => page.locator('nav.nav')

test('toast_appears_when_page_starts_waiting_without_moving_focus', async ({ page }) => {
  await publish(svc, 'a', 'checks', 'Page A')
  await pair(page, svc, '/pages/a')
  await expect(heading(page)).toHaveText('Page A')
  await expect(nav(page)).toContainText('Waiting on You (0)')
  const box = messageBox(page)
  await box.click()
  await page.keyboard.type('Half a thought')
  await expect(toasts(page)).toHaveCount(0)

  await publish(svc, 'b', 'options', 'Question B', OPTIONS)
  const toast = toastFor(page, 'Question B')
  await expect(toast).toBeVisible()
  await expect(toast).toContainText('Waiting on you')
  await expect(toastRegion(page)).toHaveAttribute('aria-live', 'polite')
  // Nothing moved: focus is still in the box, the text is whole, the URL is the same.
  await expect(box).toBeFocused()
  await expect(box).toHaveValue('Half a thought')
  await expect(page).toHaveURL(`${svc.origin}/pages/a`)
  await page.keyboard.type('.')
  await expect(box).toHaveValue('Half a thought.')

  // At the bottom right, clear of the header.
  const head = await page.locator('header.top').boundingBox()
  const at = await toast.boundingBox()
  const { width, height } = page.viewportSize() ?? { width: 0, height: 0 }
  if (!head || !at) throw new Error('no box')
  expect(at.y).toBeGreaterThanOrEqual(head.y + head.height)
  expect(at.y + at.height).toBeGreaterThan(height - 40)
  expect(at.y + at.height).toBeLessThanOrEqual(height)
  expect(at.x + at.width).toBeGreaterThan(width - 40)
  expect(at.x).toBeGreaterThan(width / 2)

  // A second one, dismissed, goes; the first stays. The new one stacks
  // above, so the toast under the pointer doesn't move.
  await toast.hover()
  const held = await toast.boundingBox()
  await publish(svc, 'c', 'options', 'Question C', OPTIONS)
  await expect(toasts(page)).toHaveCount(2)
  expect(await toast.boundingBox()).toEqual(held)
  const newer = await toastFor(page, 'Question C').boundingBox()
  if (!newer || !held) throw new Error('no box')
  expect(newer.y + newer.height).toBeLessThanOrEqual(held.y)
  await toastFor(page, 'Question C').getByRole('button', { name: 'Dismiss Question C' }).click()
  await expect(toasts(page)).toHaveCount(1)
  await expect(toastFor(page, 'Question B')).toBeVisible()

  // Open goes to the page, whose toast then goes.
  await toast.getByRole('link', { name: 'Open Question B' }).click()
  await expect(page).toHaveURL(`${svc.origin}/pages/b`)
  await expect(heading(page)).toHaveText('Question B')
  await expect(toasts(page)).toHaveCount(0)
})

test('no_toast_for_open_page_or_pages_waiting_at_load', async ({ page }) => {
  await publish(svc, 'c', 'options', 'Question C', OPTIONS)
  await publish(svc, 'd', 'options', 'Question D', OPTIONS)
  // Answer D as the person, so it isn't waiting when the tab loads.
  await pair(page, svc, '/settings')
  const status = await page.evaluate(async () => {
    const res = await fetch('/api/pages/d/answers', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      body: JSON.stringify({ kind: 'answer', version: 1, client_id: 'e2e-toast-d', data: { answers: { db: 'pg' } } }),
    })
    return res.status
  })
  expect(status).toBe(200)

  // A fresh load: C is already waiting, D isn't. The browser clock stands
  // still from here, so a wrong toast can't time out before the last check.
  await page.clock.install()
  await page.goto(`${svc.origin}/pages/d`)
  await expect(heading(page)).toHaveText('Question D')
  await page.clock.pauseAt(Date.now() + 10)
  await expect(nav(page)).toContainText('Waiting on You (1)')

  // D, the page this tab shows, is published again and starts waiting.
  await publish(svc, 'd', 'options', 'Question D', OPTIONS)
  await expect(nav(page)).toContainText('Waiting on You (2)')

  // Another page starting to wait does toast, alone.
  await publish(svc, 'e', 'options', 'Question E', OPTIONS)
  await expect(nav(page)).toContainText('Waiting on You (3)')
  await expect(toastFor(page, 'Question E')).toBeVisible()
  await expect(toasts(page)).toHaveCount(1)
  await expect(toastRegion(page)).not.toContainText('Question C')
  await expect(toastRegion(page)).not.toContainText('Question D')
})
