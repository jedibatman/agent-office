import { mkdirSync, readFileSync, readdirSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import AxeBuilder from '@axe-core/playwright'
import { type Browser, type Locator, type Page, expect, test } from '@playwright/test'
import {
  FAKE_CLAUDE,
  FAKE_OSASCRIPT,
  SESSION,
  type Service,
  addAsset,
  cli,
  commentControl,
  fixture,
  hook,
  opened,
  pair,
  patchState,
  pin,
  pngBytes,
  publish,
  publishFixture,
  reply,
  selectInReport,
  socket,
  startService,
  stopService,
  watchForScript,
} from './harness'

// Axe over the main screens, in light and in dark, and keyboard walks
// through a row's actions and the finder, and through the card grid.
// Axe injects its own script, so the axe test's contexts bypass the CSP;
// the CSP itself is checked exactly in live.spec.ts
// (`csp_header_is_exact_on_the_shell`). The
// service runs the fake `claude`, for the Stop confirm, and the fake Mac
// dialog: nothing real shows or starts.

let svc: Service

test.beforeEach(async () => {
  svc = await startService({
    hooks: true,
    env: (tmp) => {
      mkdirSync(join(tmp, 'fake'), { recursive: true })
      return {
        AGENT_OFFICE_OSASCRIPT: FAKE_OSASCRIPT,
        AO_DIALOG_LOG: join(tmp, 'dialog.log'),
        AO_DIALOG_MODE: join(tmp, 'dialog.mode'),
        AGENT_OFFICE_RESUME_PROGRAM: FAKE_CLAUDE,
        AO_FAKE_DIR: join(tmp, 'fake'),
        AGENT_OFFICE_RUN_QUIET_MS: '300',
        AGENT_OFFICE_RUN_SETTLE_MS: '100',
        AGENT_OFFICE_RUN_GAP_MS: '2000',
        AGENT_OFFICE_RUN_CAP_MS: '120000',
        AGENT_OFFICE_RUN_GRACE_MS: '1000',
        AGENT_OFFICE_RUN_RENEW_MS: '1000',
        CLAUDE_PROJECT_DIR: '',
      }
    },
  })
  await hook(svc, SESSION, 'start')
})

test.afterEach(async () => {
  // A fake run the test started and that is still going: end its group.
  for (const pgid of fakeGroups()) {
    try {
      process.kill(-pgid, 'SIGKILL')
    } catch {
      // Already gone.
    }
  }
  await stopService(svc)
})

/** The process groups the fake `claude` recorded. */
function fakeGroups(): number[] {
  const dir = join(svc.tmp, 'fake')
  let names: string[] = []
  try {
    names = readdirSync(dir).filter((n) => n.endsWith('.pgids'))
  } catch {
    return []
  }
  return names.flatMap((n) =>
    readFileSync(join(dir, n), 'utf8')
      .split('\n')
      .map((l) => Number(l.trim()))
      .filter((pid) => Number.isInteger(pid) && pid > 1),
  )
}

/**
 * Makes `SESSION` a session the runner may reopen (hook-recorded folder,
 * config dir and PATH, an empty `sessions` folder, a transcript older than
 * the quiet time), turns the setting on, and publishes `run-page` asking
 * for unattended reopen. Its runs ignore SIGTERM, so a run stays open for
 * the whole test.
 */
async function hookedSession(): Promise<void> {
  const project = join(svc.tmp, 'proj')
  const config = join(svc.tmp, 'config')
  mkdirSync(project, { recursive: true })
  mkdirSync(join(config, 'projects/p'), { recursive: true })
  mkdirSync(join(config, 'sessions'), { recursive: true })
  const transcript = join(config, `projects/p/${SESSION}.jsonl`)
  writeFileSync(transcript, '{}\n')
  const old = new Date(Date.now() - 60_000)
  utimesSync(transcript, old, old)
  const hooked = await socket(svc, 'POST', '/signals', {
    session: SESSION,
    folder: project,
    records_dir: config,
    signal: 'stop_idle',
    path: '/usr/bin:/bin',
  })
  expect(hooked.status).toBe(204)
  expect((await socket(svc, 'POST', '/test-hooks/set-unattended', { on: true })).status).toBe(200)
  const published = await socket(svc, 'POST', '/pages', {
    id: 'run-page',
    page_type: 'checks',
    title: 'Run Page',
    data: {},
    unattended_requested: true,
    session: SESSION,
    folder: project,
    records_dir: config,
  })
  expect(published.status).toBe(200)
  writeFileSync(join(svc.tmp, 'fake/mode'), 'stubborn 120')
}

/** Sends a message to `run-page` from the paired `page`, which starts its run. */
async function startRun(page: Page): Promise<void> {
  const sent = await page.evaluate(async () => {
    const res = await fetch('/api/pages/run-page/answers', {
      method: 'POST',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify({ version: 1, kind: 'message', client_id: 'e2e-a11y-run', data: { text: 'Do the thing' } }),
    })
    return res.status
  })
  expect(sent).toBe(200)
}

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

const main = (page: Page) => page.getByRole('main')
const allSection = (page: Page) => main(page).getByRole('region', { name: 'All Pages' })
const toastFor = (page: Page, title: string) => page.getByRole('status', { name: 'Notifications' }).locator('.toast', { hasText: title })
const finderBox = (page: Page) => page.getByRole('combobox', { name: 'Find a page' })
const finderPane = (page: Page) => page.getByRole('dialog', { name: 'Find a page' }).getByRole('region', { name: 'Preview' })
const card = (page: Page, name: string) => page.getByRole('dialog', { name: `${name}: details`, exact: true })
const row = (page: Page, name: string) =>
  allSection(page).locator('.row').filter({ has: page.getByRole('link', { name, exact: true }) })
const tile = (page: Page, name: string) =>
  allSection(page).locator('.page-tile').filter({ has: page.getByRole('link', { name, exact: true }) })
const layoutButton = (page: Page, name: 'List' | 'Cards') =>
  main(page).getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name, exact: true })

/** Rules the list screens must pass too, though axe rates them below serious. */
const LIST_RULES = ['page-has-heading-one']

/**
 * Runs axe on what `page` shows and fails on any serious or critical
 * finding, or any finding of a rule in `rules`, naming each one.
 */
async function check(page: Page, screen: string, rules: string[] = []): Promise<void> {
  // Code colours first: the highlighter settled and no code view waiting for colour.
  await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', /^(ready|failed)$/, { timeout: 15_000 })
  await expect(page.locator('[data-ao-colour="pending"]')).toHaveCount(0, { timeout: 15_000 })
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

/** Runs axe as `check` does and fails on any finding at all, of any impact. */
async function clean(page: Page, screen: string): Promise<void> {
  await check(page, screen)
  const { violations } = await new AxeBuilder({ page }).analyze()
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`), screen).toEqual([])
}

/**
 * A paired tab in its own context, bypassing the CSP for axe, in `scheme`.
 * Its listings are held until `listed` is called, so the list's skeleton
 * shows until then; `hold` holds the next ones again.
 */
async function openTab(
  browser: Browser,
  scheme: 'light' | 'dark',
): Promise<{ page: Page; listed: () => void; hold: () => void }> {
  const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
  const page = await context.newPage()
  let open!: () => void
  let gate!: Promise<void>
  const hold = () => {
    gate = new Promise<void>((resolve) => (open = resolve))
  }
  hold()
  await page.route(`${svc.origin}/api/pages`, async (route) => {
    if (route.request().method() === 'GET') await gate
    await route.continue()
  })
  await pair(page, svc, '/')
  return { page, listed: () => open(), hold }
}

test('a11y_no_serious_violations_light_and_dark', async ({ browser }) => {
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  await publish(svc, 'checks', 'checks', 'Build Checks')
  await publish(svc, 'shut', 'options', 'Old Question', OPTIONS)
  await patchState(svc, 'shut', { closed: true })
  await publish(svc, 'kept', 'checks', 'Kept Checks')
  await publish(svc, 'locked', 'options', 'Answered Question', OPTIONS)

  await hookedSession()
  test.setTimeout(120_000)

  for (const scheme of ['light', 'dark'] as const) {
    const { page, listed, hold } = await openTab(browser, scheme)
    expect(await page.evaluate(() => matchMedia('(prefers-color-scheme: dark)').matches)).toBe(scheme === 'dark')
    const at = (screen: string) => `${screen} (${scheme})`

    // The list's loading skeleton, while the first listing is held.
    await expect(main(page).locator('.list-skeleton .skeleton-row')).toHaveCount(6)
    await check(page, at('the list skeleton'), LIST_RULES)
    listed()
    // The run behind the Stop confirm, started early so it is open by then.
    if (scheme === 'light') await startRun(page)
    await pin(page, 'kept', true)

    // The list with rows: waiting, closed and pinned.
    for (const t of ['Pick A Database', 'Build Checks', 'Old Question', 'Kept Checks']) {
      await expect(allSection(page).getByRole('link', { name: t, exact: true })).toBeVisible()
    }
    await expect(allSection(page).getByRole('button', { name: 'Pin Kept Checks', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await check(page, at('the page list'), LIST_RULES)

    // A tooltip: the Pin cell's, shown on pointer rest (a button, so no card opens).
    await row(page, 'Build Checks').locator('.row-pin').hover()
    await expect(row(page, 'Build Checks').locator('.tip')).toHaveText('Pin')
    await check(page, at('a tooltip'), LIST_RULES)
    await page.mouse.move(5, 5)
    await expect(page.locator('.tip')).toHaveCount(0)

    // An open page card, its preview drawn.
    await row(page, 'Pick A Database').locator('.row-age').hover()
    const opened = card(page, 'Pick A Database')
    await expect(opened).toBeVisible()
    await expect(opened.locator('.preview-canvas')).toBeVisible()
    await check(page, at('an open page card'), LIST_RULES)
    await page.mouse.move(5, 5)
    await expect(opened).toHaveCount(0)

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

    // The card grid's loading skeleton, while a fresh listing is held.
    hold()
    await page.evaluate(() => localStorage.setItem('ao-layout', 'cards'))
    await page.goto(`${svc.origin}/`)
    await expect(main(page).locator('.tile-skeleton .skeleton-tile')).toHaveCount(6)
    await check(page, at('the card grid skeleton'), LIST_RULES)
    listed()

    // The card grid with cards: waiting, closed and pinned, their previews drawn.
    for (const t of ['Pick A Database', 'Build Checks', 'Old Question', 'Kept Checks']) {
      await expect(tile(page, t)).toBeVisible()
    }
    await expect(tile(page, 'Kept Checks').getByRole('button', { name: 'Pin Kept Checks', exact: true })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await expect(tile(page, 'Pick A Database').locator('.preview-canvas')).toContainText('Secret Source')
    await expect(main(page).locator('.page-tile .skeleton-block')).toHaveCount(0)
    await check(page, at('the card grid'), LIST_RULES)
    // Back to the table for the rest.
    await layoutButton(page, 'List').click()
    await expect(allSection(page).getByRole('table')).toBeVisible()

    // The finder, open, with the highlighted page's preview in its pane.
    await page.keyboard.press('ControlOrMeta+K')
    await expect(finderBox(page)).toBeFocused()
    await expect(finderPane(page).locator('.card-title')).toBeVisible()
    await expect(finderPane(page).locator('.preview-canvas')).toBeVisible()
    await check(page, at('the finder with its preview'), LIST_RULES)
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

    // A page you answered: read-only, with its Submitted tag and Change Answer.
    await page.goto(`${svc.origin}/pages/locked`)
    if (scheme === 'light') {
      await page.getByRole('radio', { name: 'MySQL', exact: true }).check()
      await page.getByRole('button', { name: 'Submit Decisions' }).click()
    }
    await expect(main(page).getByText('Read Only', { exact: true })).toBeVisible()
    await expect(main(page).locator('.tag.submitted')).toHaveCount(1)
    await check(page, at('a page you answered'))
    // Changing it: Change Answer is unavailable, with its reason.
    await page.getByRole('button', { name: 'Change Answer' }).click()
    await expect(page.getByRole('button', { name: 'Change Answer' })).toHaveAttribute('aria-disabled', 'true')
    await expect(page.getByText('Nothing changed since you submitted')).toBeVisible()
    await check(page, at('a page you are changing your answer on'))

    // The page's own Delete confirm.
    const headerDelete = page.locator('.page-head').getByRole('button', { name: 'Delete', exact: true })
    await headerDelete.click()
    const pageDelete = page.getByRole('alertdialog', { name: 'Delete this page?' })
    await expect(pageDelete).toBeVisible()
    await check(page, at('the page Delete confirm'))
    await page.keyboard.press('Escape')
    await expect(pageDelete).toHaveCount(0)

    // The run banner's Stop confirm.
    await page.goto(`${svc.origin}/pages/run-page`)
    const banner = page.locator('.run-banner')
    await expect(banner).toBeVisible({ timeout: 20_000 })
    await banner.getByRole('button', { name: 'Stop', exact: true }).click()
    const stop = page.getByRole('alertdialog', { name: 'Stop this run?' })
    await expect(stop).toBeVisible()
    await check(page, at('the Stop confirm'))
    await page.keyboard.press('Escape')
    await expect(stop).toHaveCount(0)

    // The Settings view, read-only.
    await page.goto(`${svc.origin}/settings`)
    await expect(page.getByRole('region', { name: 'Unattended reopen' }).locator('.setting-state')).toHaveText(/^On since /)
    await check(page, at('the Settings view'))

    await page.context().close()
  }
})

test('a11y_report_charts_light_and_dark', async ({ page, browser }) => {
  const block = (spec: unknown) => `\`\`\`chart\n${JSON.stringify(spec)}\n\`\`\``
  const body = [
    '## Charts',
    '',
    'A line, a bar and a scatter chart.',
    '',
    block({
      id: 'loss',
      type: 'line',
      title: 'Training Loss',
      x: { label: 'Step' },
      y: { label: 'Loss', unit: 'nats' },
      series: [
        { name: 'train', x: [0, 10, 20], y: [2.5, 1.5, 1.25] },
        { name: 'validation', x: [0, 10, 20], y: [2.75, 1.75, 1.5] },
      ],
    }),
    '',
    block({
      id: 'runs',
      type: 'bar',
      title: 'Runs per Day',
      x: { label: 'Day' },
      series: [
        { name: 'passed', x: ['Mon', 'Tue', 'Wed'], y: [3, 5, 2] },
        { name: 'failed', x: ['Mon', 'Tue', 'Wed'], y: [1, 0, 2] },
      ],
    }),
    '',
    block({
      id: 'dots',
      type: 'scatter',
      title: 'Size and Time',
      x: { label: 'Size' },
      y: { label: 'Time' },
      series: [{ name: 'samples', x: [1, 5, 9], y: [10, 50, 90] }],
    }),
    '',
    'After the charts.',
  ].join('\n')
  await publish(svc, 'charts', 'report', 'Chart Report', { format: 'markdown', body })
  const figures = (p: Page) => p.locator('.report-host figure.ao-chart')

  // First under the real CSP: drawing the charts and opening a table breaks nothing.
  const problems = await watchForScript(page)
  await pair(page, svc, '/pages/charts')
  await expect(figures(page).locator('svg.ao-chart-plot')).toHaveCount(3)
  await figures(page).first().getByRole('button', { name: 'Show Table' }).click()
  await expect(figures(page).first().locator('table')).toBeVisible()
  expect(await problems()).toEqual([])

  // Then axe, in light and in dark, with one table open.
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const tab = await context.newPage()
    await pair(tab, svc, '/pages/charts')
    await expect(figures(tab).locator('svg.ao-chart-plot')).toHaveCount(3)
    await figures(tab).first().getByRole('button', { name: 'Show Table' }).click()
    await expect(figures(tab).first().locator('table')).toBeVisible()
    await check(tab, `a report with charts and a table open (${scheme})`)
    await context.close()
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

/** Presses Tab (or `key`) until `target` has focus, checking every control on the way shows a focus mark. */
async function tabTo(page: Page, target: Locator, max = 30, key: 'Tab' | 'Shift+Tab' = 'Tab'): Promise<void> {
  for (let i = 0; i < max; i++) {
    await page.keyboard.press(key)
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

  // Tab to the row's title and rest there: its card opens; Escape closes it, focus stays on the title.
  const titleLink = row.getByRole('link', { name: 'First Checks', exact: true })
  await tabTo(page, titleLink)
  const titleCard = page.getByRole('dialog', { name: 'First Checks: details', exact: true })
  await expect(titleCard).toBeVisible()
  await expect(titleCard.locator('.preview-canvas')).toBeVisible()
  await expect(titleLink).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(titleCard).toHaveCount(0)
  await expect(titleLink).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // Tab on to the row's Pin and press Enter: the page is pinned, focus stays on the button.
  const pinButton = row.getByRole('button', { name: 'Pin First Checks', exact: true })
  // The row's controls come in order: title, Pin, Delete.
  await page.keyboard.press('Tab')
  await expect(pinButton).toBeFocused()
  await expect(pinButton).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.press('Enter')
  await expect(pinButton).toHaveAttribute('aria-pressed', 'true')
  await expect(pinButton).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // Tab to its Delete and press Enter: the confirm step opens with focus; Escape closes it, focus back on Delete.
  const del = row.getByRole('button', { name: 'Delete First Checks', exact: true })
  await page.keyboard.press('Tab')
  await expect(del).toBeFocused()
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

test('card_grid_works_from_keyboard', async ({ page }) => {
  await publish(svc, 'first', 'checks', 'First Checks')
  await publish(svc, 'second', 'checks', 'Second Checks')
  await pair(page, svc, '/')
  await expect(allSection(page).locator('.row')).toHaveCount(2)

  // Tab to the Layout switch's Cards and press Space: the grid shows, focus stays on Cards.
  const cards = layoutButton(page, 'Cards')
  await tabTo(page, cards)
  await page.keyboard.press('Space')
  await expect(cards).toHaveAttribute('aria-pressed', 'true')
  await expect(cards).toBeFocused()
  const tiles = allSection(page).locator('.page-tile')
  await expect(tiles.locator('.tile-title')).toHaveText(['Second Checks', 'First Checks'])
  const first = tiles.first()

  // The next Tab is the first card's title; resting there opens no page card.
  await page.keyboard.press('Tab')
  await expect(first.getByRole('link', { name: 'Second Checks', exact: true })).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await page.waitForTimeout(800)
  await expect(page.getByRole('dialog', { name: /: details$/ })).toHaveCount(0)

  // Then its Pin: Space pins the page, focus stays on the button.
  const pinButton = first.getByRole('button', { name: 'Pin Second Checks', exact: true })
  await page.keyboard.press('Tab')
  await expect(pinButton).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(pinButton).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.press('Space')
  await expect(pinButton).toHaveAttribute('aria-pressed', 'true')
  await expect(pinButton).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // Then its Delete: Enter opens the confirm step; Escape closes it, focus back on Delete.
  const del = first.getByRole('button', { name: 'Delete Second Checks', exact: true })
  await page.keyboard.press('Tab')
  await expect(del).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await page.keyboard.press('Enter')
  const confirm = main(page).getByRole('alertdialog', { name: 'Delete this page?' })
  await expect(confirm.getByRole('button', { name: 'Cancel' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(confirm).toHaveCount(0)
  await expect(del).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // The next Tab is the second card's title, and Enter opens its page.
  const second = tiles.nth(1).getByRole('link', { name: 'First Checks', exact: true })
  await page.keyboard.press('Tab')
  await expect(second).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(page.getByRole('dialog', { name: /: details$/ })).toHaveCount(0)
  await expect(page).toHaveURL(`${svc.origin}/`)
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(`${svc.origin}/pages/first`)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('First Checks')
})

test('block_inputs_are_labelled_and_described', async ({ browser }) => {
  await publish(svc, 'inputs', 'blocks', 'Every Input', {
    blocks: [
      { type: 'callout', tone: 'info', body: 'A note from the agent.' },
      { type: 'callout', tone: 'warning', body: 'A warning from the agent.' },
      { type: 'callout', tone: 'risk', body: 'A risk from the agent.' },
      { type: 'table', columns: ['Run', 'Loss'], rows: [['a', 1.1]], caption: 'Runs' },
      { type: 'choice', id: 'pick', label: 'Pick one', help: 'Choose a run.', options: [{ id: 'a', name: 'Alpha', recommended: true, why: 'It is quicker.' }, { id: 'b', name: 'Beta' }] },
      { type: 'multi', id: 'tags', label: 'Tags', help: 'Two at most.', max: 2, options: [{ id: 'x', name: 'Ex' }, { id: 'y', name: 'Why' }, { id: 'z', name: 'Zed' }] },
      { type: 'field', id: 'name', label: 'Name', help: 'Any name.' },
      { type: 'field', id: 'story', label: 'Story', help: 'A few lines.', multiline: true, optional: true },
      { type: 'number', id: 'count', label: 'Count', help: 'Up to ten.', max: 10, unit: 'items' },
      { type: 'number', id: 'level', label: 'Level', help: 'Slide it.', control: 'slider', min: 0, max: 5, default: 2 },
      { type: 'date', id: 'when', label: 'When', help: 'In December.', min: '2026-12-01' },
      { type: 'toggle', id: 'ok', label: 'Go ahead?', help: 'Yes or no.' },
      { type: 'toggle', id: 'later', label: 'Later?', help: 'Starts on.', default: true, optional: true },
      { type: 'group', id: 'more', title: 'More', folded: true, blocks: [{ type: 'field', id: 'deep', label: 'Deep', help: 'Inside.' }] },
      { type: 'rows', id: 'rows', label: 'Checkpoints', help: 'One pick per row.', columns: ['Step'], rows: [{ id: 'r1', cells: [1000] }], choices: ['Keep', 'Drop'], note: true },
    ],
  })
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const page = await context.newPage()
    await pair(page, svc, '/pages/inputs')
    const at = (screen: string) => `${screen} (${scheme})`

    // Each control is named by its label and described by its help; required ones say so.
    const pick = page.getByRole('radiogroup', { name: 'Pick one' })
    await expect(pick).toHaveAccessibleDescription('Choose a run.')
    await expect(pick).toHaveAttribute('aria-required', 'true')
    const tags = page.getByRole('group', { name: 'Tags' })
    // A group can't be required, nor is any one checkbox: the description says so.
    await expect(tags).toHaveAccessibleDescription('Two at most. Pick up to 2. Required. Pick at least 1.')
    for (const box of await tags.getByRole('checkbox').all()) await expect(box).not.toHaveAttribute('aria-required')
    const controls: [Locator, string, boolean][] = [
      [page.getByRole('textbox', { name: 'Name' }), 'Any name.', true],
      [page.getByRole('textbox', { name: 'Story' }), 'A few lines.', false],
      [page.getByRole('spinbutton', { name: 'Count' }), 'Up to ten. items', true],
      [page.getByRole('slider', { name: 'Level' }), 'Slide it.', true],
      [page.getByLabel('When', { exact: true }), 'In December.', true],
      [page.getByRole('checkbox', { name: 'Go ahead?' }), 'Yes or no.', true],
      [page.getByRole('checkbox', { name: 'Later?' }), 'Starts on.', false],
    ]
    for (const [control, help, required] of controls) {
      await expect(control).toHaveAccessibleDescription(help)
      if (required) await expect(control).toHaveAttribute('aria-required', 'true')
      else await expect(control).not.toHaveAttribute('aria-required', 'true')
    }
    // The unset toggle is mixed, and its word isn't read twice.
    await expect(page.getByRole('checkbox', { name: 'Go ahead?' })).toBeChecked({ indeterminate: true })
    expect(await page.getByRole('checkbox', { name: 'Go ahead?' }).evaluate((el) => (el as HTMLInputElement).indeterminate)).toBe(true)
    await expect(page.getByRole('checkbox', { name: 'Go ahead?' })).not.toHaveAttribute('aria-checked')
    await expect(page.getByRole('checkbox', { name: 'Go ahead?' })).not.toHaveAttribute('required')
    const rows = page.getByRole('group', { name: 'Checkpoints' })
    await expect(rows).toHaveAccessibleDescription('One pick per row.')
    await expect(page.getByRole('radiogroup', { name: 'Checkpoints: 1,000' })).toHaveAttribute('aria-required', 'true')
    await expect(page.getByRole('textbox', { name: 'Note on Checkpoints: 1,000' })).toBeVisible()
    // Optional ones say so; required ones carry no mark.
    await expect(page.locator('.blocks-page .block-optional')).toHaveCount(2)
    await check(page, at('a blocks page'))

    // Open the group and press Submit: the invalid state is checked too.
    await page.getByRole('button', { name: 'More', exact: true }).click()
    await expect(page.getByRole('textbox', { name: 'Deep' })).toHaveAccessibleDescription('Inside.')
    await page.getByRole('spinbutton', { name: 'Count' }).fill('50')
    await page.getByRole('button', { name: 'Submit Decisions' }).click()
    await expect(page.getByRole('alert')).toContainText('Pick one')
    await expect(pick).toHaveAttribute('aria-invalid', 'true')
    await expect(pick).toHaveAccessibleDescription('Choose a run. Pick one.')
    await check(page, at('a blocks page with problems'))
    await context.close()
  }
})

/** Posts a message from the paired `page` to `pageId`, as its browser would; returns its id. */
async function postMessage(page: Page, pageId: string, text: string): Promise<string> {
  const out = await page.evaluate(
    async ([id, t]) => {
      const res = await fetch(`/api/pages/${encodeURIComponent(id)}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        credentials: 'same-origin',
        body: JSON.stringify({ version: 1, kind: 'message', client_id: crypto.randomUUID(), data: { text: t } }),
      })
      return { status: res.status, body: (await res.json()) as { id: string } }
    },
    [pageId, text] as const,
  )
  expect(out.status).toBe(200)
  return out.body.id
}

/**
 * A page whose Answers and Messages hold `Top question`, 15 fillers and
 * `Bottom note`, with the agent's reply to the bottom one: a thread near the
 * message box and a message far above it. Returns the top message's id.
 */
async function threadPage(page: Page, id: string): Promise<string> {
  await publish(svc, id, 'checks', 'Thread Page')
  await pair(page, svc, `/pages/${id}`)
  const top = await postMessage(page, id, 'Top question')
  for (let i = 1; i < 15; i++) await postMessage(page, id, `Filler message ${i}`)
  const bottom = await postMessage(page, id, 'Bottom note')
  await reply(svc, id, bottom, 'Answer with `code`.')
  await expect(page.getByRole('group', { name: 'Thread: Bottom note' }).locator('[data-reply-id]')).toHaveCount(1)
  return top
}

const replyPill = (page: Page) => page.locator('.reply-pill')

test('a11y_threads_light_and_dark', async ({ browser }) => {
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme, viewport: { width: 1000, height: 500 } })
    const page = await context.newPage()
    const top = await threadPage(page, `threads-${scheme}`)
    // The chip set from the thread's Reply, then a reply out of view raises the pill.
    await page.getByRole('group', { name: 'Thread: Bottom note' }).getByRole('button', { name: 'Reply: Bottom note' }).click()
    await expect(page.getByRole('textbox', { name: 'Message', exact: true })).toBeFocused()
    await expect(page.locator('.reply-chip')).toContainText('Replying To')
    await expect(page.getByText('Top question')).not.toBeInViewport()
    await reply(svc, `threads-${scheme}`, top, 'Answer up top.')
    await expect(replyPill(page)).toContainText('The agent replied')
    await check(page, `a page with a thread, the chip and the pill (${scheme})`)
    await context.close()
  }
})

test('thread_controls_work_from_keyboard', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 500 })
  const top = await threadPage(page, 'keys')
  const box = page.getByRole('textbox', { name: 'Message', exact: true })
  const bottomThread = page.getByRole('group', { name: 'Thread: Bottom note' })

  // Reply: focus goes to the message box, which the chip describes.
  await tabTo(page, bottomThread.getByRole('button', { name: 'Reply: Bottom note', exact: true }), 60)
  await page.keyboard.press('Enter')
  await expect(box).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(box).toHaveAccessibleDescription('Replying To Bottom note Enter to send, Shift or Cmd with Enter for a new line')

  // Clear, just before the box: focus comes back to the box, and the chip is gone.
  const clear = page.locator('.reply-chip').getByRole('button', { name: 'Clear' })
  await tabTo(page, clear, 5, 'Shift+Tab')
  await page.keyboard.press('Enter')
  await expect(box).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(page.locator('.reply-chip')).toHaveCount(0)
  // With the chip gone, only the key hint describes the box.
  await expect(box).toHaveAttribute('aria-describedby', 'message-hint')

  // A reply far above raises the pill; Show is the next stop after the message box.
  await expect(page.getByText('Top question')).not.toBeInViewport()
  await reply(svc, 'keys', top, 'Answer up top.')
  await expect(replyPill(page)).toContainText('The agent replied')
  await expect(box).toBeFocused()
  await tabTo(page, replyPill(page).getByRole('button', { name: 'Show' }), 10)
  await page.keyboard.press('Enter')
  const topThread = page.getByRole('group', { name: 'Thread: Top question' })
  await expect(topThread).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(topThread).toBeInViewport()
  await expect(replyPill(page)).toHaveCount(0)
})

/**
 * A plan whose summary holds a folded 30-line fence, whose first section holds
 * an open one, and whose second holds one with a 400-character line, which
 * scrolls sideways.
 */
async function planWithCode(id: string): Promise<string> {
  const plan = fixture('plan')
  const long = Array.from({ length: 30 }, (_, i) => `const line${i + 1}: number = ${i + 1} // line ${i + 1}`).join('\n')
  plan.data.summary = `A folded fence.\n\n\`\`\`ts\n${long}\n\`\`\``
  const sections = plan.data.sections as { body: string }[]
  sections[0]!.body = `${sections[0]!.body}\n\n\`\`\`rust\nfn main() {\n    println!("hi"); // a comment\n}\n\`\`\``
  sections[1]!.body = `${sections[1]!.body}\n\n\`\`\`json\n{ "wide": "${'x'.repeat(400)}" }\n\`\`\``
  await publishFixture(svc, id, plan, 'A Plan With Code')
  return long
}

test('a11y_code_view_light_and_dark', async ({ browser }) => {
  await planWithCode('code')
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const page = await context.newPage()
    await pair(page, svc, '/pages/code')
    const views = page.locator('.code-view')
    await expect(views).toHaveCount(3)
    await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'ready', { timeout: 15_000 })
    await check(page, `a page with a folded and an open code view (${scheme})`)
    expect(await views.locator('.code-token').count()).toBeGreaterThan(0)
    await views.first().getByRole('button', { name: 'Show all 30 lines' }).click()
    await check(page, `a page with an unfolded code view (${scheme})`)
    await context.close()
  }
})

test('code_controls_work_from_keyboard', async ({ context, page }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: svc.origin })
  const code = await planWithCode('keys')
  await pair(page, svc, '/pages/keys')
  const view = page.locator('.page-head .summary .code-view')
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })

  // Show All: Enter unfolds, and focus stays on the toggle.
  const showAll = view.getByRole('button', { name: 'Show all 30 lines' })
  await tabTo(page, showAll, 40)
  await page.keyboard.press('Enter')
  const less = view.getByRole('button', { name: 'Show first 20 lines' })
  await expect(less).toBeFocused()
  await expect(less).toHaveAttribute('aria-expanded', 'true')
  expect(await focusMark(page)).toBe('ok')
  await expect(view.locator('.code-row[data-n="30"]')).toBeVisible()

  // The code itself doesn't scroll here, so it is no tab stop (wide_code_scrolls_from_keyboard covers one that does).
  const codeBox = view.getByRole('group', { name: 'Code' })
  expect(await codeBox.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(false)
  await expect(codeBox).not.toHaveAttribute('tabindex')

  // Copy, back before Show All: Space copies, and focus stays.
  const copy = view.getByRole('button', { name: 'Copy' })
  await tabTo(page, copy, 1, 'Shift+Tab')
  await page.keyboard.press('Space')
  await expect(view.getByRole('button', { name: 'Copied' })).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(code)
})

test('wide_code_scrolls_from_keyboard', async ({ page }) => {
  await planWithCode('wide')
  await pair(page, svc, '/pages/wide')
  const view = page.locator('.plan-section .code-view').filter({ hasText: 'wide' })
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  const box = view.getByRole('group', { name: 'Code' })
  expect(await box.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(true)
  await tabTo(page, box, 60)
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('End')
  await expect.poll(() => box.evaluate((el) => el.scrollLeft)).toBeGreaterThan(0)
  await expect(box).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  // A box that doesn't scroll is no tab stop, until a narrower window makes it scroll.
  const rust = page.locator('.plan-section .code-view').filter({ hasText: 'println' }).locator('pre')
  expect(await rust.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(false)
  await expect(rust).not.toHaveAttribute('tabindex')
  await page.setViewportSize({ width: 200, height: 800 })
  await expect.poll(() => rust.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(true)
  await expect(rust).toHaveAttribute('tabindex', '0')
})

/** A plan whose first section holds a seven-file diff fence: files six and seven start collapsed. */
async function planWithDiff(id: string): Promise<string[]> {
  const files = Array.from({ length: 7 }, (_, i) => {
    const path = i % 2 === 0 ? `web/f${i + 1}.ts` : `crates/f${i + 1}.rs`
    return [
      `diff --git a/${path} b/${path}`,
      `--- a/${path}`,
      `+++ b/${path}`,
      '@@ -1,3 +1,3 @@',
      ' // keep this line',
      `-const was = ${i + 1}`,
      `+const now = ${i + 1}`,
      ' // and this one',
      '',
    ].join('\n')
  })
  const plan = fixture('plan')
  const sections = plan.data.sections as { body: string }[]
  sections[0]!.body = `${sections[0]!.body}\n\n\`\`\`diff\n${files.join('')}\`\`\``
  await publishFixture(svc, id, plan, 'A Plan With A Diff')
  return files
}

test('a11y_diff_view_light_and_dark', async ({ browser }) => {
  await planWithDiff('diff')
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const page = await context.newPage()
    await pair(page, svc, '/pages/diff')
    const view = page.locator('.plan-section .diff-view')
    await expect(view.locator('.diff-file')).toHaveCount(7)
    await expect(page.locator('html')).toHaveAttribute('data-ao-highlighter', 'ready', { timeout: 15_000 })
    await view.locator('.diff-file').nth(1).getByRole('button', { name: 'Split', exact: true }).click()
    await expect(view.locator('.diff-file').nth(5).locator('.diff-toggle')).toHaveAttribute('aria-expanded', 'false')
    await check(page, `a page with a seven-file diff, one file in Split (${scheme})`)
    expect(await view.locator('.code-token').count()).toBeGreaterThan(0)
    await context.close()
  }
})

/** Column names too wide for a diff at the test's width. */
const WIDE = Array.from({ length: 12 }, (_, i) => `ConfigurationSetting${i}`)

test('a11y_rendered_diff_light_and_dark', async ({ browser }) => {
  const body = [
    ' # Sign In',
    ' ',
    '-Your session lasts **30 days**. See [the guide](https://example.com/a).',
    '+Your session lasts **14 days**. See [the guide](https://example.com/a).',
    ' ',
    ' Read [the notes](https://example.com/b) too.',
    ' ',
    ' - Pair a browser.',
    '+- Remove a browser.',
    '-- [ ] Old task here',
    '+- [x] Old task here',
    ' ',
    ' | Limit | Value |',
    ' |---|---|',
    '-| Browsers | 5 |',
    '+| Browsers | 10 |',
    ' ',
    ' ```sh',
    '-npm test',
    '+pnpm test',
    ' ```',
    ' ',
    '-A paragraph that goes away.',
    '+```ts',
    '+const added = 1',
    '+```',
    ' ',
    ` | ${WIDE.join(' | ')} |`,
    ` |${'---|'.repeat(WIDE.length)}`,
    `-| ${WIDE.join(' | ')} |`,
    `+| ${WIDE.map((name) => `${name} now`).join(' | ')} |`,
    ' ',
    `+| ${WIDE.join(' | ')} |`,
    `+|${'---|'.repeat(WIDE.length)}`,
  ]
  const count = (mark: string) => body.filter((line) => line[0] !== mark).length
  const patch = ['--- a/docs/guide.md', '+++ b/docs/guide.md', `@@ -1,${count('+')} +1,${count('-')} @@`, ...body, ''].join('\n')
  await publish(svc, 'rendered', 'blocks', 'A Rendered Diff', { blocks: [{ type: 'diff', id: 'diff', patch }] })
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const page = await context.newPage()
    await pair(page, svc, '/pages/rendered')
    const toggle = page.getByRole('button', { name: 'Rendered', exact: true })
    await toggle.press('Enter')
    await expect(toggle).toHaveAttribute('aria-pressed', 'true')
    await expect(page.locator('.diff-rendered .code-token').first()).toBeAttached({ timeout: 15_000 })
    // Only a table that scrolls is a tab stop: the short one isn't.
    expect(await page.locator('.diff-rendered table').evaluateAll((all) => all.map((t) => (t as HTMLElement).tabIndex))).toEqual([-1, 0, 0])
    await check(page, `a diff shown Rendered (${scheme})`)
    await page.getByRole('button', { name: 'Split', exact: true }).press('Enter')
    await expect(page.locator('.rendered-split')).toBeVisible()
    await check(page, `a diff shown Rendered in Split (${scheme})`)
    // An unchanged paragraph is on both sides, and its link is reached once.
    await toggle.focus()
    const links: string[] = []
    for (let i = 0; i < 12; i++) {
      await page.keyboard.press('Tab')
      links.push(await page.evaluate(() => (document.activeElement?.localName === 'a' ? (document.activeElement.textContent ?? '') : '')))
    }
    expect(links.filter((text) => text === 'the notes')).toHaveLength(1)
    await context.close()
  }
})

test('split_makes_a_wide_diff_a_tab_stop', async ({ browser }) => {
  // A new file whose lines fit unified but not in Split: Split widens only the
  // code, not its box, and the box must then become a tab stop for axe and the keyboard.
  const path = 'web/wide.ts'
  const lines = Array.from({ length: 4 }, (_, i) => `+export const setting${i} = '${'v'.repeat(70)}' // line ${i + 1}`)
  const patch = [`diff --git a/${path} b/${path}`, 'new file mode 100644', 'index 0000000..1111111', '--- /dev/null', `+++ b/${path}`, `@@ -0,0 +1,${lines.length} @@`, ...lines].join('\n')
  const plan = fixture('plan')
  const sections = plan.data.sections as { body: string }[]
  sections[0]!.body = `${sections[0]!.body}\n\n\`\`\`diff\n${patch}\n\`\`\``
  await publishFixture(svc, 'wide-split', plan, 'A Plan With A Wide Diff')
  const context = await browser.newContext({ bypassCSP: true, viewport: { width: 1_100, height: 900 } })
  const page = await context.newPage()
  await pair(page, svc, '/pages/wide-split')
  const view = page.locator('.plan-section .diff-view')
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  const box = view.getByRole('group', { name: `Diff of ${path}` })
  expect(await box.evaluate((el) => el.scrollWidth > el.clientWidth), 'unified fits').toBe(false)
  await expect(box).not.toHaveAttribute('tabindex')
  await view.getByRole('button', { name: 'Split', exact: true }).click()
  await expect.poll(() => box.evaluate((el) => el.scrollWidth > el.clientWidth), { message: 'Split scrolls' }).toBe(true)
  await expect(box).toHaveAttribute('tabindex', '0')
  await check(page, 'a new-file diff in Split, wider than its box')
  await context.close()
})

test('diff_controls_work_from_keyboard', async ({ context, page }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: svc.origin })
  const files = await planWithDiff('dkeys')
  await pair(page, svc, '/pages/dkeys')
  const view = page.locator('.plan-section .diff-view')
  await expect(view).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  const file = view.locator('.diff-file').nth(1)

  // The collapse toggle: Enter closes the file, and focus stays.
  const toggle = file.locator('.diff-toggle')
  await tabTo(page, toggle, 60)
  await page.keyboard.press('Enter')
  await expect(toggle).toHaveAttribute('aria-expanded', 'false')
  await expect(toggle).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(file.locator('.diff-body')).toBeHidden()

  // Split: Space presses it.
  const split = file.getByRole('button', { name: 'Split', exact: true })
  await tabTo(page, split, 1)
  await page.keyboard.press('Space')
  await expect(split).toHaveAttribute('aria-pressed', 'true')
  await expect(split).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // Copy: Enter copies the file's part of the patch.
  const copy = file.getByRole('button', { name: 'Copy' })
  await tabTo(page, copy, 1)
  await page.keyboard.press('Enter')
  await expect(file.getByRole('button', { name: 'Copied' })).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(files[1])
})

// Report comments (add-comment-popover group 6): axe over every comment
// surface, and reading and replying to threads from the keyboard.

/** The report's text as comment anchors count it: its text nodes outside chart hosts and view parts. */
function reportText(page: Page): Promise<string> {
  return page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, (node) =>
      node instanceof Element
        ? node.hasAttribute('data-ao-ui') || node.hasAttribute('data-ao-chart')
          ? NodeFilter.FILTER_REJECT
          : NodeFilter.FILTER_SKIP
        : NodeFilter.FILTER_ACCEPT,
    )
    let text = ''
    for (let node = walker.nextNode(); node; node = walker.nextNode()) text += node.nodeValue ?? ''
    return text
  })
}

/** Posts a comment on `quote` in version 1 of report `pageId`, as its browser would; returns its id. */
async function postComment(page: Page, pageId: string, quote: string): Promise<string> {
  const start = (await reportText(page)).indexOf(quote)
  expect(start, quote).toBeGreaterThanOrEqual(0)
  const out = await page.evaluate(
    async ([id, body]) => {
      const res = await fetch(`/api/pages/${encodeURIComponent(id)}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        credentials: 'same-origin',
        body: JSON.stringify(body),
      })
      return { status: res.status, body: (await res.json()) as { id: string } }
    },
    [
      pageId,
      { version: 1, kind: 'comment', client_id: crypto.randomUUID(), data: { text: `About ${quote}` }, anchor: { start, end: start + quote.length, quote } },
    ] as const,
  )
  expect(out.status).toBe(200)
  return out.body.id
}

const commentFiller = Array.from({ length: 30 }, (_, i) => `Filler paragraph ${i + 1} keeps the index below.`).join('\n\n')

/**
 * A report with two comments, the first replied to by the agent, and a
 * sentence left to select; returns once both markers show.
 */
async function commentedReport(page: Page, id: string): Promise<void> {
  await publish(svc, id, 'report', 'Commented Report', {
    format: 'markdown',
    body: `The first phrase has a reply.\n\nThe second phrase waits.\n\nA plain sentence to select here.\n\n${commentFiller}`,
  })
  await pair(page, svc, `/pages/${id}`)
  await expect(page.locator('.report-host')).toContainText('plain sentence')
  const first = await postComment(page, id, 'first phrase')
  await postComment(page, id, 'second phrase')
  expect((await cli(svc, 'take', '--session', SESSION, '--max', '20')).code).toBe(0)
  await reply(svc, id, first, 'An answer with `code`.')
  await expect(commentMarker(page, 'first phrase')).toHaveAccessibleName(/^Comment: first phrase, Replied/)
  await expect(commentMarker(page, 'second phrase')).toHaveCount(1)
}

const commentMarker = (page: Page, quote: string) =>
  page.locator(`.comment-layer .comment-marker[aria-label^=${JSON.stringify(`Comment: ${quote},`)}]`)
const threadDialog = (page: Page) => page.getByRole('dialog', { name: /^Thread: / })

/** Moves the pointer onto the middle of `text` in the report, in steps (a real move). */
async function pointAt(page: Page, text: string): Promise<void> {
  const r = await page.evaluate((wanted) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const walker = root ? document.createTreeWalker(root, NodeFilter.SHOW_TEXT) : undefined
    for (let node = walker?.nextNode(); node; node = walker?.nextNode()) {
      const at = (node.nodeValue ?? '').indexOf(wanted)
      if (at < 0) continue
      const range = document.createRange()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      const b = range.getBoundingClientRect()
      return { x: b.left + b.width / 2, y: b.top + b.height / 2 }
    }
    throw new Error(`text not found: ${wanted}`)
  }, text)
  await page.mouse.move(r.x, r.y, { steps: 4 })
}

test('a11y_comments_light_and_dark', async ({ browser }) => {
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme, viewport: { width: 1280, height: 720 } })
    const page = await context.newPage()
    await commentedReport(page, `comments-${scheme}`)
    const at = (state: string) => `${state} (${scheme})`

    // The Comment control, then the compose box.
    await selectInReport(page, 'plain sentence')
    await expect(commentControl(page)).toBeVisible()
    await check(page, at('the Comment control'))
    await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
    const form = page.getByRole('form', { name: 'Comment on the Report' })
    await expect(form.getByRole('textbox', { name: 'Comment' })).toBeFocused()
    await check(page, at('the compose box'))
    await page.keyboard.press('Escape')
    await expect(form).toHaveCount(0)

    // A hover card.
    await pointAt(page, 'first phrase')
    const preview = page.locator('.thread-card[data-card="preview"]')
    await expect(preview).toBeVisible()
    await check(page, at('a hover card'))

    // A pinned card with its reply box open.
    await page.mouse.down()
    await page.mouse.up()
    const card = threadDialog(page)
    await expect(card).toBeVisible()
    await card.getByRole('button', { name: 'Reply', exact: true }).click()
    await expect(card.getByRole('textbox', { name: 'Reply' })).toBeFocused()
    await check(page, at('a pinned card with its reply box'))
    await page.keyboard.press('Escape')
    await page.keyboard.press('Escape')
    await expect(card).toHaveCount(0)

    // The Comments index.
    await page.mouse.move(2, 2)
    const index = page.locator('.comment-index')
    await index.scrollIntoViewIfNeeded()
    await expect(index.locator('[data-comment-thread]')).toHaveCount(2)
    await check(page, at('the Comments index'))

    // At 375 px, the thread in the bottom sheet.
    await page.setViewportSize({ width: 375, height: 812 })
    await page.evaluate(() => window.scrollTo(0, 0))
    await pointAt(page, 'first phrase')
    await page.mouse.down()
    await page.mouse.up()
    const sheet = page.locator('.comment-sheet')
    await expect(sheet).toBeVisible()
    await expect(sheet).toHaveAttribute('role', 'dialog')
    await check(page, at('the bottom sheet'))
    await context.close()
  }
})

/** An options page to comment on: `memory` is what its second option says of itself. */
const cachePage = (memory: string) => ({
  summary: 'One choice blocks the plan.',
  questions: [
    {
      id: 'cache',
      title: 'Where Does the Cache Live?',
      options: [
        { id: 'disk', name: 'On Disk', summary: 'Survives a restart.', cons: ['Needs clean-up'], recommended: true, why: 'It is the only one that keeps its data.' },
        { id: 'memory', name: 'In Memory', summary: memory },
      ],
    },
  ],
})

/** The answers the agent takes, by their text: each one's id. */
async function takenIds(): Promise<Record<string, string>> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  const taken = out.stdout.split('\n').filter((l) => l.trim() !== '').map((l) => JSON.parse(l) as { id: string; data: { text: string } })
  return Object.fromEntries(taken.map((t) => [t.data.text, t.id]))
}

test('a11y_item_comments_light_and_dark', async ({ browser }) => {
  test.setTimeout(120_000)
  for (const scheme of ['light', 'dark'] as const) {
    const at = (state: string) => `${state} (${scheme})`
    const id = `cache-${scheme}`
    await publish(svc, id, 'options', 'Which Cache?', cachePage('Fast, and gone on a restart.'))
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme, viewport: { width: 1280, height: 900 } })
    const page = await context.newPage()
    await pair(page, svc, `/pages/${id}`)
    const article = page.getByRole('article')
    const icon = (name: string) => article.getByRole('button', { name, exact: true })
    const pill = page.locator('.reply-pill')
    const box = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
    const itemMarker = (name: string) => page.locator(`.item-marker[aria-label^=${JSON.stringify(`Comment: ${name},`)}]`)

    // An option's icon, with focus on it.
    await icon('Comment on On Disk').focus()
    await expect(icon('Comment on On Disk')).toBeVisible()
    await check(page, at("an option's icon focused"))

    // The compose box, open on it.
    await icon('Comment on On Disk').click()
    await expect(box.getByRole('textbox', { name: 'Comment' })).toBeFocused()
    await check(page, at('the compose box on an item'))
    await page.keyboard.press('Escape')
    await expect(box).toHaveCount(0)

    // An Ask from before the browser stopped offering it: the item's marker with its clock, its row, and the waiting pill.
    const sent = await page.evaluate(async (pageId) => {
      const res = await fetch(`/api/pages/${pageId}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify({
          version: 1,
          kind: 'comment',
          client_id: crypto.randomUUID(),
          data: { text: 'How big does it get?', ask: true },
          anchor: { item: { kind: 'option', of: 'cache', id: 'disk' }, quote: 'On Disk' },
        }),
      })
      return res.status
    }, id)
    expect(sent).toBe(200)
    await expect(itemMarker('On Disk')).toHaveAttribute('data-mark', 'awaiting')
    await expect(pill).toContainText("Waiting for the agent's answer")
    await expect(page.locator('.comment-index .tag.ask')).toHaveCount(1)
    await check(page, at('an item marker and the waiting pill'))

    // Another option's words are commented on, then rewritten: an Outdated marker.
    const words = page.locator('.option').filter({ hasText: 'In Memory' }).getByText('Fast, and gone')
    await words.evaluate((el) => {
      const text = document.createTreeWalker(el, NodeFilter.SHOW_TEXT).nextNode()!
      document.getSelection()!.setBaseAndExtent(text, 0, text, 4)
    })
    await words.dispatchEvent('pointerup')
    await page.keyboard.press('Shift')
    await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
    await page.keyboard.type('Say how fast.')
    await page.keyboard.press('Enter')
    await expect(page.locator('.comment-index [data-comment-thread]')).toHaveCount(2)
    const asked = await takenIds()
    await publish(svc, id, 'options', 'Which Cache?', cachePage('Gone on a restart.'))
    await expect(itemMarker('In Memory')).toHaveClass(/outdated/)
    await expect(page.locator('.comment-index')).toContainText('Made on version 1 · Outdated')
    await check(page, at('an Outdated marker'))

    // Answered: the pill says so, and the marker has the dot.
    await reply(svc, id, asked['How big does it get?'] ?? '', 'About ten gigabytes, in `cache/`.')
    await expect(pill).toContainText('The agent answered')
    await expect(itemMarker('On Disk')).toHaveAttribute('data-mark', 'unseen')
    await check(page, at('the answered pill'))

    // The Ask's thread, pinned from its marker.
    await itemMarker('On Disk').click()
    const card = threadDialog(page)
    await expect(card).toContainText('About ten gigabytes')
    await expect(card.locator('.tag.ask')).toBeVisible()
    await check(page, at('a pinned card from an item marker'))

    // A block page's icons, on a text, a table, code and an input.
    const blocks = `blocks-${scheme}`
    await publish(svc, blocks, 'blocks', 'What Do We Keep?', {
      summary: 'Pick what to keep.',
      blocks: [
        { type: 'text', id: 'intro', body: 'Both runs used the same seed.' },
        { type: 'table', id: 'numbers', caption: 'Final Numbers', columns: ['Run', 'Loss'], rows: [['A', 1.1], ['B', 1.3]] },
        { type: 'code', id: 'rerun', title: 'How to Rerun', language: 'sh', source: 'run --keep a\n' },
        { type: 'group', id: 'more', title: 'Pick One', blocks: [{ type: 'choice', id: 'keep', label: 'Which Run?', options: [{ id: 'a', name: 'Run A' }, { id: 'b', name: 'Run B' }] }] },
      ],
    })
    await page.goto(`${svc.origin}/pages/${blocks}`)
    for (const name of ['Both runs used the same seed.', 'Final Numbers', 'How to Rerun', 'Which Run?', 'Run A']) {
      await icon(`Comment on ${name}`).focus()
      await expect(icon(`Comment on ${name}`)).toBeVisible()
      await check(page, at(`the icon of ${name} focused`))
    }
    await context.close()

    // At 375 px on touch: the icons always show, and a thread and the compose box open in the bottom sheet.
    const phone = await browser.newContext({ bypassCSP: true, colorScheme: scheme, viewport: { width: 375, height: 812 }, hasTouch: true, isMobile: true })
    const touch = await phone.newPage()
    await pair(touch, svc, `/pages/${id}`)
    await expect(touch.getByRole('button', { name: 'Comment on In Memory', exact: true })).toBeVisible()
    await expect(touch.locator('.item-marker')).toHaveCount(2)
    await check(touch, at('the icons on touch'))
    await touch.locator('.item-marker').first().tap()
    const sheet = touch.locator('.comment-sheet')
    await expect(sheet).toContainText('About ten gigabytes')
    await check(touch, at('a thread in the bottom sheet'))
    await sheet.getByRole('button', { name: 'Close', exact: true }).tap()
    await expect(sheet).toHaveCount(0)
    await touch.getByRole('button', { name: 'Comment on In Memory', exact: true }).tap()
    await expect(sheet.getByRole('textbox', { name: 'Comment' })).toBeFocused()
    await check(touch, at('the compose box in the bottom sheet'))
    await phone.close()
  }
})

test('comment_threads_work_from_keyboard', async ({ page }) => {
  await commentedReport(page, 'comment-keys')
  const first = commentMarker(page, 'first phrase')
  // A reply you haven't seen is in the marker's name, not only its dot (D29).
  await expect(first).toHaveAccessibleName('Comment: first phrase, Replied, new reply')
  await expect(first).toHaveAttribute('data-mark', 'unseen')
  await expect(commentMarker(page, 'second phrase')).toHaveAccessibleName('Comment: second phrase, Taken')

  // From the report to its first marker: the hover card shows.
  await page.locator('.report-host').evaluate((el) => el.scrollIntoView({ block: 'start' }))
  await page.getByRole('heading', { level: 1 }).focus()
  await tabTo(page, first, 30)
  expect(await focusMark(page)).toBe('ok')
  await expect(page.locator('.thread-card[data-card="preview"]')).toBeVisible()

  // Enter pins it, with focus inside.
  await page.keyboard.press('Enter')
  const card = threadDialog(page)
  await expect(card).toHaveAccessibleName('Thread: first phrase')
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  await expect(first).toHaveAttribute('aria-expanded', 'true')
  // Read in its card a moment, the reply is seen, and the marker's name says so.
  await expect(first).toHaveAccessibleName('Comment: first phrase, Replied')

  // Tab to Reply and press Enter: the reply box opens.
  await tabTo(page, card.getByRole('button', { name: 'Reply', exact: true }), 5)
  expect(await focusMark(page)).toBe('ok')
  await page.keyboard.press('Enter')
  const replyBox = card.getByRole('textbox', { name: 'Reply' })
  await expect(replyBox).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // The first Escape closes the reply box, the second the card, with focus back on the marker.
  await page.keyboard.press('Escape')
  await expect(replyBox).toHaveCount(0)
  await expect(card).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)
  await expect(first).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  // On to the index: Show on its second row pins the second thread, with focus in its card.
  const rows = page.locator('.comment-index [data-comment-thread]')
  await expect(rows).toHaveCount(2)
  await tabTo(page, rows.nth(1).getByRole('button', { name: 'Show: second phrase', exact: true }), 60)
  expect(await focusMark(page)).toBe('ok')
  await page.keyboard.press('Enter')
  await expect(card).toHaveAccessibleName('Thread: second phrase')
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  const second = commentMarker(page, 'second phrase')
  await expect(second).toHaveAttribute('aria-expanded', 'true')
  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)
  await expect(second).toBeFocused()

  // At 800 px (50 rem) Enter on the marker opens the thread in the bottom sheet, with focus in it;
  // Close is reached from the keyboard and gives focus back to the marker.
  await page.setViewportSize({ width: 800, height: 720 })
  await expect(second).toBeFocused()
  await page.keyboard.press('Enter')
  const sheet = page.locator('.comment-sheet')
  await expect(sheet).toBeVisible()
  await expect(card).toHaveAccessibleName('Thread: second phrase')
  expect(await sheet.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  await tabTo(page, sheet.getByRole('button', { name: 'Close', exact: true }), 5, 'Shift+Tab')
  expect(await focusMark(page)).toBe('ok')
  await page.keyboard.press('Enter')
  await expect(sheet).toHaveCount(0)
  await expect(second).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
})


test('open_in_claude_is_accessible', async ({ browser }) => {
  await hook(svc, SESSION, 'start', undefined, undefined, 'local_e2e-a11y')
  await publish(svc, 'ask', 'options', 'Pick A Database', OPTIONS)
  // For the page view: a question page's cards skip a heading level, which axe rates moderate.
  await publish(svc, 'plain', 'checks', 'Build Checks')
  let presses = 0

  /** Tabs from `before` to the control, presses it, and checks it keeps focus and Pin (if any) comes next. */
  const walk = async (page: Page, before: Locator, open: Locator, next?: Locator) => {
    await before.focus()
    await tabTo(page, open, 5)
    await page.keyboard.press('Enter')
    presses += 1
    await expect.poll(() => opened(svc)).toHaveLength(presses)
    await expect(open).toBeFocused()
    expect(await focusMark(page)).toBe('ok')
    if (next) {
      await page.keyboard.press('Tab')
      await expect(next).toBeFocused()
    }
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
  }

  for (const scheme of ['light', 'dark'] as const) {
    const { page, listed } = await openTab(browser, scheme)
    listed()
    const name = 'Open in Claude: Pick A Database'

    const inList = row(page, 'Pick A Database')
    const rowOpen = inList.getByRole('button', { name, exact: true })
    await expect(rowOpen).toBeVisible()
    await clean(page, `the list (${scheme})`)
    await walk(page, inList.getByRole('link'), rowOpen, inList.getByRole('button', { name: 'Pin Pick A Database', exact: true }))

    await layoutButton(page, 'Cards').click()
    // Off the switch, so its tooltip isn't fading in under axe.
    await page.mouse.move(5, 5)
    await expect(page.locator('.tip')).toHaveCount(0)
    const inGrid = tile(page, 'Pick A Database')
    const cardOpen = inGrid.getByRole('button', { name, exact: true })
    await expect(cardOpen).toBeVisible()
    await clean(page, `the cards (${scheme})`)
    await walk(page, inGrid.getByRole('link'), cardOpen, inGrid.getByRole('button', { name: 'Pin Pick A Database', exact: true }))

    await page.goto(`${svc.origin}/pages/plain`)
    const headerOpen = main(page).getByRole('button', { name: 'Open in Claude', exact: true })
    await expect(headerOpen).toBeVisible()
    await clean(page, `the page (${scheme})`)
    await walk(page, main(page).getByRole('button', { name: 'Delete', exact: true }), headerOpen)
    await page.context().close()
  }
})

/** The WCAG contrast ratio of two opaque computed colours, `rgb(r, g, b)`. */
function contrast(a: string, b: string): number {
  const luminance = (colour: string) => {
    const channels = /^rgb\((\d+), (\d+), (\d+)\)$/.exec(colour)?.slice(1)
    if (!channels) throw new Error(`not an opaque colour: ${colour}`)
    const [r, g, b] = channels.map((c) => {
      const v = Number(c) / 255
      return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4
    })
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
  }
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (light! + 0.05) / (dark! + 0.05)
}

test('narrow_top_bar_is_accessible', async ({ browser }) => {
  test.setTimeout(60_000)
  await hook(svc, SESSION, 'start', undefined, undefined, 'local_e2e-a11y')
  await publish(svc, 'shut', 'options', 'Old Question', OPTIONS)
  await patchState(svc, 'shut', { closed: true })
  await publish(svc, 'plain', 'checks', 'Build Checks')
  await publish(svc, 'ask', 'options', 'Pick A Database', OPTIONS)
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme, viewport: { width: 375, height: 900 } })
    const page = await context.newPage()
    // The live connection stays down, so the bar shows its status.
    await page.route('**/api/events', (route) => route.abort())
    await pair(page, svc, '/')
    const header = page.getByRole('banner')
    const status = header.getByRole('img', { name: 'Reconnecting…' })
    await expect(status).toBeVisible()

    for (const layout of ['List', 'Cards'] as const) {
      await layoutButton(page, layout).click()
      await page.mouse.move(5, 5)
      await expect(page.locator('.tip')).toHaveCount(0)
      await expect((layout === 'List' ? row : tile)(page, 'Pick A Database')).toBeVisible()
      for (const width of [375, 320]) {
        await page.setViewportSize({ width, height: 900 })
        await clean(page, `the page list as ${layout} at ${width} (${scheme})`)
      }
    }

    // Axe doesn't check focus rings: each is drawn, and stands out from the bar.
    const bar = await header.evaluate((el) => getComputedStyle(el).backgroundColor)
    await header.getByRole('link', { name: 'Agent Office' }).focus()
    for (const stop of [...(await header.getByRole('navigation').getByRole('link').all()), status]) {
      await tabTo(page, stop, 1)
      const ring = await stop.evaluate((el) => getComputedStyle(el).outlineColor)
      expect(contrast(ring, bar), `ring against the bar on ${String(stop)} (${scheme})`).toBeGreaterThanOrEqual(3)
    }
    await context.close()
  }
})

test('a11y_mockups_light_and_dark', async ({ browser }) => {
  const [red, green, blue] = [
    await addAsset(svc, pngBytes(900, 300, [200, 30, 30, 255])),
    await addAsset(svc, pngBytes(60, 40, [30, 160, 60, 255])),
    await addAsset(svc, pngBytes(60, 40, [40, 80, 210, 255])),
  ]
  const frames = [{ asset: red, alt: 'A red panel', label: 'Before' }, { asset: green, alt: 'A green panel', label: 'After' }]
  await publish(svc, 'shots', 'options', 'Pick A Layout', {
    questions: [{ id: 'q', title: 'Layout', options: [{ id: 'a', name: 'Wide', images: frames }, { id: 'b', name: 'Narrow', images: [frames[1]] }, { id: 'c', name: 'Gone', images: [{ asset: blue, alt: 'A blue panel' }] }] }],
  })
  await publish(svc, 'asks', 'decisions', 'Decide', { asks: [{ id: 'a', name: 'Rename it', change: 'As shown.', reason: 'It reads better.', ifRejected: 'The name stays.', images: frames }] })
  await publish(svc, 'figures', 'blocks', 'Figures', {
    blocks: [
      { type: 'image', caption: 'The new panel', images: frames },
      { type: 'image', images: [frames[1]] },
      { type: 'image', caption: 'The lost panel', images: [{ asset: blue, alt: 'A blue panel' }] },
    ],
  })
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const page = await context.newPage()
    await page.route(`**/assets/${blue}`, (route) => route.fulfill({ status: 404, contentType: 'application/json', body: '{"code":"not_found","detail":"not_found"}' }))
    await pair(page, svc, '/')
    const drawn = (count: number) => expect(main(page).locator('canvas[data-ao-mockup="drawn"]')).toHaveCount(count)
    const view = page.locator('dialog.mockup-view[open]')

    await page.goto(`${svc.origin}/pages/shots`)
    await drawn(2)
    await expect(main(page).getByText('Mock-up no longer kept')).toBeVisible()
    await check(page, `options with thumbnails (${scheme})`)
    await main(page).getByRole('button', { name: 'Enlarge mock-up of Wide' }).click()
    // The canvas is an image named by its `alt`, which is the caption on screen.
    await expect(view.getByRole('img', { name: 'A red panel', exact: true })).toBeVisible()
    const pick = view.getByRole('button', { name: 'Pick This' })
    await expect(pick).toHaveAttribute('aria-pressed', 'false')
    await check(page, `the full-size view (${scheme})`)
    await pick.click()
    await expect(pick).toHaveAttribute('aria-pressed', 'true')
    await check(page, `the full-size view, picked (${scheme})`)

    await page.goto(`${svc.origin}/pages/asks`)
    await drawn(1)
    await check(page, `asks with thumbnails (${scheme})`)

    await page.goto(`${svc.origin}/pages/figures`)
    await drawn(2)
    await expect(main(page).getByText('Mock-up no longer kept')).toBeVisible()
    await expect(main(page).getByRole('figure', { name: 'The new panel' })).toBeVisible()
    await check(page, `image blocks (${scheme})`)
    await main(page).getByRole('button', { name: 'Enlarge mock-up of The new panel' }).click()
    await expect(view.getByRole('img', { name: 'A red panel', exact: true })).toBeVisible()
    await check(page, `an image block's full-size view (${scheme})`)
    await context.close()
  }
})

test('a11y_decision_and_draft_cards_light_and_dark', async ({ browser }) => {
  await publish(svc, 'calls', 'decisions', 'Two Calls', {
    asks: [
      { id: 'x', name: 'Delete X', kind: 'Live Write', change: 'Delete `x`.', reason: 'Nothing uses it.', ifRejected: 'It stays.', risk: 'It is gone for good.' },
      {
        id: 'y',
        name: 'Take the Upgrade?',
        change: 'Version 5 is out.',
        choices: [
          { name: 'Leave It Out', effect: 'We stay on `version 4`.', recommended: true, why: 'It would break your **older** iPad.' },
          { name: 'Merge It', effect: 'Version 5 goes in.' },
        ],
      },
    ],
  })
  await publish(svc, 'texts', 'draft', 'Two Texts', {
    drafts: [
      { id: 'a', target: 'Comment', name: 'To Post', text: 'Words.', why: 'It answers the question.', recommend: 'approve' },
      { id: 'b', target: 'Comment', name: 'To Skip', text: 'Words.', why: 'It only matters later.', recommend: 'skip' },
    ],
  })
  for (const scheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ bypassCSP: true, colorScheme: scheme })
    const page = await context.newPage()
    await pair(page, svc, '/pages/calls')
    await expect(main(page).locator('.tag.recommended')).toHaveCount(2)
    await check(page, `both kinds of decision (${scheme})`)
    // Each kind is one group, named for its ask, and its picked look passes too.
    await page.getByRole('group', { name: 'Decision on Delete X' }).getByRole('radio', { name: 'Approve Recommended', exact: true }).check()
    await page.getByRole('group', { name: 'Decision on Take the Upgrade?' }).getByRole('radio', { name: 'Leave It Out', exact: true }).check()
    await check(page, `both kinds of decision, picked (${scheme})`)

    await page.goto(`${svc.origin}/pages/texts`)
    await expect(main(page).locator('.tag.recommended')).toHaveCount(2)
    await check(page, `drafts with a verdict recommended (${scheme})`)
    await page.getByRole('group', { name: 'Verdict on To Skip' }).getByRole('radio', { name: 'Skip Recommended', exact: true }).check()
    await check(page, `drafts with a verdict picked (${scheme})`)
    await context.close()
  }
})

test('image_block_works_from_keyboard', async ({ page }) => {
  const [red, green] = [await addAsset(svc, pngBytes(60, 40, [200, 30, 30, 255])), await addAsset(svc, pngBytes(60, 40, [30, 160, 60, 255]))]
  await publish(svc, 'figures', 'blocks', 'Figures', {
    blocks: [{ type: 'image', caption: 'The panel', images: [{ asset: red, alt: 'Red', label: 'Before' }, { asset: green, alt: 'Green', label: 'After' }] }],
  })
  await pair(page, svc, '/pages/figures')
  await expect(main(page).locator('canvas[data-ao-mockup="drawn"]')).toHaveCount(1)
  const enlarge = main(page).getByRole('button', { name: 'Enlarge mock-up of The panel', exact: true })
  const frames = main(page).getByRole('group', { name: 'Frames of The panel' })
  await page.getByRole('heading', { level: 1 }).focus()
  await tabTo(page, enlarge)
  await tabTo(page, frames.getByRole('button', { name: 'Before' }), 1)
  await tabTo(page, frames.getByRole('button', { name: 'After' }), 1)
  await page.keyboard.press('Space')
  await expect(frames.getByRole('button', { name: 'After' })).toHaveAttribute('aria-pressed', 'true')
  await expect(enlarge).toHaveAccessibleDescription('Green')
  await enlarge.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog', { name: 'The panel', exact: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(enlarge).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
})

test('mockup_view_works_from_keyboard', async ({ page }) => {
  const [red, green] = [await addAsset(svc, pngBytes(60, 40, [200, 30, 30, 255])), await addAsset(svc, pngBytes(60, 40, [30, 160, 60, 255]))]
  await publish(svc, 'shots', 'options', 'Pick A Layout', {
    questions: [
      {
        id: 'q',
        title: 'Layout',
        options: [
          { id: 'a', name: 'Wide', images: [{ asset: red, alt: 'Red', label: 'Before' }, { asset: green, alt: 'Green', label: 'After' }] },
          { id: 'b', name: 'Narrow', images: [{ asset: green, alt: 'Green' }] },
        ],
      },
    ],
  })
  await pair(page, svc, '/pages/shots')
  const thumb = (name: string) => main(page).getByRole('button', { name: `Enlarge mock-up of ${name}`, exact: true })
  const view = (name: string) => page.getByRole('dialog', { name, exact: true })
  const marked = async (el: Locator) => expect(await el.evaluate((e) => e.closest('[data-ao-ui]') !== null)).toBe(true)
  await expect(main(page).locator('canvas[data-ao-mockup="drawn"]')).toHaveCount(2)

  await page.getByRole('heading', { level: 1 }).focus()
  await tabTo(page, thumb('Wide'))
  await expect(thumb('Wide')).toHaveAccessibleDescription('Red 2 frames')
  await marked(main(page).getByText('2 frames', { exact: true }))
  await page.keyboard.press('Enter')
  await expect(view('Wide')).toBeVisible()
  await expect(view('Wide').getByRole('button', { name: 'Close' })).toBeFocused()
  expect(await focusMark(page)).toBe('ok')

  await page.keyboard.press('ArrowRight')
  await expect(view('Narrow')).toBeVisible()
  await marked(view('Narrow').locator('.mockup-place'))
  await marked(view('Narrow').locator('[aria-live="polite"]'))
  const pick = view('Narrow').getByRole('button', { name: 'Pick This' })
  await tabTo(page, pick, 5)
  await expect(pick).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.press('Space')
  await expect(pick).toHaveAttribute('aria-pressed', 'true')
  await expect(pick).toBeFocused()
  // On round the view: every control shows its focus mark and is marked as interface text.
  for (const name of ['Next', 'Close', 'Previous', 'Pick This']) {
    await tabTo(page, view('Narrow').getByRole('button', { name, exact: true }), 1)
    await marked(page.locator(':focus'))
  }
  await page.keyboard.press('Escape')
  await expect(page.locator('dialog.mockup-view[open]')).toHaveCount(0)
  await expect(thumb('Narrow')).toBeFocused()
  expect(await focusMark(page)).toBe('ok')
  await expect(page.getByRole('radio', { name: 'Narrow' })).toBeChecked()
})

test('not_listening_is_accessible', async ({ browser }) => {
  test.setTimeout(60_000)
  // Checks pages: a question page's cards skip a heading level, which axe rates moderate.
  await publish(svc, 'quiet', 'checks', 'Quiet Checks')
  await publish(svc, 'stuck', 'checks', 'Stuck Checks')
  const sent = await socket(svc, 'POST', '/answers', {
    page: 'stuck',
    version: 1,
    kind: 'message',
    client_id: 'e2e-a11y-stuck',
    data: { text: 'Go ahead' },
  })
  expect(sent.status).toBe(200)
  const pages = [
    { id: 'quiet', title: 'Quiet Checks', name: 'Agent idle, not listening', words: 'Idle, not listening' },
    { id: 'stuck', title: 'Stuck Checks', name: 'Agent not listening, answer not delivered', words: 'Not listening, answer not delivered' },
  ]

  for (const scheme of ['light', 'dark'] as const) {
    const { page, listed } = await openTab(browser, scheme)
    listed()
    await expect(row(page, 'Quiet Checks')).toBeVisible()
    // Past the 10 s after which an idle session with no wait reads not listening.
    await page.clock.install()
    await page.reload()
    await page.clock.fastForward(11_000)
    for (const { title, name } of pages) await expect(row(page, title).getByRole('img', { name, exact: true })).toBeVisible()
    await clean(page, `the list (${scheme})`)

    for (const { title, words } of pages) {
      await row(page, title).locator('.row-age').hover()
      const opened = card(page, title)
      await expect(opened.locator('.agent-dot')).toContainText(words)
      await expect(opened.locator('.preview-canvas')).toBeVisible()
      await clean(page, `the page card of ${title} (${scheme})`)
      await page.mouse.move(5, 5)
      await expect(opened).toHaveCount(0)
    }

    await layoutButton(page, 'Cards').click()
    await page.mouse.move(5, 5)
    await expect(page.locator('.tip')).toHaveCount(0)
    for (const { title, name } of pages) await expect(tile(page, title).getByRole('img', { name, exact: true })).toBeVisible()
    await clean(page, `the cards (${scheme})`)

    for (const { id, title, words } of pages) {
      await page.goto(`${svc.origin}/pages/${id}`)
      await expect(page.locator('.page-head .agent-dot')).toHaveText(words)
      await clean(page, `the page ${title} (${scheme})`)
    }
    await page.context().close()
  }
})

test('a11y_rewriting_light_and_dark', async ({ browser }) => {
  test.setTimeout(60_000)
  await publishFixture(svc, 'redo', fixture('plan'), 'Rewritten Plan')
  await patchState(svc, 'redo', { rewriting: true, status: 'Splitting step 2 in two, as you asked.' })
  await publish(svc, 'report', 'report', 'Rewritten Report', { format: 'markdown', body: 'Three things were found.' })
  await patchState(svc, 'report', { rewriting: true, status: 'Adding the numbers you asked for.' })

  for (const scheme of ['light', 'dark'] as const) {
    const { page, listed } = await openTab(browser, scheme)
    listed()
    await expect(row(page, 'Rewritten Plan').locator('.row-state')).toHaveText('Rewriting')
    await check(page, `the list (${scheme})`, LIST_RULES)
    await layoutButton(page, 'Cards').click()
    await page.mouse.move(5, 5)
    await expect(page.locator('.tip')).toHaveCount(0)
    await expect(tile(page, 'Rewritten Plan').locator('.tile-state')).toHaveText('Rewriting')
    await check(page, `the cards (${scheme})`, LIST_RULES)
    for (const [id, title] of [['redo', 'Rewritten Plan'], ['report', 'Rewritten Report']] as const) {
      await page.goto(`${svc.origin}/pages/${id}`)
      await expect(page.getByRole('heading', { level: 1 })).toHaveText(title)
      await expect(main(page).getByRole('status').filter({ hasText: 'The agent is rewriting this page.' })).toBeVisible()
      await check(page, `${title} (${scheme})`)
    }
    await page.context().close()
  }
})

test('type_notice_and_kept_text_pass_axe', async ({ browser }) => {
  test.setTimeout(60_000)
  const long = 'Keep the old one until the new one has run for a week, then let it go. '.repeat(6)
  const became = [
    ['blocks', { summary: 'Now a form.', blocks: [{ type: 'toggle', id: 'ship', label: 'Ship It', default: true }] }],
    ['report', { format: 'markdown', body: 'Three things were found.' }],
  ] as const
  for (const scheme of ['light', 'dark'] as const) {
    const { page, listed } = await openTab(browser, scheme)
    listed()
    for (const width of [1280, 320]) {
      for (const [type, data] of became) {
        const id = `${type}-${scheme}-${width}`
        await page.setViewportSize({ width, height: 800 })
        await publish(svc, id, 'options', 'Pick a Database', OPTIONS)
        await page.goto(`${svc.origin}/pages/${id}`)
        await page.getByRole('radio', { name: 'Other', exact: true }).check()
        await page.getByRole('textbox', { name: 'Other answer for Database' }).fill(`https://example.com/${'a-long-address/'.repeat(8)}`)
        await page.getByRole('textbox', { name: 'Note', exact: true }).fill(long)
        await publish(svc, id, type, 'Pick a Database', data)
        const line = main(page).locator('.type-line')
        await expect(line).toContainText(/^The agent changed this page from Options to (Blocks|Report)\./)
        await expect(line.getByRole('button', { name: 'Got It', exact: true })).toBeVisible()
        await expect(main(page).locator('.kept-text li')).toHaveCount(2)
        await clean(page, id)
        // With a text's tooltip showing too.
        await main(page).locator('.kept-words').first().hover()
        await expect(main(page).locator('.kept-text .tip')).toBeVisible()
        await clean(page, `${id}, with the tooltip`)
        expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), `${id} scrolls sideways`).toBeLessThanOrEqual(0)
        await page.mouse.move(0, 0)
      }
    }
    // By keyboard: Got It, then each text's icon and Dismiss.
    await main(page).getByRole('button', { name: 'Got It', exact: true }).focus()
    await page.keyboard.press('Enter')
    await expect(main(page).locator('h1')).toBeFocused()
    await tabTo(page, main(page).getByRole('button', { name: 'Dismiss', exact: true }))
    expect(await focusMark(page)).toBe('ok')
    await tabTo(page, main(page).getByRole('button', { name: 'Copy Page note', exact: true }))
    expect(await focusMark(page)).toBe('ok')
    await page.context().close()
  }
})
