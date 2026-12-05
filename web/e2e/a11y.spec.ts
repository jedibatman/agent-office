import AxeBuilder from '@axe-core/playwright'
import { type Browser, type Locator, type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, fixture, hook, pair, patchState, pin, publish, publishFixture, startService, stopService } from './harness'

// Axe over the main screens, in light and in dark, and a keyboard walk
// through a row's actions and the finder. Axe injects its own script, so
// the axe test's contexts bypass the CSP; the CSP itself is checked
// exactly in live.spec.ts (`csp_header_is_exact_on_the_shell`).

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

const main = (page: Page) => page.getByRole('main')
const allSection = (page: Page) => main(page).getByRole('region', { name: 'All Pages' })
const toastFor = (page: Page, title: string) => page.getByRole('status', { name: 'Notifications' }).locator('.toast', { hasText: title })
const finderBox = (page: Page) => page.getByRole('combobox', { name: 'Find a page' })

/** Rules the list screens must pass too, though axe rates them below serious. */
const LIST_RULES = ['page-has-heading-one']

/**
 * Runs axe on what `page` shows and fails on any serious or critical
 * finding, or any finding of a rule in `rules`, naming each one.
 */
async function check(page: Page, screen: string, rules: string[] = []): Promise<void> {
  // Let opening animations (a dialog's fade-in) finish first: mid-fade, axe reads faint colours.
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a.effect?.getComputedTiming().endTime !== Infinity)
        .map((a) => a.finished.catch(() => undefined)),
    ),
  )
  const { violations } = await new AxeBuilder({ page }).analyze()
  const found = violations
    .filter((v) => v.impact === 'serious' || v.impact === 'critical' || rules.includes(v.id))
    .flatMap((v) => v.nodes.map((n) => `${v.id} (${v.impact}): ${n.target.join(' ')}`))
  expect(found, `axe findings on ${screen}`).toEqual([])
}

/** A paired tab in its own context, bypassing the CSP for axe, in `scheme`. */
async function openTab(browser: Browser, scheme: 'light' | 'dark'): Promise<Page> {
  const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
  const page = await context.newPage()
  await pair(page, svc, '/')
  return page
}

test('a11y_no_serious_violations_light_and_dark', async ({ browser }) => {
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  await publish(svc, 'checks', 'checks', 'Build Checks')
  await publish(svc, 'shut', 'options', 'Old Question', OPTIONS)
  await patchState(svc, 'shut', { closed: true })
  await publish(svc, 'kept', 'checks', 'Kept Checks')

  for (const scheme of ['light', 'dark'] as const) {
    const page = await openTab(browser, scheme)
    await pin(page, 'kept', true)
    const at = (screen: string) => `${screen} (${scheme})`

    // The list with rows: waiting, closed and pinned.
    for (const t of ['Pick A Database', 'Build Checks', 'Old Question', 'Kept Checks']) {
      await expect(allSection(page).getByRole('link', { name: t, exact: true })).toBeVisible()
    }
    await expect(allSection(page).getByRole('button', { name: 'Pin Kept Checks', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await check(page, at('the page list'), LIST_RULES)

    // A toast, held by the pointer while axe reads it.
    const title = `Question ${scheme}`
    await publish(svc, `toast-${scheme}`, 'options', title, OPTIONS)
    const toast = toastFor(page, title)
    await expect(toast).toBeVisible()
    await toast.hover()
    await check(page, at('a toast'), LIST_RULES)
    await toast.getByRole('button', { name: `Dismiss ${title}` }).click()
    await page.mouse.move(5, 5)

    // The Clear Closed confirm step.
    await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
    const clear = main(page).getByRole('alertdialog', { name: 'Clear closed pages?' })
    await expect(clear).toBeVisible()
    await check(page, at('the Clear Closed confirm step'), LIST_RULES)
    await clear.getByRole('button', { name: 'Cancel' }).click()
    await expect(clear).toHaveCount(0)

    // A row's delete confirm step.
    await allSection(page).getByRole('button', { name: 'Delete Build Checks', exact: true }).click()
    const confirm = main(page).getByRole('alertdialog', { name: 'Delete this page?' })
    await expect(confirm).toBeVisible()
    await check(page, at('the delete confirm step'), LIST_RULES)
    await confirm.getByRole('button', { name: 'Cancel' }).click()
    await expect(confirm).toHaveCount(0)

    // The finder, open.
    await page.keyboard.press('ControlOrMeta+K')
    await expect(finderBox(page)).toBeFocused()
    await check(page, at('the finder'), LIST_RULES)
    await page.keyboard.press('Escape')
    await expect(finderBox(page)).toBeHidden()

    // The Waiting on You view.
    await page.goto(`${svc.origin}/waiting`)
    await expect(main(page).getByRole('link', { name: 'Pick A Database', exact: true })).toBeVisible()
    await check(page, at('the Waiting on You view'), LIST_RULES)

    // An options page.
    await page.goto(`${svc.origin}/pages/opts`)
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Pick A Database')
    await check(page, at('an options page'))

    await page.context().close()
  }
})

/** 'ok' when the focused element shows a focus mark (`:focus-visible` with an outline drawn), else what it is. */
function focusMark(page: Page): Promise<string> {
  return page.evaluate(() => {
    const el = document.activeElement
    if (!(el instanceof HTMLElement) || el === document.body) return 'nothing focused'
    const style = getComputedStyle(el)
    const shown = el.matches(':focus-visible') && style.outlineStyle !== 'none' && parseFloat(style.outlineWidth) > 0
    return shown ? 'ok' : `no focus mark on ${el.outerHTML.slice(0, 120)}`
  })
}

/** Presses Tab until `target` has focus, checking every control on the way shows a focus mark. */
async function tabTo(page: Page, target: Locator, max = 30): Promise<void> {
  for (let i = 0; i < max; i++) {
    await page.keyboard.press('Tab')
    expect(await focusMark(page)).toBe('ok')
    if (await target.evaluate((el) => el === document.activeElement)) return
  }
  throw new Error(`never reached ${String(target)} in ${max} presses of Tab`)
}

test('row_actions_and_finder_work_from_keyboard', async ({ page }) => {
  await publish(svc, 'first', 'checks', 'First Checks')
  await publish(svc, 'second', 'checks', 'Second Checks')
  await publish(svc, 'shut', 'options', 'Old Question', OPTIONS)
  await patchState(svc, 'shut', { closed: true })
  await pair(page, svc, '/')
  const rows = allSection(page).locator('.row')
  await expect(rows).toHaveCount(3)
  const row = rows.filter({ hasText: 'First Checks' })

  // Clear Closed's confirm step: reached with Tab and Enter, its buttons reachable, Escape closes it.
  const clearButton = main(page).getByRole('button', { name: 'Clear Closed Pages' })
  await tabTo(page, clearButton)
  await page.keyboard.press('Enter')
  const clear = main(page).getByRole('alertdialog', { name: 'Clear closed pages?' })
  await expect(clear.getByRole('button', { name: 'Cancel' })).toBeFocused()
  await tabTo(page, clear.getByRole('button', { name: 'Cancel' }))
  await tabTo(page, clear.getByRole('button', { name: 'Delete Pages' }))
  await page.keyboard.press('Escape')
  await expect(clear).toHaveCount(0)
  await expect(clearButton).toBeFocused()

  // Tab to the row's Pin and press Enter: the page is pinned, focus stays on the button.
  const pinButton = row.getByRole('button', { name: 'Pin First Checks', exact: true })
  await tabTo(page, pinButton)
  await expect(pinButton).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.press('Enter')
  await expect(pinButton).toHaveAttribute('aria-pressed', 'true')
  await expect(pinButton).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // Tab to its Delete and press Enter: the confirm step opens with focus; Escape closes it, focus back on Delete.
  const del = row.getByRole('button', { name: 'Delete First Checks', exact: true })
  await tabTo(page, del)
  await page.keyboard.press('Enter')
  const confirm = main(page).getByRole('alertdialog', { name: 'Delete this page?' })
  await expect(confirm.getByRole('button', { name: 'Cancel' })).toBeFocused()
  // Its buttons are reachable from the keyboard too.
  await tabTo(page, confirm.getByRole('button', { name: 'Cancel' }))
  await tabTo(page, confirm.getByRole('button', { name: 'Delete', exact: true }))
  await page.keyboard.press('Escape')
  await expect(confirm).toHaveCount(0)
  await expect(del).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(page).toHaveURL(`${svc.origin}/`)

  // The finder: Escape returns focus where it was.
  await page.keyboard.press('ControlOrMeta+K')
  await expect(finderBox(page)).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(finderBox(page)).toBeHidden()
  await expect(del).toBeFocused()

  // Choose with the arrows and Enter.
  await page.keyboard.press('ControlOrMeta+K')
  await expect(finderBox(page)).toBeFocused()
  await page.keyboard.type('Checks')
  const highlighted = page.locator('.finder-row[aria-selected="true"]')
  await expect(highlighted).toHaveCount(1)
  const firstPick = await highlighted.locator('.finder-title').textContent()
  await page.keyboard.press('ArrowDown')
  await expect(highlighted.locator('.finder-title')).not.toHaveText(firstPick ?? '')
  const picked = (await highlighted.locator('.finder-title').textContent()) ?? ''
  await page.keyboard.press('Enter')
  await expect(finderBox(page)).toBeHidden()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(picked)
})
