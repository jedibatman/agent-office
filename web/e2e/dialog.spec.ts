import { mkdirSync, readFileSync, readdirSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { type Locator, type Page, expect, test } from '@playwright/test'
import {
  FAKE_CLAUDE,
  FAKE_OSASCRIPT,
  SESSION,
  type Service,
  cli,
  hook,
  pair,
  patchState,
  pin,
  publish,
  socket,
  startService,
  stopService,
} from './harness'

// Confirm steps are modal dialogs (add-visual-identity D12): a backdrop, the
// page behind inert, focus on Cancel, Tab kept inside, Escape and Cancel
// close, a backdrop click does nothing, and focus goes back to the opener (or
// the list view's heading after a row delete). Only the person opens one. The
// Turn On waiting modal (add-visual-identity D15) shows while the fake Mac
// dialog is up. The service runs the fake dialog and the fake `claude`:
// nothing real shows or starts.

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
        AGENT_OFFICE_RUN_CAP_MS: '60000',
        AGENT_OFFICE_RUN_GRACE_MS: '1000',
        AGENT_OFFICE_RUN_RENEW_MS: '1000',
        CLAUDE_PROJECT_DIR: '',
      }
    },
  })
  await hook(svc, SESSION, 'start')
})

test.afterEach(async () => {
  // A fake run a test started and that is still going: end its group.
  for (const pgid of fakeGroups()) {
    try {
      process.kill(-pgid, 'SIGKILL')
    } catch {
      // Already gone.
    }
  }
  await stopService(svc)
})

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}
const OTHER = 'e2e-other-session'
const CONFIRMING = 'Confirm in the dialog on your Mac'

const main = (page: Page) => page.getByRole('main')
const allSection = (page: Page) => main(page).getByRole('region', { name: 'All Pages' })
const listed = (page: Page, title: string) => main(page).getByRole('link', { name: title, exact: true })
const headerDelete = (page: Page) => page.locator('.page-head').getByRole('button', { name: 'Delete', exact: true })
const deleteStep = (page: Page) => page.getByRole('alertdialog', { name: 'Delete this page?' })
const clearStep = (page: Page) => page.getByRole('alertdialog', { name: 'Clear closed pages?' })
const stopStep = (page: Page) => page.getByRole('alertdialog', { name: 'Stop this run?' })
const cancelIn = (step: Locator) => step.getByRole('button', { name: 'Cancel', exact: true })
const viewHeading = (page: Page, name: string) => main(page).getByRole('heading', { level: 1, name, exact: true })
const search = (page: Page) => main(page).getByRole('searchbox', { name: 'Search pages' })

/** Whether `step` is a `<dialog>` shown modally. */
const isModal = (step: Locator) => step.evaluate((el) => el instanceof HTMLDialogElement && el.matches(':modal'))

/** The backdrop's colour, and the `scrim` token as the browser computes it. */
function backdrop(step: Locator): Promise<{ backdrop: string; scrim: string }> {
  return step.evaluate((el) => {
    const probe = document.createElement('div')
    probe.style.backgroundColor = 'var(--ao-scrim)'
    document.body.append(probe)
    const scrim = getComputedStyle(probe).backgroundColor
    probe.remove()
    return { backdrop: getComputedStyle(el, '::backdrop').backgroundColor, scrim }
  })
}

/** Tries to focus `target` behind the dialog; true if it took focus. */
const takesFocus = (target: Locator) =>
  target.evaluate((el) => {
    ;(el as HTMLElement).focus()
    return document.activeElement === el
  })

/** Checks `step` is open as a modal over a `scrim` backdrop, with focus on its Cancel. */
async function expectModal(step: Locator): Promise<void> {
  await expect(step).toBeVisible()
  expect(await isModal(step)).toBe(true)
  const { backdrop: colour, scrim } = await backdrop(step)
  expect(colour).toBe(scrim)
  expect(colour).not.toBe('rgba(0, 0, 0, 0)')
  await expect(cancelIn(step)).toBeFocused()
}

/** The text the dialog's `aria-describedby` points at, or '' when it points nowhere. */
const description = (step: Locator) =>
  step.evaluate((el) =>
    (el.getAttribute('aria-describedby') ?? '')
      .split(/\s+/)
      .filter(Boolean)
      .map((id) => document.getElementById(id)?.textContent ?? '')
      .join(' '),
  )

/** Sends the run page's first message from the browser, which opens a run. */
async function startRun(page: Page): Promise<void> {
  const sent = await page.evaluate(async () => {
    const res = await fetch('/api/pages/run-page/answers', {
      method: 'POST',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify({ version: 1, kind: 'message', client_id: 'e2e-dialog-run', data: { text: 'Do the thing' } }),
    })
    return res.status
  })
  expect(sent).toBe(200)
}

/** Deletes `id` as `SESSION`'s agent would. */
async function agentDelete(id: string): Promise<void> {
  expect((await cli(svc, 'delete', id, '--session', SESSION)).code).toBe(0)
}

test('delete_confirm_is_modal_with_backdrop', async ({ page }) => {
  await publish(svc, 'doomed', 'options', 'Doomed Page', OPTIONS)
  await pair(page, svc, '/pages/doomed')
  await headerDelete(page).click()
  await expectModal(deleteStep(page))
  // The page behind is inert: its controls take no focus, and Cancel keeps it.
  expect(await takesFocus(headerDelete(page))).toBe(false)
  expect(await takesFocus(page.getByRole('radio', { name: 'MySQL', exact: true }))).toBe(false)
  await expect(cancelIn(deleteStep(page))).toBeFocused()
})

test('confirm_traps_focus_and_returns_it', async ({ page }) => {
  await publish(svc, 'doomed', 'options', 'Doomed Page', OPTIONS)
  await pair(page, svc, '/pages/doomed')
  await headerDelete(page).focus()
  await page.keyboard.press('Enter')
  const step = deleteStep(page)
  await expect(cancelIn(step)).toBeFocused()
  const confirm = step.getByRole('button', { name: 'Delete', exact: true })
  await page.keyboard.press('Tab')
  await expect(confirm).toBeFocused()
  // Past the last control: back to the first, and Shift-Tab goes the other way.
  await page.keyboard.press('Tab')
  await expect(cancelIn(step)).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  await expect(confirm).toBeFocused()
  // Focus dropped to the body (a button disabled while busy does that): Tab comes back in at either end.
  const drop = () => page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  await drop()
  await page.keyboard.press('Tab')
  await expect(cancelIn(step)).toBeFocused()
  await drop()
  await page.keyboard.press('Shift+Tab')
  await expect(confirm).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(step).toHaveCount(0)
  await expect(headerDelete(page)).toBeFocused()

  // Cancel closes it too, from a click, and focus goes back the same way.
  await headerDelete(page).click()
  await expect(cancelIn(step)).toBeFocused()
  await cancelIn(step).click()
  await expect(step).toHaveCount(0)
  await expect(headerDelete(page)).toBeFocused()
  await expect(page).toHaveURL(`${svc.origin}/pages/doomed`)
})

test('row_delete_and_clear_closed_are_modal', async ({ page }) => {
  await publish(svc, 'doomed', 'checks', 'Doomed Page')
  await publish(svc, 'kept', 'checks', 'Kept Page')
  await publish(svc, 'old', 'options', 'Old Question', OPTIONS)
  await patchState(svc, 'old', { closed: true })
  await publish(svc, 'asks', 'options', 'Asking Page', OPTIONS)
  await pair(page, svc, '/')

  // A row's Delete, in the page list: the heading takes focus after.
  await allSection(page).getByRole('button', { name: 'Delete Doomed Page', exact: true }).click()
  await expectModal(deleteStep(page))
  expect(await takesFocus(search(page))).toBe(false)
  await deleteStep(page).getByRole('button', { name: 'Delete', exact: true }).click()
  await expect(deleteStep(page)).toHaveCount(0)
  await expect(viewHeading(page, 'Pages')).toBeFocused()
  await page.mouse.move(5, 5)
  await expect(listed(page, 'Doomed Page')).toHaveCount(0)
  await expect(listed(page, 'Kept Page')).toBeVisible()

  // Clear Closed Pages: its result line takes focus, as before.
  await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
  await expectModal(clearStep(page))
  await clearStep(page).getByRole('button', { name: 'Delete Pages' }).click()
  await expect(clearStep(page)).toHaveCount(0)
  await expect(main(page).locator('.clear-result')).toBeFocused()
  await expect(main(page).getByText('Deleted 1 page.')).toBeVisible()

  // A row's Delete in Waiting on You: that view's heading takes focus.
  await page.goto(`${svc.origin}/waiting`)
  await main(page).getByRole('button', { name: 'Delete Asking Page', exact: true }).click()
  await expectModal(deleteStep(page))
  await deleteStep(page).getByRole('button', { name: 'Delete', exact: true }).click()
  await expect(deleteStep(page)).toHaveCount(0)
  await expect(viewHeading(page, 'Waiting on You')).toBeFocused()
  expect((await socket(svc, 'GET', '/pages/asks')).status).toBe(404)
  expect(page.url()).toBe(`${svc.origin}/waiting`)
})

test('row_delete_shows_page_deleted_meanwhile', async ({ page }) => {
  await publish(svc, 'going', 'checks', 'Going Page')
  await publish(svc, 'kept', 'checks', 'Kept Page')
  await pair(page, svc, '/')
  await allSection(page).getByRole('button', { name: 'Delete Going Page', exact: true }).click()
  const step = deleteStep(page)
  await expect(step).toContainText("This can't be undone.")

  // The agent deletes the page while the step is open: it says so, with one Close.
  await agentDelete('going')
  await expect(step).toContainText('This page was deleted, or never existed.')
  await expect(step.getByRole('button')).toHaveText(['Close'])
  await step.getByRole('button', { name: 'Close', exact: true }).click()
  await expect(step).toHaveCount(0)
  await expect(viewHeading(page, 'Pages')).toBeFocused()
})

test('stop_confirm_is_modal', async ({ page }) => {
  await hookedSession()
  // The run ignores SIGTERM, so it stays open for the whole test.
  writeFileSync(join(svc.tmp, 'fake/mode'), 'stubborn 60')
  await pair(page, svc, '/pages/run-page')
  const sent = await page.evaluate(async () => {
    const res = await fetch('/api/pages/run-page/answers', {
      method: 'POST',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify({ version: 1, kind: 'message', client_id: 'e2e-dialog-run', data: { text: 'Do the thing' } }),
    })
    return res.status
  })
  expect(sent).toBe(200)
  const banner = page.locator('.run-banner')
  await expect(banner).toBeVisible({ timeout: 20_000 })

  const stop = banner.getByRole('button', { name: 'Stop', exact: true })
  await stop.click()
  await expectModal(stopStep(page))
  expect(await takesFocus(headerDelete(page))).toBe(false)
  await page.keyboard.press('Escape')
  await expect(stopStep(page)).toHaveCount(0)
  await expect(stop).toBeFocused()
  await expect(banner).toBeVisible()
})

test('no_event_opens_a_dialog', async ({ page, context }) => {
  await publish(svc, 'doomed', 'checks', 'Doomed Page')
  await publish(svc, 'pinned', 'checks', 'Pin Me')
  await hook(svc, OTHER, 'start', '/u/repos/beta')
  await pair(page, svc, '/')
  const other = await context.newPage()
  await other.goto(svc.origin)
  await expect(listed(other, 'Pin Me')).toBeVisible()

  await search(page).focus()
  await page.mouse.move(5, 5)
  const opened = () =>
    page.evaluate(
      () => document.querySelectorAll('dialog[open], [role="dialog"]:not(dialog), [role="alertdialog"]:not(dialog)').length,
    )
  expect(await opened()).toBe(0)

  // Another session publishes a page that starts waiting.
  await publish(svc, 'asks', 'options', 'Other Question', OPTIONS, undefined, OTHER)
  await expect(listed(page, 'Other Question').first()).toBeVisible()
  // A page is deleted.
  await agentDelete('doomed')
  await expect(listed(page, 'Doomed Page')).toHaveCount(0)
  // One is pinned in a second tab.
  await pin(other, 'pinned', true)
  await expect(allSection(page).locator('.row-title').first()).toHaveText('Pin Me')

  await page.waitForTimeout(300)
  expect(await opened()).toBe(0)
  await expect(search(page)).toBeFocused()
  expect(page.url()).toBe(`${svc.origin}/`)
})

test('backdrop_click_keeps_confirm_open', async ({ page }) => {
  await publish(svc, 'doomed', 'options', 'Doomed Page', OPTIONS)
  await pair(page, svc, '/pages/doomed')
  await headerDelete(page).click()
  const step = deleteStep(page)
  await expect(cancelIn(step)).toBeFocused()
  // Top left, over the top bar: the backdrop covers it.
  await page.mouse.click(5, 5)
  await page.waitForTimeout(300)
  await expect(step).toBeVisible()
  expect(await isModal(step)).toBe(true)
  await expect(cancelIn(step)).toBeFocused()
  await expect(page).toHaveURL(`${svc.origin}/pages/doomed`)
  expect((await socket(svc, 'GET', '/pages/doomed')).status).toBe(200)
})

test('turn_on_shows_waiting_modal_while_mac_dialog_is_up', async ({ page }) => {
  await pair(page, svc, '/settings')
  const state = page.locator('.setting-state')
  const waiting = page.getByRole('dialog', { name: 'Confirm on your Mac' })
  await expect(state).toHaveText('Off')

  // The fake Mac dialog waits, then answers Turn On: the modal shows until the request returns.
  dialogMode('slow 2')
  await page.getByRole('button', { name: 'Turn On', exact: true }).click()
  await expect(waiting).toBeVisible()
  expect(await isModal(waiting)).toBe(true)
  await expect(waiting).toContainText(CONFIRMING)
  await expect(waiting.getByRole('button', { name: 'Close', exact: true })).toBeFocused()
  await expect(waiting).toHaveCount(0, { timeout: 10_000 })
  await expect(state).toHaveText('On')
  await expect(page.locator('.setting-result')).toHaveText('On')

  // Its Close dismisses only the browser modal: the Mac dialog still decides.
  await page.getByRole('button', { name: 'Turn Off', exact: true }).click()
  await expect(state).toHaveText('Off')
  dialogMode('slow 3')
  await page.getByRole('button', { name: 'Turn On', exact: true }).click()
  await expect(waiting).toBeVisible()
  await waiting.getByRole('button', { name: 'Close', exact: true }).click()
  await expect(waiting).toHaveCount(0)
  await expect(page.locator('.setting-result')).toHaveText(CONFIRMING)
  await expect(state).toHaveText('Off')
  await expect(state).toHaveText('On', { timeout: 10_000 })
  await expect(page.locator('.setting-result')).toHaveText('On')
  await expect(waiting).toHaveCount(0)
  expect(dialogCount()).toBe(2)
})

/** Sets what the fake dialog does next (see `fake-osascript.sh`). */
function dialogMode(mode: string): void {
  writeFileSync(join(svc.tmp, 'dialog.mode'), mode)
}

/** How many dialogs the service has run. */
function dialogCount(): number {
  try {
    return readFileSync(join(svc.tmp, 'dialog.log'), 'utf8').split('\n').filter(Boolean).length
  } catch {
    return 0
  }
}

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
 * for unattended reopen.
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
}

test('confirm_dialogs_describe_their_warning', async ({ page }) => {
  const version = await publish(svc, 'doomed', 'options', 'Doomed Page', OPTIONS)
  const held = await socket(svc, 'POST', '/answers', {
    page: 'doomed',
    version,
    kind: 'message',
    client_id: 'e2e-dialog-held',
    data: { text: 'Held' },
  })
  expect(held.status).toBeLessThan(300)
  await publish(svc, 'old', 'options', 'Old Page', OPTIONS)
  await patchState(svc, 'old', { closed: true })

  // The page's own Delete: the warning and the discarded answer are its description.
  await pair(page, svc, '/pages/doomed')
  await headerDelete(page).click()
  await expect(cancelIn(deleteStep(page))).toBeFocused()
  await expect(deleteStep(page)).toContainText("It'll be discarded.")
  let text = await description(deleteStep(page))
  expect(text).toContain("This can't be undone.")
  expect(text).toContain("It'll be discarded.")
  await page.keyboard.press('Escape')

  // A row's Delete names its page, in its description too.
  await page.goto(`${svc.origin}/`)
  await allSection(page).getByRole('button', { name: 'Delete Doomed Page', exact: true }).click()
  await expect(cancelIn(deleteStep(page))).toBeFocused()
  await expect(deleteStep(page).locator('.confirm-subject')).toHaveText('Doomed Page')
  await expect(deleteStep(page)).toContainText("This can't be undone.")
  text = await description(deleteStep(page))
  expect(text).toContain('Doomed Page')
  expect(text).toContain("This can't be undone.")
  expect(text).toContain("It'll be discarded.")
  await page.keyboard.press('Escape')

  // Clear Closed Pages.
  await main(page).getByRole('button', { name: 'Clear Closed Pages' }).click()
  await expect(cancelIn(clearStep(page))).toBeFocused()
  expect(await description(clearStep(page))).toContain("This page will be deleted. This can't be undone.")
})

test('stop_confirm_says_when_the_run_ends_under_it', async ({ page }) => {
  await hookedSession()
  writeFileSync(join(svc.tmp, 'fake/mode'), 'sleep 60')
  await pair(page, svc, '/pages/run-page')
  await startRun(page)
  const banner = page.locator('.run-banner')
  await expect(banner).toBeVisible({ timeout: 20_000 })
  await expect.poll(() => fakeGroups().length, { timeout: 20_000 }).toBeGreaterThan(0)

  await banner.getByRole('button', { name: 'Stop', exact: true }).click()
  const step = stopStep(page)
  await expectModal(step)

  // The run ends by itself while the step is open: it stays, and says so, with one Close.
  for (const pgid of fakeGroups()) {
    try {
      process.kill(-pgid, 'SIGKILL')
    } catch {
      // Already gone.
    }
  }
  await expect(banner).toHaveCount(0, { timeout: 10_000 })
  await expect(step).toBeVisible()
  expect(await isModal(step)).toBe(true)
  await expect(step).toContainText('This run has already ended.')
  await expect(step.getByRole('button')).toHaveText(['Close'])
  await expect(step.getByRole('button', { name: 'Close', exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(step).toHaveCount(0)
  // Stop is gone: focus goes to the page's heading.
  await expect(page.getByRole('heading', { level: 1, name: 'Run Page' })).toBeFocused()
})

test('delete_confirm_says_when_the_page_is_replaced', async ({ page }) => {
  await publish(svc, 'doomed', 'options', 'Doomed Page', OPTIONS)
  await pair(page, svc, '/pages/doomed')
  await headerDelete(page).click()
  const step = deleteStep(page)
  await expect(cancelIn(step)).toBeFocused()
  await expect(step.getByRole('button', { name: 'Delete', exact: true })).toBeEnabled()

  // The agent deletes the page and publishes the id again; the view reads only the new one.
  let open!: () => void
  const gate = new Promise<void>((resolve) => (open = resolve))
  await page.route('**/api/pages/doomed', async (route) => {
    await gate
    await route.continue()
  })
  await agentDelete('doomed')
  await publish(svc, 'doomed', 'options', 'New Page Same Id', OPTIONS)
  open()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('New Page Same Id')

  // The step stays, says so, and offers only Close; focus stays in it.
  await expect(step).toBeVisible()
  await expect(step).toContainText('This page was replaced')
  await expect(step.getByRole('button')).toHaveText(['Close'])
  await expect(step.getByRole('button', { name: 'Close', exact: true })).toBeFocused()
  await step.getByRole('button', { name: 'Close', exact: true }).click()
  await expect(step).toHaveCount(0)
  await expect(headerDelete(page)).toBeFocused()
  expect((await socket(svc, 'GET', '/pages/doomed')).status).toBe(200)
})
