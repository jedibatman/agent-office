import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, fixture, pair, patchState, publish, publishFixture, startService, stopService } from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

interface Taken {
  page: string
  version: number
  kind: string
  data: unknown
  by_person: boolean
}

/** Takes every held answer for `SESSION`, as its agent would. */
async function take(): Promise<Taken[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((l) => l.trim() !== '')
    .map((l) => JSON.parse(l) as Taken)
}

const radio = (page: Page, name: string) => page.getByRole('radio', { name, exact: true })
/** The page's list of answers, messages and comments. */
const sent = (page: Page) => page.getByRole('region', { name: 'Answers and Messages' }).getByRole('listitem')
const messageBox = (page: Page) => page.getByRole('textbox', { name: 'Message', exact: true })
const sendButton = (page: Page) => page.getByRole('button', { name: 'Send Message' })
const waitingLink = (page: Page) => page.getByRole('navigation').getByRole('link', { name: /^Waiting on You/ })

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

test('answer_status_goes_held_then_taken', async ({ page }) => {
  await publish(svc, 'status', 'options', 'Status', OPTIONS)
  await pair(page, svc, '/pages/status')
  await radio(page, 'MySQL').check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()

  const row = sent(page).filter({ hasText: 'Answer' })
  await expect(row).toHaveCount(1)
  await expect(row).toContainText('Held')
  await expect(row).toContainText('Version 1')
  await expect(row).toContainText('by you')
  await expect(row).toContainText(/\d{1,2}\/\d{1,2}\/\d{4} \d{1,2}:\d{2} (am|pm)/)

  // The agent takes it: the row follows without a reload.
  expect(await take()).toHaveLength(1)
  await expect(row).toContainText('Taken')
  await expect(row).not.toContainText('Held')

  // An agent-made message shows as the agent's.
  const data = join(svc.tmp, 'agent-message.json')
  writeFileSync(data, JSON.stringify({ text: 'From the agent' }))
  expect((await cli(svc, 'answer', 'status', '--version', '1', '--kind', 'message', '--data', data)).code).toBe(0)
  const agentRow = sent(page).filter({ hasText: 'From the agent' })
  await expect(agentRow).toContainText('Message')
  await expect(agentRow).toContainText('by agent')
  await expect(agentRow).toContainText('Held')
})

test('enter_sends_the_message', async ({ page }) => {
  await publishFixture(svc, 'checks', fixture('checks'))
  await pair(page, svc, '/pages/checks')
  await messageBox(page).fill('Ship it')
  await messageBox(page).press('Enter')
  await expect(messageBox(page)).toHaveValue('')
  await expect(sent(page).filter({ hasText: 'Ship it' })).toHaveCount(1)
  // Enter in the empty box sends nothing and adds no line.
  await messageBox(page).press('Enter')
  await expect(messageBox(page)).toHaveValue('')
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.data).toEqual({ text: 'Ship it' })
})

test('modified_enter_adds_a_new_line', async ({ page }) => {
  await publishFixture(svc, 'checks', fixture('checks'))
  await pair(page, svc, '/pages/checks')
  // Sent messages stay listed once taken, so each pass ends its own with a different word.
  for (const [mod, last] of [['Meta', 'three'], ['Control', 'seven']] as const) {
    const box = messageBox(page)
    await box.pressSequentially('one')
    await box.press('Shift+Enter')
    await box.pressSequentially('two')
    await box.press(`${mod}+Enter`)
    await box.pressSequentially(last)
    await expect(box).toHaveValue(`one\ntwo\n${last}`)
    await expect(page.getByText('13 / 4,000')).toBeVisible()
    // Shift with another modifier is a new line too, and Undo takes it back.
    await box.press(`Shift+${mod}+Enter`)
    await expect(box).toHaveValue(`one\ntwo\n${last}\n`)
    await box.press('ControlOrMeta+z')
    await expect(box).toHaveValue(`one\ntwo\n${last}`)
    expect(await take()).toHaveLength(0)
    await box.press('Enter')
    await expect(box).toHaveValue('')
    await expect(sent(page).filter({ hasText: last })).toHaveCount(1)
    const taken = await take()
    expect(taken).toHaveLength(1)
    expect(taken[0]?.data).toEqual({ text: `one\ntwo\n${last}` })
  }
})

test('modified_enter_at_the_end_keeps_the_caret_in_view', async ({ page }) => {
  await publishFixture(svc, 'checks', fixture('checks'))
  await pair(page, svc, '/pages/checks')
  const box = messageBox(page)
  await box.fill(Array.from({ length: 8 }, (_, i) => `line ${i}`).join('\n'))
  await box.press('End')
  for (let i = 0; i < 3; i += 1) await box.press('Meta+Enter')
  const atBottom = await box.evaluate((el: HTMLTextAreaElement) => el.scrollTop + el.clientHeight >= el.scrollHeight - 1)
  expect(atBottom).toBe(true)
})

test('message_hint_names_the_keys', async ({ page }) => {
  await publishFixture(svc, 'checks', fixture('checks'))
  await pair(page, svc, '/pages/checks')
  const hint = page.locator('#message-hint')
  await expect(hint).toBeVisible()
  await expect(hint).toHaveText('Enter to send, Shift or Cmd with Enter for a new line')
  await expect(messageBox(page)).toHaveAccessibleDescription('Enter to send, Shift or Cmd with Enter for a new line')
})

test('message_box_sends_message_answer', async ({ page }) => {
  await publishFixture(svc, 'checks', fixture('checks'))
  await pair(page, svc, '/pages/checks')
  await expect(sendButton(page)).toBeDisabled()

  await messageBox(page).fill('<b>Looks good</b>, ship it')
  await expect(page.getByText('26 / 4,000')).toBeVisible()
  await sendButton(page).click()
  await expect(messageBox(page)).toHaveValue('')
  // Drawn as text, never as markup.
  const row = sent(page).filter({ hasText: '<b>Looks good</b>, ship it' })
  await expect(row).toContainText('Message')
  await expect(row).toContainText('by you')
  await expect(page.locator('main b')).toHaveCount(0)

  // A message the service can't be reached for waits and is sent again; one it refuses shows the code until dismissed.
  let tries = 0
  await page.route('**/api/pages/checks/answers', async (route) => {
    tries += 1
    if (tries === 1) await route.abort('connectionrefused')
    else if (tries === 2) await route.continue()
    else await route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' })
  })
  await messageBox(page).fill('Retried')
  await sendButton(page).click()
  const outbox = page.locator('.message-outbox li')
  await expect(outbox.filter({ hasText: 'Retried' })).toContainText('Not sent yet')
  await expect(sent(page).filter({ hasText: 'Retried' })).toHaveCount(1)
  await expect(outbox).toHaveCount(0)
  await messageBox(page).fill('Refused')
  await sendButton(page).click()
  await expect(outbox.filter({ hasText: 'Refused' })).toContainText('Not sent (version_gone)')
  await outbox.getByRole('button', { name: 'Dismiss' }).click()
  await expect(outbox).toHaveCount(0)
  await page.unroute('**/api/pages/checks/answers')

  // On a question page a message leaves staged picks and Submit alone, and goes through while an answer is in flight.
  await publish(svc, 'open', 'options', 'Open Page', OPTIONS)
  await page.goto(`${svc.origin}/pages/open`)
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await radio(page, 'MySQL').check()
  await messageBox(page).fill('With a pick')
  await sendButton(page).click()
  await expect(sent(page).filter({ hasText: 'With a pick' })).toHaveCount(1)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(submit).toBeEnabled()

  let release: () => void = () => {}
  const gate = new Promise<void>((r) => (release = r))
  await page.route('**/api/pages/open/answers', async (route) => {
    const kind = (JSON.parse(route.request().postData() ?? '{}') as { kind?: string }).kind
    if (kind === 'answer') await gate
    await route.continue()
  })
  await submit.click()
  await expect(submit).toBeDisabled()
  await messageBox(page).fill('During the answer')
  await sendButton(page).click()
  await expect(sent(page).filter({ hasText: 'During the answer' })).toHaveCount(1)
  // The held answer still gates Submit; the message changed nothing.
  await expect(submit).toBeDisabled()
  release()
  await expect(page.getByRole('main').getByRole('status').filter({ hasText: /./ })).toHaveText('Your answer was saved.')
  await expect(sent(page).filter({ has: page.getByText('Answer', { exact: true }) })).toHaveCount(1)
  await page.unroute('**/api/pages/open/answers')

  // A closed page (checks pages never close) still takes messages.
  await publish(svc, 'closed', 'options', 'Closed Page', OPTIONS)
  await patchState(svc, 'closed', { closed: true })
  await page.goto(`${svc.origin}/pages/closed`)
  await expect(page.getByRole('main').getByText('Closed', { exact: true })).toBeVisible()
  await messageBox(page).fill('One more thing')
  await sendButton(page).click()
  await expect(sent(page).filter({ hasText: 'One more thing' })).toHaveCount(1)

  const taken = await take()
  expect(taken.map((t) => [t.page, t.kind, t.version, t.by_person, t.data])).toEqual([
    ['checks', 'message', 1, true, { text: '<b>Looks good</b>, ship it' }],
    ['checks', 'message', 1, true, { text: 'Retried' }],
    ['open', 'message', 1, true, { text: 'With a pick' }],
    ['open', 'message', 1, true, { text: 'During the answer' }],
    ['open', 'answer', 1, true, { answers: { db: 'my' } }],
    ['closed', 'message', 1, true, { text: 'One more thing' }],
  ])
})

test('message_over_4000_chars_is_blocked_in_ui', async ({ page }) => {
  await publishFixture(svc, 'long', fixture('checks'))
  const posts: string[] = []
  page.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/answers')) posts.push(r.url())
  })
  await pair(page, svc, '/pages/long')

  await messageBox(page).fill('a'.repeat(4_001))
  await expect(page.getByText('4,001 / 4,000')).toBeVisible()
  await expect(page.getByRole('alert')).toHaveText('Messages are limited to 4,000 characters.')
  await expect(sendButton(page)).toBeDisabled()
  await sendButton(page).click({ force: true })
  expect(posts).toEqual([])

  // Characters are counted as the service counts them: one per emoji, not per UTF-16 unit.
  const emoji = '😀'.repeat(4_000)
  await messageBox(page).fill(emoji)
  await expect(page.getByText('4,000 / 4,000')).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await sendButton(page).click()
  await expect(messageBox(page)).toHaveValue('')
  await expect(sent(page)).toHaveCount(1)
  const taken = await take()
  expect(taken.map((t) => t.data)).toEqual([{ text: emoji }])
})

test('waiting_on_you_updates_live', async ({ page, context }) => {
  await publish(svc, 'wait-a', 'options', 'Waiting A', OPTIONS)
  await publish(svc, 'wait-b', 'options', 'Waiting B', OPTIONS)
  // A checks page never waits on you.
  await publishFixture(svc, 'wait-checks', fixture('checks'), 'Not Waiting')
  await pair(page, svc, '/waiting')
  const listed = page.getByRole('main').getByRole('link')
  await expect(listed).toHaveText(['Waiting A', 'Waiting B'])
  await expect(waitingLink(page)).toHaveText('Waiting on You (2)')

  // Answer one in another tab; this one never reloads (the mark would be lost).
  await page.evaluate(() => {
    ;(window as unknown as { __mark: number }).__mark = 1
  })
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/wait-a`)
  await radio(other, 'MySQL').check()
  await other.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(waitingLink(other)).toHaveText('Waiting on You (1)')

  await expect(listed).toHaveText(['Waiting B'])
  await expect(waitingLink(page)).toHaveText('Waiting on You (1)')
  expect(await page.evaluate(() => (window as unknown as { __mark?: number }).__mark)).toBe(1)
  await other.close()
})
