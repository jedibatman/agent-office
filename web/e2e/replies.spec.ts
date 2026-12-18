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

test('enter_sends_a_reply_with_the_chip', async ({ page }) => {
  await publish(svc, 'talk', 'checks', 'Talk Page')
  await pair(page, svc, '/pages/talk')
  await say(page, 'Is it done?')
  const [first] = await take()
  await reply(svc, 'talk', first?.id ?? '', 'Nearly.')
  await thread(page, 'Is it done?').getByRole('button', { name: 'Reply: Is it done?', exact: true }).click()
  await expect(chip(page)).toBeVisible()
  await messageBox(page).fill('Thanks')
  await messageBox(page).press('Enter')
  await expect(messageBox(page)).toHaveValue('')
  await expect(chip(page)).toHaveCount(0)
  await expect(thread(page, 'Is it done?')).toContainText('Thanks')
  const [back] = await take()
  expect(back?.data).toEqual({ text: 'Thanks', thread: first?.id })
})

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
  // The thread's Reply reads "Reply" and is named for its thread, so threads' buttons tell apart.
  const replyButton = t.getByRole('button', { name: 'Reply: First question', exact: true })
  await expect(replyButton).toHaveText('Reply')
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
  const marker = page.locator('.comment-layer .comment-marker').first()
  await expect(marker).toHaveAccessibleName(`Comment: ${sentence}, Not Delivered`)

  await reply(svc, 'rep', comment, 'The **latency** panels.')
  await expect(marker).toHaveAccessibleName(`Comment: ${sentence}, Replied`)
  // The reply shows in the comment's card, below its quote line.
  await marker.focus()
  await page.keyboard.press('Enter')
  const card = page.getByRole('dialog', { name: `Thread: ${sentence}`, exact: true })
  await expect(card).toBeVisible()
  await expect(card.locator('.thread-card-quote')).toHaveText(`On “${sentence}”`)
  await expect(card).toContainText('Say which panels.')
  const row = card.locator('[data-reply-id]')
  await expect(row).toContainText('The latency panels.')
  await expect(row.locator('strong')).toHaveText('latency')
  const y = async (l: ReturnType<Page['locator']>) => (await l.boundingBox())?.y ?? 0
  expect(await y(row)).toBeGreaterThan(await y(card.locator('.thread-card-quote')))
  // Neither the comment nor its reply is a row in the message list: the comment is listed in
  // the Comments index, and the reply only in its card.
  await expect(answers(page).locator('.comment-index')).toContainText('Say which panels.')
  await expect(answers(page).locator('.answer-rows')).toHaveCount(0)
  await expect(answers(page).getByRole('group', { name: /^Thread: / })).toHaveCount(0)
  await expect(answers(page).locator('[data-reply-id]')).toHaveCount(0)
  await expect(answers(page)).not.toContainText('The latency panels.')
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

  await t.getByRole('button', { name: 'Reply: Which branch should I use?', exact: true }).click()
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
  // With the chip gone, only the key hint describes the box.
  await expect(box).toHaveAttribute('aria-describedby', 'message-hint')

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

  await t.getByRole('button', { name: 'Reply: Is it done?', exact: true }).click()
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

// The reply pill: a reply that lands out of view raises it; nothing the agent does moves the screen.

const pill = (page: Page) => page.locator('.reply-pill')
/** The polite announcement: the one status region outside the page, hidden from sight. */
const said = (page: Page) => page.locator('.reply-said')
const saidText = (page: Page) => said(page).evaluate((el) => el.textContent ?? '')
const pillText = (page: Page) => pill(page).locator('.reply-pill-text')
const showButton = (page: Page) => pill(page).getByRole('button', { name: "Show the agent's reply", exact: true })

/**
 * A page whose Answers and Messages hold `Top question` far above the
 * message box: then 15 more messages, the last `Bottom note`. Returns the
 * ids of the first and the last.
 */
async function longThreadPage(page: Page, id: string, width = 1000): Promise<{ top: string; bottom: string }> {
  await page.setViewportSize({ width, height: 500 })
  await publish(svc, id, 'checks', 'Pill Page')
  await pair(page, svc, `/pages/${id}`)
  const top = await post(page, id, { kind: 'message', data: { text: 'Top question' } })
  for (let i = 1; i < 15; i++) await post(page, id, { kind: 'message', data: { text: `Filler message ${i}` } })
  const bottom = await post(page, id, { kind: 'message', data: { text: 'Bottom note' } })
  await expect(answers(page).getByRole('listitem').filter({ hasText: 'Bottom note' })).toHaveCount(1)
  return { top, bottom }
}

/** Puts the caret in the message box at the bottom of the page, after typing `Hello world` and moving back 5. */
async function typeAtBottom(page: Page): Promise<void> {
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
  await messageBox(page).click()
  await page.keyboard.type('Hello world')
  for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowLeft')
}

/** Where the screen is: the focused element, the caret, and the message box's place in the window. */
function snap(page: Page) {
  return page.evaluate(() => {
    const w = window as unknown as { __aoFocused?: Element | null }
    w.__aoFocused ??= document.activeElement
    const el = document.activeElement as HTMLTextAreaElement | null
    const box = document.querySelector('textarea[aria-label="Message"]')
    return {
      same: document.activeElement === w.__aoFocused,
      start: el?.selectionStart,
      end: el?.selectionEnd,
      boxTop: Math.round(box?.getBoundingClientRect().top ?? -1),
      url: location.href,
    }
  })
}

/** Records, from now on, whether the pill ever showed. */
async function watchPill(page: Page): Promise<() => Promise<boolean>> {
  await page.evaluate(() => {
    const w = window as unknown as { __aoPill: boolean }
    w.__aoPill = false
    new MutationObserver(() => {
      if (document.querySelector('.reply-pill')) w.__aoPill = true
    }).observe(document.body, { childList: true, subtree: true, characterData: true })
  })
  return () => page.evaluate(() => (window as unknown as { __aoPill: boolean }).__aoPill)
}

test('reply_out_of_view_shows_pill_without_moving_screen', async ({ page }) => {
  const { top } = await longThreadPage(page, 'pill')
  await typeAtBottom(page)
  const before = await snap(page)
  expect(before).toMatchObject({ same: true, start: 6, end: 6, url: `${svc.origin}/pages/pill` })
  await expect(answers(page).getByText('Top question')).not.toBeInViewport()
  await mark(page)

  await reply(svc, 'pill', top, 'An answer up top')
  await expect(pill(page)).toContainText('The agent replied')
  await expect(agentReplies(page)).toHaveCount(1)
  await expect(agentReplies(page)).not.toBeInViewport()
  // Nothing moved: focus, caret, the box's place in the window, the route; no reload.
  expect(await snap(page)).toEqual(before)
  await expect(messageBox(page)).toHaveValue('Hello world')
  expect(await stillMarked(page)).toBe(true)
  // The pill is a polite status of its own, not a toast.
  await expect(page.getByRole('status').filter({ hasText: 'The agent replied' })).toHaveCount(1)
  await expect(page.locator('.toast')).toHaveCount(0)
  await page.keyboard.type('big ')
  await expect(messageBox(page)).toHaveValue('Hello big world')

  // At 1000 px wide: the pill sits at the window's bottom edge, clear of the toasts' column.
  const pillBox = await pill(page).boundingBox()
  const toastsBox = await page.locator('.toasts').boundingBox()
  expect(pillBox && toastsBox).toBeTruthy()
  if (pillBox && toastsBox) {
    expect(Math.abs(500 - (pillBox.y + pillBox.height) - 16)).toBeLessThanOrEqual(2)
    expect(pillBox.x + pillBox.width).toBeLessThanOrEqual(toastsBox.x)
  }
})

test('reply_in_view_shows_no_pill', async ({ page }) => {
  const { bottom } = await longThreadPage(page, 'seen')
  await typeAtBottom(page)
  await expect(answers(page).getByText('Bottom note')).toBeInViewport()
  const shown = await watchPill(page)
  const before = await snap(page)

  await reply(svc, 'seen', bottom, 'An answer in view')
  await expect(agentReplies(page)).toBeInViewport()
  // Long enough for the observer to report, and for a pill to have shown.
  await page.waitForTimeout(500)
  expect(await shown()).toBe(false)
  await expect(pill(page)).toHaveCount(0)
  // Announced politely all the same, with no pill and nothing moved.
  await expect(said(page)).toHaveAttribute('role', 'status')
  await expect(said(page)).toHaveText(/^The agent replied\s*$/)
  await expect(page.locator('main [role=status]').filter({ hasText: 'The agent replied' })).toHaveCount(0)
  expect((await snap(page)).same).toBe(true)
  expect(before.same).toBe(true)
})

test('show_scrolls_to_thread_and_focuses_it', async ({ page }) => {
  const { top } = await longThreadPage(page, 'show')
  const second = await post(page, 'show', { kind: 'message', data: { text: 'Second question' } })
  await typeAtBottom(page)
  // A reply in the thread at the top, then, scrolled to the middle, one in the thread at the
  // bottom: Show goes to the thread with the oldest waiting reply first.
  await reply(svc, 'show', top, 'First answer')
  await expect(pillText(page)).toHaveText('The agent replied')
  const middle = answers(page).getByRole('listitem').filter({ hasText: 'Filler message 7' })
  await middle.evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await expect(answers(page).getByText('Top question')).not.toBeInViewport()
  await expect(answers(page).getByText('Second question')).not.toBeInViewport()
  // What's on screen doesn't move while replies land above and below it.
  const middleTop = () => middle.evaluate((el) => Math.round(el.getBoundingClientRect().top))
  const placed = await middleTop()
  await reply(svc, 'show', top, 'More above')
  await reply(svc, 'show', second, 'Second answer')
  await expect(agentReplies(page)).toHaveCount(3)
  await expect(pillText(page)).toHaveText('The agent replied in 2 threads')
  expect(await middleTop()).toBe(placed)
  // The pill's own words are hidden from screen readers; the announcement said each arrival once.
  await expect(pillText(page)).toHaveAttribute('aria-hidden', 'true')
  const announced = await saidText(page)
  expect(announced.trim()).toBe('The agent replied')

  await showButton(page).click()
  const first = thread(page, 'Top question')
  await expect(first).toBeFocused()
  await expect(first.locator('[data-reply-id]').first()).toBeInViewport()
  await expect(pillText(page)).toHaveText('The agent replied')
  // The count went down: nothing new is announced.
  expect(await saidText(page)).toBe(announced)

  await showButton(page).click()
  const next = thread(page, 'Second question')
  await expect(next).toBeFocused()
  await expect(next.locator('[data-reply-id]')).toBeInViewport()
  await expect(pill(page)).toHaveCount(0)
})

test('pill_goes_when_thread_scrolled_into_view', async ({ page }) => {
  const { top } = await longThreadPage(page, 'scroll')
  await typeAtBottom(page)
  await reply(svc, 'scroll', top, 'An answer up top')
  await expect(pill(page)).toContainText('The agent replied')
  const before = await snap(page)

  // Scroll up with the wheel, as a person would: partway, short of the reply, the pill stays.
  const row = agentReplies(page)
  await page.mouse.move(400, 300)
  await page.mouse.wheel(0, -200)
  await expect.poll(() => page.evaluate(() => window.scrollY < document.documentElement.scrollHeight - innerHeight - 100)).toBe(true)
  await expect(row).not.toBeInViewport()
  await page.waitForTimeout(200)
  await expect(pillText(page)).toHaveText('The agent replied')
  // Then on until the reply is in view.
  for (let i = 0; i < 40 && !(await row.evaluate((el) => el.getBoundingClientRect().top >= 0)); i++) {
    await page.mouse.wheel(0, -200)
  }
  await expect(row).toBeInViewport({ ratio: 0.5 })
  await expect(pill(page)).toHaveCount(0)
  // Focus and caret stayed in the message box.
  const after = await snap(page)
  expect({ ...after, boxTop: 0 }).toEqual({ ...before, boxTop: 0 })
  await expect(messageBox(page)).toBeFocused()
})

test('focus_on_show_goes_to_the_thread_when_the_pill_goes', async ({ page }) => {
  const { top } = await longThreadPage(page, 'keep')
  await typeAtBottom(page)
  await reply(svc, 'keep', top, 'An answer up top')
  await expect(pill(page)).toContainText('The agent replied')
  await showButton(page).focus()

  // The reply comes into view by your own scrolling while Show has focus: the pill goes,
  // and focus lands on the thread just seen instead of falling to the page, without a jump.
  const row = agentReplies(page)
  await page.mouse.move(400, 300)
  for (let i = 0; i < 40 && !(await row.evaluate((el) => el.getBoundingClientRect().top >= 0)); i++) {
    await page.mouse.wheel(0, -200)
  }
  await expect(pill(page)).toHaveCount(0)
  await expect(thread(page, 'Top question')).toBeFocused()
  await expect(row).toBeInViewport({ ratio: 0.5 })
})

test('pill_and_toast_never_overlap_when_narrow', async ({ page }) => {
  const { top } = await longThreadPage(page, 'narrow', 500)
  await typeAtBottom(page)
  await reply(svc, 'narrow', top, 'An answer up top')
  await expect(pill(page)).toContainText('The agent replied')
  // Another page starts waiting: its toast rises above the pill, so neither covers the other.
  await publish(svc, 'other', 'options', 'Other Question', {
    questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
  })
  const toast = page.locator('.toast').filter({ hasText: 'Other Question' })
  await expect(toast).toBeVisible()
  await showButton(page).focus()
  const [p, t] = [await pill(page).boundingBox(), await toast.boundingBox()]
  expect(p && t).toBeTruthy()
  if (p && t) {
    const apart = t.y + t.height <= p.y || p.y + p.height <= t.y || t.x + t.width <= p.x || p.x + p.width <= t.x
    expect(apart, `toast ${JSON.stringify(t)} and pill ${JSON.stringify(p)}`).toBe(true)
    expect(p.y + p.height).toBeLessThanOrEqual(500)
  }
})

test('show_brings_the_waiting_reply_into_view_in_a_tall_thread', async ({ page }) => {
  const { top } = await longThreadPage(page, 'tall')
  const long = Array.from({ length: 60 }, (_, i) => `Paragraph ${i + 1} of a long answer.`).join('\n\n')
  await reply(svc, 'tall', top, long)
  // Read afresh: the long reply is there at the first read, so it never waits.
  await page.reload()
  await expect(agentReplies(page)).toHaveCount(1)
  const tall = thread(page, 'Top question')
  expect((await tall.boundingBox())?.height ?? 0).toBeGreaterThan(1_000)
  await typeAtBottom(page)
  await reply(svc, 'tall', top, 'The short answer at the end')
  await expect(pillText(page)).toHaveText('The agent replied')

  await showButton(page).click()
  await expect(tall).toBeFocused()
  // At least half the waiting reply's row is in the window, not just the thread's middle.
  await expect(agentReplies(page).filter({ hasText: 'The short answer at the end' })).toBeInViewport({ ratio: 0.5 })
  await expect(pill(page)).toHaveCount(0)
})

test('send_stays_clear_of_the_pill_when_narrow', async ({ page }) => {
  const { top } = await longThreadPage(page, 'phone', 375)
  await typeAtBottom(page)
  await reply(svc, 'phone', top, 'An answer up top')
  await expect(pill(page)).toBeVisible()
  // Scrolled to the very bottom, the pill leaves Send Message clear.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
  const send = page.getByRole('button', { name: 'Send Message', exact: true })
  await expect(send).toBeInViewport()
  const [p, b] = [await pill(page).boundingBox(), await send.boundingBox()]
  expect(p && b).toBeTruthy()
  if (p && b) {
    const apart = b.y + b.height <= p.y || p.y + p.height <= b.y || b.x + b.width <= p.x || p.x + p.width <= b.x
    expect(apart, `send ${JSON.stringify(b)} and pill ${JSON.stringify(p)}`).toBe(true)
  }
})
