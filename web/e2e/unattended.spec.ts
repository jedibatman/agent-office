import { mkdirSync, readFileSync, readdirSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { type Page, expect, test } from '@playwright/test'
import {
  FAKE_CLAUDE,
  FAKE_OSASCRIPT,
  SESSION,
  type Service,
  cli,
  pair,
  publish,
  socket,
  startService,
  stopService,
} from './harness'

// Every test here runs the fake dialog and the fake `claude` (groups 5 and
// 6) through the debug build's test hooks: no real dialog shows and no
// real `claude` starts.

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
        // Long enough that a run stopped from the page is still open, its
        // process ignoring SIGTERM, while the page reads again after Stop.
        AGENT_OFFICE_RUN_GRACE_MS: '3000',
        AGENT_OFFICE_RUN_RENEW_MS: '1000',
        CLAUDE_PROJECT_DIR: '',
      }
    },
  })
})

test.afterEach(async () => {
  // A fake run this test started and that is still going: end its group.
  for (const pgid of fakeGroups()) {
    try {
      process.kill(-pgid, 'SIGKILL')
    } catch {
      // Already gone.
    }
  }
  await stopService(svc)
})

const CONFIRMING = 'Confirm in the dialog on your Mac'
const NOT_ON = 'Not turned on'
const MARK = 'Unattended reopen requested'
const OFF_HINT = '(off in Settings)'
const STOP_ASK = 'Stop this run? The answers it started with, and any still waiting for this session, are set aside.'

const settingState = (page: Page) => page.locator('.setting-state')
const settingResult = (page: Page) => page.locator('.setting-result')
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const pageHead = (page: Page) => page.locator('.page-head')
const banner = (page: Page) => page.locator('.run-banner')
const stopStep = (page: Page) => page.getByRole('alertdialog', { name: 'Stop this run?' })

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

function groupAlive(pgid: number): boolean {
  try {
    process.kill(-pgid, 0)
    return true
  } catch {
    return false
  }
}

/** `GET /api/settings` as the paired browser sends it. */
function readSetting(page: Page): Promise<boolean> {
  return page.evaluate(async () => {
    const res = await fetch('/api/settings', { headers: { 'X-Agent-Office': '1' }, credentials: 'same-origin' })
    return ((await res.json()) as { unattended: { on: boolean } }).unattended.on
  })
}

/** Marks the document, so a later check can tell it was never reloaded. */
async function mark(page: Page): Promise<void> {
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })
}

const stillMarked = (page: Page) => page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark === 1)

test('settings_view_turns_unattended_on_and_off', async ({ page, context }) => {
  await pair(page, svc, '/')
  // Linked from the header.
  await page.getByRole('banner').getByRole('link', { name: 'Settings', exact: true }).click()
  await expect(page).toHaveURL(`${svc.origin}/settings`)
  await expect(settingState(page)).toHaveText('Off')

  const other = await context.newPage()
  await other.goto(`${svc.origin}/settings`)
  await expect(settingState(other)).toHaveText('Off')

  // The fake dialog waits a second, then answers Turn On.
  dialogMode('slow 1')
  await button(page, 'Turn On').click()
  await expect(settingResult(page)).toHaveText(CONFIRMING)
  await expect(settingResult(page)).toHaveText('On')
  await expect(settingState(page)).toHaveText('On')
  await expect(button(page, 'Turn Off')).toBeVisible()
  await expect(settingState(other)).toHaveText('On')
  expect(await readSetting(page)).toBe(true)
  expect(dialogCount()).toBe(1)

  // Off needs no dialog, and the other tab follows.
  await button(page, 'Turn Off').click()
  await expect(settingState(page)).toHaveText('Off')
  await expect(settingState(other)).toHaveText('Off')
  await expect(button(other, 'Turn On')).toBeVisible()
  expect(await readSetting(page)).toBe(false)
  expect(dialogCount()).toBe(1)

  // A reload reads the setting again.
  await socket(svc, 'POST', '/test-hooks/set-unattended', { on: true })
  await other.reload()
  await expect(settingState(other)).toHaveText('On')
})

test('settings_view_shows_not_turned_on', async ({ page }) => {
  await pair(page, svc, '/settings')
  await expect(settingState(page)).toHaveText('Off')
  dialogMode('cancel')
  await button(page, 'Turn On').click()
  await expect(settingResult(page)).toHaveText(NOT_ON)
  await expect(settingState(page)).toHaveText('Off')
  await expect(button(page, 'Turn On')).toBeVisible()
  expect(await readSetting(page)).toBe(false)
  expect(dialogCount()).toBe(1)
})

test('settings_view_rereads_on_refocus', async ({ page }) => {
  // The event stream never opens, so only a refocus can bring the change in.
  await page.route('**/api/events', () => {
    // Held: never answered.
  })
  await pair(page, svc, '/settings')
  await expect(settingState(page)).toHaveText('Off')
  expect((await socket(svc, 'POST', '/test-hooks/set-unattended', { on: true })).status).toBe(200)
  await page.waitForTimeout(300)
  await expect(settingState(page)).toHaveText('Off')
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
  await expect(settingState(page)).toHaveText('On')
})

test('page_shows_unattended_mark_and_off_hint', async ({ page, context }) => {
  const asked = await cli(
    svc,
    ...['publish', '--id', 'asked', '--type', 'checks', '--title', 'Asked Page', '--data', dataFile()],
    ...['--request-unattended', '--session', SESSION],
  )
  expect(asked.code).toBe(0)
  await publish(svc, 'plain', 'checks', 'Plain Page', {})

  await pair(page, svc, '/pages/plain')
  await expect(page.getByRole('heading', { name: 'Plain Page' })).toBeVisible()
  await expect(pageHead(page)).not.toContainText(MARK)

  await page.goto(`${svc.origin}/pages/asked`)
  await expect(pageHead(page)).toContainText(MARK)
  const hint = pageHead(page).getByRole('link', { name: OFF_HINT, exact: true })
  await expect(hint).toBeVisible()
  await expect(hint).toHaveAttribute('href', '/settings')
  await mark(page)

  // Turned on in another tab: the hint goes, the mark stays, with no reload.
  const other = await context.newPage()
  await other.goto(`${svc.origin}/settings`)
  dialogMode('turn-on')
  await button(other, 'Turn On').click()
  await expect(settingState(other)).toHaveText('On')
  await expect(hint).toHaveCount(0)
  await expect(pageHead(page)).toContainText(MARK)
  expect(await stillMarked(page)).toBe(true)

  // A plain republish drops the request, and the mark with it.
  await publish(svc, 'asked', 'checks', 'Asked Page', {})
  await expect(pageHead(page)).not.toContainText(MARK)
  expect(await stillMarked(page)).toBe(true)
})

let files = 0

function dataFile(): string {
  const file = join(svc.tmp, `data-${files++}.json`)
  writeFileSync(file, '{}')
  return file
}

/**
 * Makes `SESSION` a session the runner may reopen: hook-recorded folder,
 * config dir and PATH, an empty `sessions` folder, and a transcript older
 * than the quiet time.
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
  const hook = await socket(svc, 'POST', '/signals', {
    session: SESSION,
    folder: project,
    records_dir: config,
    signal: 'stop_idle',
    path: '/usr/bin:/bin',
  })
  expect(hook.status).toBe(204)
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

test('run_banner_stop_ends_run', async ({ page }) => {
  await hookedSession()
  // The run ignores SIGTERM: it closes only at the SIGKILL after the grace.
  writeFileSync(join(svc.tmp, 'fake/mode'), 'stubborn 60')
  await pair(page, svc, '/pages/run-page')
  await expect(pageHead(page)).toContainText(MARK)
  await expect(banner(page)).toHaveCount(0)

  const sent = await page.evaluate(async () => {
    const res = await fetch('/api/pages/run-page/answers', {
      method: 'POST',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify({ version: 1, kind: 'message', client_id: 'e2e-run-1', data: { text: 'Do the thing' } }),
    })
    return res.status
  })
  expect(sent).toBe(200)

  // The run opens: the banner shows live, with its start time.
  await expect(banner(page)).toBeVisible({ timeout: 20_000 })
  await expect(banner(page)).toContainText(/^Running unattended since \d{1,2}:\d{2} (am|pm)/)
  await expect.poll(() => fakeGroups().length, { timeout: 20_000 }).toBeGreaterThan(0)
  const pgid = fakeGroups()[0] ?? 0
  expect(pgid).toBeGreaterThan(1)
  expect(groupAlive(pgid)).toBe(true)

  // Stop asks first; Cancel leaves the run going.
  await button(page, 'Stop').click()
  await expect(stopStep(page).getByRole('button', { name: 'Cancel', exact: true })).toBeFocused()
  await expect(stopStep(page)).toContainText(STOP_ASK)
  await stopStep(page).getByRole('button', { name: 'Cancel', exact: true }).click()
  await expect(stopStep(page)).toHaveCount(0)
  await expect(banner(page)).toBeVisible()

  // Notes any moment the banner shows alongside the Stop's result.
  await page.evaluate(() => {
    const w = window as unknown as { __aoBannerAfterStop: boolean }
    w.__aoBannerAfterStop = false
    new MutationObserver(() => {
      if (document.querySelector('.stop-result') && document.querySelector('.run-banner')) w.__aoBannerAfterStop = true
    }).observe(document.body, { childList: true, subtree: true })
  })
  const bannerAfterStop = () =>
    page.evaluate(() => (window as unknown as { __aoBannerAfterStop: boolean }).__aoBannerAfterStop)

  await button(page, 'Stop').click()
  await stopStep(page).getByRole('button', { name: 'Stop Run', exact: true }).click()
  const result = page.locator('.stop-result')
  await expect(result).toHaveText('Stopped. 1 answer set aside.')
  // The run is still open (its group waits for the SIGKILL), yet its banner
  // and Stop button are gone and never come back.
  expect(groupAlive(pgid)).toBe(true)
  expect(await bannerAfterStop()).toBe(false)
  expect(await banner(page).count()).toBe(0)
  await expect(result).toBeFocused()
  await expect(page.getByText('Set Aside: stopped')).toBeVisible()
  await expect.poll(() => groupAlive(pgid), { timeout: 8_000 }).toBe(false)
  await page.waitForTimeout(500)
  await expect(button(page, 'Stop')).toHaveCount(0)
  await expect(banner(page)).toHaveCount(0)
  expect(await bannerAfterStop()).toBe(false)
  await expect(result).toHaveText('Stopped. 1 answer set aside.')
})
