import { type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, pair, publish, reply, startService, stopService, watchForScript } from './harness'

// Agent replies drawn as threads under the message or comment they answer,
// and the owner's reply-back through the Replying To chip on the message box.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

interface Taken {
  id: string
  kind: string
  data: { text?: string; thread?: string }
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

/** Posts an answer, message or comment from the paired `page`, as its browser would; returns its id. */
async function post(page: Page, pageId: string, body: Record<string, unknown>): Promise<string> {
  const out = await page.evaluate(
    async ([id, b]) => {
      const res = await fetch(`/api/pages/${encodeURIComponent(id)}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        credentials: 'same-origin',
        body: JSON.stringify({ version: 1, client_id: crypto.randomUUID(), ...b }),
      })
      return { status: res.status, body: (await res.json()) as { id?: string } }
    },
    [pageId, body] as const,
  )
  expect(out.status).toBe(200)
  return out.body.id ?? ''
}

const answers = (page: Page) => page.getByRole('region', { name: 'Answers and Messages' })
const thread = (page: Page, quote: string) => answers(page).getByRole('group', { name: `Thread: ${quote}`, exact: true })
const agentReplies = (page: Page) => answers(page).locator('[data-reply-id]')
const messageBox = (page: Page) => page.getByRole('textbox', { name: 'Message', exact: true })
const chip = (page: Page) => page.getByRole('region', { name: 'Message the Agent' }).locator('.reply-chip')

/** Types `text` in the message box and sends it, then waits for its row. */
async function say(page: Page, text: string): Promise<void> {
  await messageBox(page).fill(text)
  await page.getByRole('button', { name: 'Send Message', exact: true }).click()
  await expect(answers(page).getByRole('listitem').filter({ hasText: text })).not.toHaveCount(0)
}

/** Marks the document, so a later check can tell it was never reloaded. */
async function mark(page: Page): Promise<void> {
  await page.evaluate(() => {
    ;(window as unknown as { __aoMark: number }).__aoMark = 1
  })
}
const stillMarked = (page: Page) => page.evaluate(() => (window as unknown as { __aoMark?: number }).__aoMark === 1)

test('reply_shows_under_its_message', async ({ page }) => {
  await publish(svc, 'talk', 'checks', 'Talk Page')
  await pair(page, svc, '/pages/talk')
  await say(page, 'First question')
  await say(page, 'Second note')
  const [first, second] = await take()
  expect(first?.data.text).toBe('First question')
  expect(second?.data.text).toBe('Second note')
  await mark(page)

  await reply(svc, 'talk', first?.id ?? '', 'First answer')
  const t = thread(page, 'First question')
  await expect(t).toBeVisible()
  const row = t.locator('[data-reply-id]')
  await expect(row).toHaveCount(1)
  await expect(row).toContainText('Agent')
  await expect(row).toContainText('First answer')
  // No delivery status on the agent's reply.
  await expect(row.locator('.answer-status')).toHaveCount(0)
  await expect(row).not.toContainText(/Held|Delivering|Taken|Set Aside/)
  // Under its message.
  const top = async (text: string) => (await t.getByText(text, { exact: true }).boundingBox())?.y ?? 0
  expect(await top('First answer')).toBeGreaterThan(await top('First question'))

  // The second message stays a row of its own, outside the thread.
  await expect(answers(page).getByRole('group')).toHaveCount(1)
  await expect(t).not.toContainText('Second note')
  await expect(answers(page).getByRole('listitem').filter({ hasText: 'Second note' })).toHaveCount(1)
  expect(await stillMarked(page)).toBe(true)
})

test('reply_on_report_comment_shows_under_it', async ({ page }) => {
  const sentence = 'The collector drops to 10% head sampling.'
  await publish(svc, 'rep', 'report', 'Review Report', { format: 'markdown', body: `## Findings\n\n${sentence}\n` })
  await pair(page, svc, '/pages/rep')
  const comment = await post(page, 'rep', {
    kind: 'comment',
    data: { text: 'Say which panels.' },
    anchor: { start: 0, end: sentence.length, quote: sentence },
  })
  await expect(answers(page).getByRole('listitem').filter({ hasText: 'Say which panels.' })).not.toHaveCount(0)

  await reply(svc, 'rep', comment, 'The **latency** panels.')
  const t = thread(page, 'Say which panels.')
  await expect(t).toBeVisible()
  await expect(t.locator('.answer-quote')).toHaveText(sentence)
  const row = t.locator('[data-reply-id]')
  await expect(row).toContainText('The latency panels.')
  await expect(row.locator('strong')).toHaveText('latency')
  const y = async (l: ReturnType<Page['locator']>) => (await l.boundingBox())?.y ?? 0
  expect(await y(row)).toBeGreaterThan(await y(t.locator('.answer-quote')))
})

test('reply_markdown_raw_html_renders_as_text', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'md', 'checks', 'Markdown Page')
  await pair(page, svc, '/pages/md')
  await say(page, 'How do I run it?')
  const [first] = await take()
  const text = [
    'Run `cargo test` then:',
    '',
    '- one',
    '- two',
    '',
    '<b>bold</b> and ![x](https://example.com/x.png) and [x](javascript:alert(1))',
  ].join('\n')
  await reply(svc, 'md', first?.id ?? '', text)

  const row = agentReplies(page)
  await expect(row).toHaveCount(1)
  await expect(row.locator('code')).toHaveText('cargo test')
  await expect(row.locator('li')).toHaveText(['one', 'two'])
  await expect(row).toContainText('<b>bold</b>')
  await expect(row.locator('b, img')).toHaveCount(0)
  await expect(row.locator('a[href="https://example.com/x.png"]')).toHaveText('x')
  await expect(row.locator('a')).toHaveCount(1)
  await expect(page.locator('a[href^="javascript:"]')).toHaveCount(0)
  await expect(row).toContainText('and x')
  expect(await problems()).toEqual([])
})

test('reply_back_through_chip_reaches_agent_with_thread', async ({ page }) => {
  await publish(svc, 'back', 'checks', 'Back Page')
  await pair(page, svc, '/pages/back')
  await say(page, 'Which branch should I use?')
  const [first] = await take()
  await reply(svc, 'back', first?.id ?? '', 'Use main.')
  const t = thread(page, 'Which branch should I use?')
  await expect(t.locator('[data-reply-id]')).toContainText('Use main.')

  await t.getByRole('button', { name: 'Reply', exact: true }).click()
  const box = messageBox(page)
  await expect(box).toBeFocused()
  await expect(box).toBeInViewport()
  await expect(chip(page)).toContainText('Replying To')
  await expect(chip(page)).toContainText('Which branch should I use?')
  // The chip describes the box.
  await expect(box).toHaveAccessibleDescription(/Replying To.*Which branch should I use\?/)
  await page.keyboard.type('Main it is.')
  await expect(chip(page)).toBeVisible()
  const send = page.getByRole('button', { name: 'Send Reply', exact: true })
  await send.click()
  await expect(chip(page)).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Send Message', exact: true })).toBeVisible()
  await expect(box).not.toHaveAttribute('aria-describedby')

  // The reply-back shows inside the thread, as a message with its status.
  const back = t.getByRole('listitem').filter({ hasText: 'Main it is.' })
  await expect(back).toHaveCount(1)
  await expect(back).toContainText('Message')
  await expect(back).toContainText('Held')
  await expect(answers(page).getByRole('group')).toHaveCount(1)

  // The agent gets a person-made message naming the thread.
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]).toMatchObject({ kind: 'message', by_person: true, data: { text: 'Main it is.', thread: first?.id } })
  await expect(back).toContainText('Taken')
})

test('cleared_chip_sends_an_unthreaded_message', async ({ page }) => {
  await publish(svc, 'clear', 'checks', 'Clear Page')
  await pair(page, svc, '/pages/clear')
  await say(page, 'Is it done?')
  const [first] = await take()
  await reply(svc, 'clear', first?.id ?? '', 'Almost.')
  const t = thread(page, 'Is it done?')
  await expect(t.locator('[data-reply-id]')).toContainText('Almost.')

  await t.getByRole('button', { name: 'Reply', exact: true }).click()
  await expect(chip(page)).toBeVisible()
  await chip(page).getByRole('button', { name: 'Clear', exact: true }).click()
  await expect(chip(page)).toHaveCount(0)
  await expect(messageBox(page)).toBeFocused()
  await expect(page.getByRole('button', { name: 'Send Reply', exact: true })).toHaveCount(0)

  await say(page, 'Something else')
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.data).toEqual({ text: 'Something else' })
  // A row of its own, outside the thread.
  await expect(t).not.toContainText('Something else')
  await expect(answers(page).getByRole('listitem').filter({ hasText: 'Something else' })).toHaveCount(1)
})
