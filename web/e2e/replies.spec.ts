import { type Locator, type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, halt, pair, patchState, publish, reply, restart, socket, startService, stopService, watchForScript } from './harness'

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

// The Ask pill (add-comments-everywhere D22): from an Ask to its answer, in one place at the bottom of the page.

const WAITING = "Waiting for the agent's answer"
const hideButton = (page: Page) => pill(page).getByRole('button', { name: 'Hide', exact: true })
const rowOf = (page: Page, text: string) => page.locator('.comment-index [data-comment-thread]').filter({ hasText: text })
const card = (page: Page) => page.getByRole('dialog', { name: /^Thread: / })
const other = (page: Page) => page.getByRole('textbox', { name: 'Other answer for Database', exact: true })

/** One question of `count` options, Alpha first, each with enough words to make a long page. */
const NAMES = ['Alpha', 'Beta', 'Gamma', 'Delta', 'Epsilon', 'Zeta', 'Eta', 'Theta', 'Iota', 'Kappa', 'Lambda', 'Mu']
const QUESTION = {
  summary: 'One choice blocks the plan.',
  questions: [
    {
      id: 'db',
      title: 'Database',
      other: true,
      options: NAMES.map((name) => ({ id: name.toLowerCase(), name, summary: `What ${name} brings, and what it costs to run.` })),
    },
  ],
}

/** Opens an options page called `id`, in a paired window. */
async function questionPage(page: Page, id: string, width = 1000, height = 500): Promise<void> {
  await page.setViewportSize({ width, height })
  await publish(svc, id, 'options', 'Ask Page', QUESTION)
  await pair(page, svc, `/pages/${id}`)
  await expect(page.getByRole('radio', { name: 'Alpha', exact: true })).toBeVisible()
}

/** Asks about an option, as a tab opened before the browser stopped offering Ask still does. */
async function ask(page: Page, option: string, text: string): Promise<void> {
  const id = new URL(page.url()).pathname.split('/').at(-1) ?? ''
  await post(page, id, { kind: 'comment', data: { text, ask: true }, anchor: { item: { kind: 'option', of: 'db', id: option.toLowerCase() }, quote: option } })
  await expect(rowOf(page, text)).toHaveCount(1)
}

/** Presses an option's Comment icon and sends `text`, as you would. */
async function remark(page: Page, option: string, text: string): Promise<void> {
  await page.getByRole('article').getByRole('button', { name: `Comment on ${option}`, exact: true }).click()
  const box = page.getByRole('form', { name: `Comment on ${option}`, exact: true })
  await box.getByRole('textbox').fill(text)
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(rowOf(page, text)).toHaveCount(1)
}

/** Replies in the thread whose card is open, once `text` is in the row's thread. */
async function replyInCard(page: Page, text: string): Promise<void> {
  await card(page).getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type(text)
  await page.keyboard.press('Enter')
  await expect(card(page)).toContainText(text)
}

/** Takes until the agent has `count` answers; returns the ids by their text. */
async function takeAsks(count: number): Promise<Record<string, string>> {
  const taken: Taken[] = []
  await expect.poll(async () => taken.push(...(await take()))).toBe(count)
  return Object.fromEntries(taken.map((t) => [t.data.text ?? '', t.id]))
}

/** Records every wording the pill has, whether it shows (""), and whether a toast ever does, from now on. */
async function watchWords(page: Page): Promise<() => Promise<{ words: string[]; toast: boolean; said: string[] }>> {
  await page.evaluate(() => {
    const w = window as unknown as { __aoWords: { words: string[]; toast: boolean; said: string[] } }
    const now = () => document.querySelector('.reply-pill-text')?.textContent ?? ''
    const heard = () => document.querySelector('.reply-said')?.textContent ?? ''
    w.__aoWords = { words: [now()], toast: false, said: [heard()] }
    new MutationObserver(() => {
      if (w.__aoWords.words.at(-1) !== now()) w.__aoWords.words.push(now())
      if (w.__aoWords.said.at(-1) !== heard()) w.__aoWords.said.push(heard())
      if (document.querySelector('.toast')) w.__aoWords.toast = true
    }).observe(document.body, { childList: true, subtree: true, characterData: true })
  })
  return () => page.evaluate(() => (window as unknown as { __aoWords: { words: string[]; toast: boolean; said: string[] } }).__aoWords)
}

/** Sets aside `count` unfinished answers of the session, as Stop on a run does, with that run open in between. */
async function setAside(page: Page, id: string, count: number, whileOpen: () => Promise<void> = async () => {}): Promise<void> {
  const run = await socket(svc, 'POST', '/test-hooks/open-run', { session: SESSION })
  expect(run.status).toBe(200)
  await whileOpen()
  const aside = await page.evaluate(async (pageId) => {
    const res = await fetch(`/api/pages/${pageId}/stop`, {
      method: 'POST',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      body: '{}',
    })
    return ((await res.json()) as { set_aside: number }).set_aside
  }, id)
  expect(aside).toBe(count)
  expect((await socket(svc, 'POST', '/test-hooks/close-run', { run: (run.body as { run: string }).run })).status).toBe(200)
}

async function withHooks(): Promise<void> {
  await stopService(svc)
  svc = await startService({ hooks: true })
}

test('ask_pill_waits_then_shows_the_answer', async ({ page }) => {
  const problems = await watchForScript(page)
  await questionPage(page, 'wait')
  // A plain comment starts no wait.
  await remark(page, 'Beta', 'Just a thought')
  await takeAsks(1)
  await expect(rowOf(page, 'Just a thought')).toContainText('Taken')
  await expect(pill(page)).toHaveCount(0)

  const seen = await watchWords(page)
  await ask(page, 'Alpha', 'How big?')
  await expect(pillText(page)).toHaveText(WAITING)
  await expect(showButton(page)).toHaveCount(0)
  await expect(hideButton(page)).toBeVisible()
  await expect(hideButton(page)).toHaveAccessibleDescription(WAITING)

  // You go on typing while the agent takes it and answers.
  await page.getByRole('radio', { name: 'Other', exact: true }).check()
  await other(page).click()
  await page.keyboard.type('Hello world')
  for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowLeft')
  const where = () =>
    page.evaluate(() => {
      const el = document.activeElement as HTMLTextAreaElement
      return { name: el.getAttribute('aria-label'), start: el.selectionStart, end: el.selectionEnd, scroll: scrollY }
    })
  const before = await where()
  expect(before).toMatchObject({ name: 'Other answer for Database', start: 6, end: 6 })
  expect(before.scroll).toBeGreaterThan(0)
  const taken = await takeAsks(1)
  await expect(rowOf(page, 'How big?')).toContainText('Taken')
  await expect(pillText(page)).toHaveText(WAITING)
  await reply(svc, 'wait', taken['How big?'] ?? '', 'About ten gigabytes.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await page.waitForTimeout(700)
  expect(await where()).toEqual(before)
  await page.keyboard.type('big ')
  await expect(other(page)).toHaveValue('Hello big world')

  // Its row in view isn't enough: the pill is the cue.
  await rowOf(page, 'How big?').evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await expect(rowOf(page, 'How big?')).toBeInViewport()
  await page.waitForTimeout(500)
  await expect(pillText(page)).toHaveText('The agent answered')

  await showButton(page).click()
  await expect(card(page)).toHaveAccessibleName('Thread: Alpha')
  await expect(card(page)).toContainText('About ten gigabytes.')
  await expect(pill(page)).toHaveCount(0)
  await page.waitForTimeout(700)
  expect(await card(page).evaluate((el) => el.contains(document.activeElement))).toBe(true)
  await expect(page.locator('.option input:checked')).toHaveCount(1)
  // Each wording once, no toast, and one announcement: the answer's arrival.
  const { words, toast, said: heard } = await seen()
  expect(words).toEqual(['', WAITING, 'The agent answered', ''])
  expect(toast).toBe(false)
  expect(heard).toEqual(['', 'The agent replied'])
  expect(await problems()).toEqual([])
})

test('ask_pill_hides_until_something_new', async ({ page }) => {
  await questionPage(page, 'hide')
  await ask(page, 'Alpha', 'First?')
  await ask(page, 'Beta', 'Second?')
  await expect(pillText(page)).toHaveText('Waiting for 2 answers')
  const taken = await takeAsks(2)
  await expect(rowOf(page, 'Second?')).toContainText('Taken')
  await hideButton(page).click()
  await expect(pill(page)).toHaveCount(0)
  await page.reload()
  await expect(pillText(page)).toHaveText('Waiting for 2 answers')

  // Put away again, it stays away through a new version, a plain comment, and leaving the page and coming back.
  await hideButton(page).click()
  await expect(pill(page)).toHaveCount(0)
  const seen = await watchWords(page)
  await publish(svc, 'hide', 'options', 'Ask Page', { ...QUESTION, summary: 'A second version.' })
  await expect(page.getByText('A second version.')).toBeVisible()
  await remark(page, 'Gamma', 'Only a remark')
  await page.getByRole('link', { name: 'All Pages' }).click()
  await expect(page.getByRole('article')).toHaveCount(0)
  await page.goBack()
  await expect(rowOf(page, 'First?')).toHaveCount(1)
  await page.waitForTimeout(300)
  expect((await seen()).words).toEqual([''])

  // The answer brings it back. Hidden, that stays away too, until you ask again.
  await reply(svc, 'hide', taken['First?'] ?? '', 'The first answer.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await expect(showButton(page)).toBeVisible()
  await hideButton(page).click()
  await expect(pill(page)).toHaveCount(0)
  await expect(rowOf(page, 'First?')).toContainText('new reply')
  await rowOf(page, 'Second?').getByRole('button', { name: /^Show/ }).click()
  await card(page).getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('Still there?')
  await page.keyboard.press('Enter')
  await expect(pillText(page)).toHaveText('The agent answered')
  // Read, it gives way to the one that still waits.
  await showButton(page).click()
  await expect(card(page)).toContainText('The first answer.')
  await expect(pillText(page)).toHaveText(WAITING)

  // Hidden once more, words in a plain comment's thread bring nothing back; words in the Ask's do.
  await hideButton(page).click()
  await expect(pill(page)).toHaveCount(0)
  await rowOf(page, 'Only a remark').getByRole('button', { name: /^Show/ }).click()
  await card(page).getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('And another')
  await page.keyboard.press('Enter')
  await expect(card(page)).toContainText('And another')
  await page.waitForTimeout(300)
  await expect(pill(page)).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(card(page)).toHaveCount(0)
  await rowOf(page, 'Second?').getByRole('button', { name: /^Show/ }).click()
  await replyInCard(page, 'Anything yet?')
  await expect(pillText(page)).toHaveText(WAITING)
})

test('ask_pill_gives_focus_to_the_thread_when_it_goes', async ({ page }) => {
  await withHooks()
  await questionPage(page, 'focus')
  await ask(page, 'Alpha', 'Will you say?')
  const scroll = () => page.evaluate(() => scrollY)
  await hideButton(page).focus()
  const at = await scroll()
  // A run starts, which answers nothing yet, then is stopped: the Ask is set aside.
  await setAside(page, 'focus', 1, async () => {
    await expect(page.locator('.run-banner')).toBeVisible()
    await expect(pillText(page)).toHaveText(WAITING)
    await expect(hideButton(page)).toBeFocused()
  })
  await expect(rowOf(page, 'Will you say?')).toContainText('Set Aside')
  await expect(pill(page)).toHaveCount(0)
  await expect(rowOf(page, 'Will you say?')).toBeFocused()
  expect(await scroll()).toBe(at)

  await ask(page, 'Beta', 'And this?')
  await hideButton(page).focus()
  const then = await scroll()
  await page.keyboard.press('Enter')
  await expect(pill(page)).toHaveCount(0)
  await expect(rowOf(page, 'And this?')).toBeFocused()
  expect(await scroll()).toBe(then)
})

test('focus_stays_in_the_ask_pill_while_it_changes', async ({ page }) => {
  await questionPage(page, 'steady')
  await ask(page, 'Alpha', 'First?')
  await ask(page, 'Beta', 'Second?')
  await messageBox(page).fill('A message')
  await messageBox(page).press('Enter')
  const taken = await takeAsks(3)
  // Waiting to answered: Hide is still the button it was.
  await hideButton(page).focus()
  await reply(svc, 'steady', taken['First?'] ?? '', 'One.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await expect(hideButton(page)).toBeFocused()
  await reply(svc, 'steady', taken['Second?'] ?? '', 'Two.')
  await expect(pillText(page)).toHaveText('The agent answered in 2 threads')
  await expect(hideButton(page)).toBeFocused()
  // A message's reply makes it a reply pill, which has no Hide: focus stays in the pill.
  await page.evaluate(() => scrollTo(0, 0))
  await reply(svc, 'steady', taken['A message'] ?? '', 'Three.')
  await expect(pillText(page)).toHaveText('The agent replied in 3 threads')
  await expect(hideButton(page)).toHaveCount(0)
  await expect(showButton(page)).toBeFocused()
})

test('ask_pill_follows_every_ask', async ({ page, context }) => {
  await questionPage(page, 'many')
  await ask(page, 'Alpha', 'First?')
  await ask(page, 'Beta', 'Second?')
  const taken = await takeAsks(2)
  const tab = await context.newPage()
  await tab.goto(`${svc.origin}/pages/many`)
  await expect(pillText(tab)).toHaveText('Waiting for 2 answers')

  // Answered while its card is open: read there, and only the other still waits.
  await rowOf(page, 'First?').getByRole('button', { name: /^Show/ }).click()
  await expect(card(page)).toBeVisible()
  const seen = await watchWords(page)
  await reply(svc, 'many', taken['First?'] ?? '', 'One.')
  await expect(card(page)).toContainText('One.')
  await expect(pillText(page)).toHaveText(WAITING)
  expect((await seen()).words).toEqual(['Waiting for 2 answers', WAITING])
  // The other tab has it still to read.
  await expect(pillText(tab)).toHaveText('The agent answered')
  // The last one answered with the card on another thread.
  await reply(svc, 'many', taken['Second?'] ?? '', 'Two.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await expect(pillText(tab)).toHaveText('The agent answered in 2 threads')
  // Opened again, the page has nothing new to tell.
  await tab.reload()
  await expect(rowOf(tab, 'Second?')).toContainText('Replied')
  await expect(pill(tab)).toHaveCount(0)

  // Deleted under you, an unanswered Ask takes its pill along; the id published again starts with none.
  await page.keyboard.press('Escape')
  await expect(card(page)).toHaveCount(0)
  await ask(page, 'Gamma', 'Third?')
  await showButton(page).click()
  await expect(pillText(page)).toHaveText(WAITING)
  await take()
  expect((await cli(svc, 'delete', 'many', '--session', SESSION)).code).toBe(0)
  await expect(page.getByText('This page was deleted, or never existed.')).toBeVisible()
  await expect(pill(page)).toHaveCount(0)
  await publish(svc, 'many', 'options', 'Ask Page', QUESTION)
  await expect(page.getByRole('radio', { name: 'Alpha', exact: true })).toBeVisible()
  await expect(pill(page)).toHaveCount(0)
})

test('ask_pill_waits_through_an_outage', async ({ page }) => {
  await questionPage(page, 'away')
  await ask(page, 'Alpha', 'First?')
  const first = await takeAsks(1)
  await reply(svc, 'away', first['First?'] ?? '', 'One.')
  await showButton(page).click()
  await expect(pill(page)).toHaveCount(0)
  await halt(svc)
  await replyInCard(page, 'Anyone?')
  await expect(rowOf(page, 'First?')).toContainText('Not Delivered')
  await expect(pillText(page)).toHaveText(WAITING)
  await restart(svc)
  const taken = await takeAsks(1)
  await expect(rowOf(page, 'First?')).toContainText('Taken')
  await expect(pillText(page)).toHaveText(WAITING)
  await page.keyboard.press('Escape')
  await expect(card(page)).toHaveCount(0)
  await reply(svc, 'away', taken['Anyone?'] ?? '', 'Yes.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await showButton(page).click()
  await expect(pill(page)).toHaveCount(0)
})

/** What has focus isn't under the pill, which is inside the window. */
async function focusApart(page: Page, what: string): Promise<void> {
  const { p, f, width } = await page.evaluate(() => {
    const [p, f] = [document.querySelector('.reply-pill'), document.activeElement].map((el) => {
      const { left, top, right, bottom } = (el as Element).getBoundingClientRect()
      return { left, top, right, bottom }
    })
    return { p, f, width: innerWidth }
  })
  if (!p || !f) throw new Error('not drawn')
  expect(p.left).toBeGreaterThanOrEqual(0)
  expect(p.right).toBeLessThanOrEqual(width)
  expect(f.bottom <= p.top + 0.5 || f.top >= p.bottom - 0.5 || f.right <= p.left || f.left >= p.right, what).toBe(true)
}

test('ask_pill_covers_no_control_when_narrow', async ({ page }) => {
  await questionPage(page, 'thin', 375, 667)
  await ask(page, 'Alpha', 'First?')
  await ask(page, 'Beta', 'Second?')
  const taken = await takeAsks(2)
  /** Tabs through the whole page: nothing focused is under the pill, and Hide is reached. */
  const tabRound = async (state: string) => {
    let hide = false
    await page.evaluate(() => {
      ;(document.activeElement as HTMLElement | null)?.blur()
      scrollTo(0, 0)
    })
    await page.locator('.page-head h1').evaluate((el) => (el as HTMLElement).focus())
    for (let i = 0; i < 40 && !hide; i++) {
      await page.keyboard.press('Tab')
      const [name, inPill] = await page.evaluate(() => {
        const el = document.activeElement
        return [el?.getAttribute('aria-label') ?? el?.textContent ?? '', !!el?.closest('.reply-pill')] as const
      })
      hide = name === 'Hide'
      if (!inPill) await focusApart(page, `${state}: ${name}`)
    }
    expect(hide, `${state}: Tab reached Hide`).toBe(true)
  }
  await tabRound('waiting')
  await reply(svc, 'thin', taken['First?'] ?? '', 'One.')
  await reply(svc, 'thin', taken['Second?'] ?? '', 'Two.')
  await expect(pillText(page)).toHaveText('The agent answered in 2 threads')
  await tabRound('answered')

  // The compose box in the sheet, then a thread: the pill sits above either.
  const sheet = page.locator('.comment-sheet')
  const above = async (what: string) => {
    const [p, s] = [await pill(page).boundingBox(), await sheet.boundingBox()]
    if (!p || !s) throw new Error('not drawn')
    expect(p.y + p.height, what).toBeLessThanOrEqual(s.y)
  }
  await page.getByRole('article').getByRole('button', { name: 'Comment on Gamma', exact: true }).click()
  await expect(sheet).toBeVisible()
  await above('compose box')
  // Nothing can open behind the box, so there is no Show, and the answers still wait for you.
  await expect(showButton(page)).toHaveCount(0)
  await expect(hideButton(page)).toBeVisible()
  await expect(pillText(page)).toHaveText('The agent answered in 2 threads')
  await page.keyboard.press('Escape')
  await showButton(page).click()
  await expect(sheet).toContainText('One.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await above('thread')
  await tabRound('answered, a thread in the sheet')
})

test('ask_pill_does_not_print', async ({ page }) => {
  await questionPage(page, 'print')
  await ask(page, 'Alpha', 'How big?')
  await expect(pill(page)).toBeVisible()
  await page.emulateMedia({ media: 'print' })
  await expect(pill(page)).toBeHidden()
})

test('ask_answer_is_read_only_in_sight', async ({ page }) => {
  await questionPage(page, 'sight', 1000, 700)
  await ask(page, 'Alpha', 'First?')
  const id = (await takeAsks(1))['First?'] ?? ''
  const unread = async () => {
    await expect(pillText(page)).toHaveText('The agent answered')
    // Long past the moment an open card takes to count as read.
    await page.waitForTimeout(1200)
    await expect(pillText(page)).toHaveText('The agent answered')
    await expect(rowOf(page, 'First?')).toContainText('new reply')
  }
  const read = async () => {
    await expect(pill(page)).toHaveCount(0)
    await expect(rowOf(page, 'First?')).not.toContainText('new reply')
  }
  const askMore = async (text: string) => {
    await card(page).getByRole('button', { name: 'Reply', exact: true }).click()
    await page.keyboard.type(text)
    await page.keyboard.press('Enter')
    await expect(pillText(page)).toHaveText(WAITING)
    return (await takeAsks(1))[text] ?? ''
  }

  // Its card is open, behind a dialog: read once the dialog has gone.
  await rowOf(page, 'First?').getByRole('button', { name: /^Show/ }).click()
  await expect(card(page)).toBeInViewport({ ratio: 1 })
  // From the keyboard: a click there, outside the card, would close it.
  await page.locator('.page-head').getByRole('button', { name: 'Delete', exact: true }).press('Enter')
  await expect(page.getByRole('alertdialog', { name: 'Delete this page?' })).toBeVisible()
  await reply(svc, 'sight', id, 'A short answer.')
  await expect(card(page)).toContainText('A short answer.')
  await expect(card(page)).toBeInViewport({ ratio: 1 })
  await unread()
  await page.getByRole('alertdialog', { name: 'Delete this page?' }).getByRole('button', { name: 'Cancel' }).click()
  await read()

  // In sight in a tab that isn't: read once you come back to the tab.
  const tab = (state: string) =>
    page.evaluate((v) => Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => v }), state)
  const hidden = await askMore('Still?')
  await tab('hidden')
  await reply(svc, 'sight', hidden, 'While away.')
  await expect(card(page)).toContainText('While away.')
  await unread()
  await tab('visible')
  await read()

  // Scrolled away with the page: read once the page is scrolled back. A long answer fills the card.
  const more = await askMore('More?')
  await page.evaluate(() => scrollTo(0, document.documentElement.scrollHeight))
  await expect(card(page)).not.toBeInViewport()
  const long = Array.from({ length: 60 }, (_, i) => `Paragraph ${i + 1} of a long answer.`).join('\n\n')
  await reply(svc, 'sight', more, long)
  await unread()
  await card(page).evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await card(page).evaluate((el) => el.scrollTo(0, 200))
  await read()

  // Below the card's own fold: read once the card is scrolled to it, or shown there by Show.
  const last = async (from: string, text: string) => {
    await card(page).evaluate((el) => el.scrollTo(0, 0))
    await reply(svc, 'sight', from, text)
    await expect(card(page)).toContainText(text)
    await unread()
  }
  await last(await askMore('And?'), 'The third answer.')
  await card(page).evaluate((el) => el.scrollTo(0, el.scrollHeight))
  await read()
  await last(await askMore('Again?'), 'The fourth answer.')
  await showButton(page).click()
  await read()
  await expect(card(page).locator('[data-reply-id]').last()).toBeInViewport({ ratio: 1 })
})

test('narrowing_with_a_compose_box_keeps_focus_in_the_pill', async ({ page }) => {
  await questionPage(page, 'shrink')
  const box = page.getByRole('textbox', { name: 'Comment', exact: true })
  await ask(page, 'Alpha', 'First?')
  const taken = await takeAsks(1)
  await reply(svc, 'shrink', taken['First?'] ?? '', 'One.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await page.getByRole('article').getByRole('button', { name: 'Comment on Beta', exact: true }).click()
  await page.keyboard.type('Half a')
  await showButton(page).focus()
  // The box moves into the bottom sheet, so Show goes; the pill still has Hide.
  await page.setViewportSize({ width: 375, height: 667 })
  await expect(showButton(page)).toHaveCount(0)
  await expect(hideButton(page)).toBeFocused()
  await expect(box).toHaveValue('Half a')

  // A message's reply has no Hide: focus goes to its thread.
  await questionPage(page, 'shrink-too')
  const message = await post(page, 'shrink-too', { kind: 'message', data: { text: 'A message' } })
  await reply(svc, 'shrink-too', message, 'Answered.')
  await expect(pillText(page)).toHaveText('The agent replied')
  await page.getByRole('article').getByRole('button', { name: 'Comment on Beta', exact: true }).click()
  await page.keyboard.type('Half a')
  await showButton(page).focus()
  await page.setViewportSize({ width: 375, height: 667 })
  await expect(showButton(page)).toHaveCount(0)
  await expect(page.locator(`#thread-${message}`)).toBeFocused()
  await expect(box).toHaveValue('Half a')
})

test('no_show_behind_a_compose_box', async ({ page }) => {
  await questionPage(page, 'behind', 375, 667)
  const box = page.getByRole('textbox', { name: 'Comment', exact: true })
  const openBox = async () => {
    await page.getByRole('article').getByRole('button', { name: 'Comment on Beta', exact: true }).click()
    await page.keyboard.type('Half a')
  }
  /** With the box open: the pill says `text` and offers no Show, and nothing moves or is read; closed, Show is back. */
  const waits = async (text: string) => {
    const at = await page.evaluate(() => scrollY)
    await expect(pillText(page)).toHaveText(text)
    await expect(showButton(page)).toHaveCount(0)
    await page.waitForTimeout(700)
    await expect(pillText(page)).toHaveText(text)
    await expect(box).toBeFocused()
    expect(await page.evaluate(() => scrollY)).toBe(at)
    await page.keyboard.press('Escape')
    await expect(box).toHaveCount(0)
    await expect(showButton(page)).toBeVisible()
  }
  // A message's reply, on a page with no comment yet.
  const message = await post(page, 'behind', { kind: 'message', data: { text: 'A message' } })
  await openBox()
  await reply(svc, 'behind', message, 'Answered.')
  await waits('The agent replied')
  await showButton(page).click()
  await expect(pill(page)).toHaveCount(0)

  // A plain comment's.
  await remark(page, 'Alpha', 'A remark')
  const taken = await takeAsks(2)
  await openBox()
  await reply(svc, 'behind', taken['A remark'] ?? '', 'Noted.')
  await waits('The agent replied')
  await expect(rowOf(page, 'A remark')).toContainText('new reply')
  await showButton(page).click()
  await expect(page.locator('.comment-sheet')).toContainText('Noted.')
  await expect(pill(page)).toHaveCount(0)
})

for (const what of ['an answer', 'a reply'] as const) {
  test(`typing_near_the_edge_stays_put_as_${what.replace(' ', '_')}_comes`, async ({ page }) => {
    await questionPage(page, 'edge')
    let from: string
    if (what === 'an answer') {
      await ask(page, 'Alpha', 'First?')
      from = (await takeAsks(1))['First?'] ?? ''
    } else from = await post(page, 'edge', { kind: 'message', data: { text: 'A message' } })
    await page.getByRole('radio', { name: 'Other', exact: true }).check()
    await other(page).click()
    await page.keyboard.type('Hello')
    // The caret's line about 40 px above the window's bottom edge.
    await other(page).evaluate((el) => scrollBy({ top: el.getBoundingClientRect().top + 30 - (innerHeight - 40), behavior: 'instant' }))
    const at = await page.evaluate(() => scrollY)
    expect(at).toBeGreaterThan(0)
    await reply(svc, 'edge', from, 'Here it is.')
    await expect(pillText(page)).toHaveText(what === 'an answer' ? 'The agent answered' : 'The agent replied')
    await page.keyboard.type(' world')
    await page.keyboard.press('ArrowLeft')
    await page.waitForTimeout(200)
    await expect(other(page)).toHaveValue('Hello world')
    expect(await page.evaluate(() => scrollY)).toBe(at)
  })
}

test('what_you_move_to_by_key_stops_above_the_pill', async ({ page }) => {
  await questionPage(page, 'keys', 375, 667)
  await ask(page, 'Alpha', 'First?')
  await expect(pillText(page)).toHaveText(WAITING)
  const radio = (name: string) => page.getByRole('radio', { name, exact: true })
  const submit = page.getByRole('button', { name: 'Submit Decisions', exact: true })
  const row = rowOf(page, 'First?').getByRole('button', { name: /^Show/ })
  await radio('Alpha').check()
  await expect(submit).toBeEnabled()
  for (const [from, key, to] of [
    [page.locator('.item-marker'), 'Tab', submit],
    [row, 'Shift+Tab', submit],
    [radio('Eta'), 'ArrowDown', radio('Theta')],
    [radio('Iota'), 'ArrowUp', radio('Theta')],
  ] as const) {
    // The control you go to is where the pill is drawn.
    await from.evaluate((el) => (el as HTMLElement).focus({ preventScroll: true }))
    await to.evaluate((el) => scrollBy({ top: el.getBoundingClientRect().bottom - (innerHeight - 30), behavior: 'instant' }))
    expect(await to.evaluate((el) => innerHeight - el.getBoundingClientRect().bottom)).toBeCloseTo(30, 0)
    await page.keyboard.press(key)
    await expect(to).toBeFocused()
    await page.waitForTimeout(100)
    await focusApart(page, key)
    // And only then: nothing is left that would move the page as you type.
    expect(await page.evaluate(() => getComputedStyle(document.documentElement).scrollPaddingBottom)).toBe('0px')
  }
})

test('ask_and_its_answer_in_one_read_keep_focus_on_hide', async ({ page }) => {
  await questionPage(page, 'one')
  await ask(page, 'Alpha', 'First?')
  const first = await takeAsks(1)
  await reply(svc, 'one', first['First?'] ?? '', 'One.')
  await showButton(page).click()
  await expect(pill(page)).toHaveCount(0)
  let release = () => {}
  const held = new Promise<void>((done) => (release = done))
  await page.route(/\/api\/pages\/one$/, async (route) => {
    if (route.request().method() === 'GET') await held
    await route.continue()
  })
  // Asked again in its thread, and answered with the card closed, before this tab reads either.
  await replyInCard(page, 'And now?')
  const taken = await takeAsks(1)
  await page.keyboard.press('Escape')
  await expect(card(page)).toHaveCount(0)
  await hideButton(page).focus()
  await reply(svc, 'one', taken['And now?'] ?? '', 'At once.')
  await expect(pillText(page)).toHaveText(WAITING)
  release()
  await expect(pillText(page)).toHaveText('The agent answered')
  await expect(hideButton(page)).toBeFocused()
})

test('unread_answers_are_kept_for_when_you_come_back', async ({ page }) => {
  await questionPage(page, 'back')
  await ask(page, 'Alpha', 'First?')
  await ask(page, 'Beta', 'Second?')
  await remark(page, 'Gamma', 'A remark')
  const taken = await takeAsks(3)
  await page.evaluate(() => scrollTo(0, 0))
  await reply(svc, 'back', taken['First?'] ?? '', 'One.')
  await expect(pillText(page)).toHaveText('The agent answered')
  const away = async (meanwhile: () => Promise<void>) => {
    await page.getByRole('link', { name: 'All Pages' }).click()
    await expect(page.getByRole('article')).toHaveCount(0)
    await meanwhile()
    await page.goBack()
    await expect(rowOf(page, 'First?')).toHaveCount(1)
  }
  // One answer unread when you left, one that came while you were away.
  const seen = await watchWords(page)
  await away(async () => {
    await reply(svc, 'back', taken['Second?'] ?? '', 'Two.')
    await reply(svc, 'back', taken['A remark'] ?? '', 'Noted.')
  })
  await expect(pillText(page)).toHaveText('The agent answered in 2 threads')
  const { words, toast } = await seen()
  expect(words).toEqual(['The agent answered', '', 'The agent answered in 2 threads'])
  expect(toast).toBe(false)
  await expect(rowOf(page, 'First?')).toContainText('new reply')
  await expect(rowOf(page, 'Second?')).toContainText('new reply')
  // A plain comment's reply is not kept, as before.
  await expect(rowOf(page, 'A remark')).toContainText('Replied')
  await expect(rowOf(page, 'A remark')).not.toContainText('new reply')

  // Read ones stay read.
  await showButton(page).click()
  await expect(card(page)).toContainText('One.')
  await expect(pillText(page)).toHaveText('The agent answered')
  await away(async () => {})
  await expect(pillText(page)).toHaveText('The agent answered')
  await expect(rowOf(page, 'First?')).not.toContainText('new reply')
  await page.reload()
  await expect(rowOf(page, 'Second?')).toContainText('Replied')
  await expect(pill(page)).toHaveCount(0)
})

test('a_page_that_is_gone_keeps_nothing_of_its_pill', async ({ page }) => {
  await questionPage(page, 'gone')
  await ask(page, 'Alpha', 'First?')
  const taken = await takeAsks(1)
  await reply(svc, 'gone', taken['First?'] ?? '', 'One.')
  await expect(pillText(page)).toHaveText('The agent answered')
  // The page can't be found, and is then there again: what this tab had kept of it, an unread answer, went.
  const route = /\/api\/pages\/gone$/
  await page.route(route, (r) => r.fulfill({ status: 404, contentType: 'application/json', body: '{"code":"not_found","detail":"not_found"}' }))
  await patchState(svc, 'gone', { status: 'Read it again' })
  await expect(page.getByText('This page was deleted, or never existed.')).toBeVisible()
  await expect(pill(page)).toHaveCount(0)
  await page.unroute(route)
  await page.getByRole('link', { name: 'All Pages' }).click()
  await page.goBack()
  await expect(rowOf(page, 'First?')).toContainText('Replied')
  await page.waitForTimeout(500)
  await expect(rowOf(page, 'First?')).not.toContainText('new reply')
  await expect(pill(page)).toHaveCount(0)
})

/** What of an index row's state and buttons is cut or lies outside the row, or over each other. */
const rowFit = (row: Locator) =>
  row.evaluate((el) => {
    const r = el.getBoundingClientRect()
    const pieces = [...el.querySelectorAll('.tag, .comment-index-status, .comment-index-state, .comment-index-state .icon, .comment-index-actions, button')]
    const boxes = pieces.map((p) => ({ name: p.className.toString() || p.tagName, box: p.getBoundingClientRect(), cut: p.scrollWidth > p.clientWidth + 1 && p.clientWidth > 0 }))
    const words = document.createRange()
    words.selectNodeContents(el.querySelector('.comment-index-state')!)
    for (const box of words.getClientRects()) boxes.push({ name: 'words', box, cut: false })
    const actions = el.querySelector('.comment-index-actions')!.getBoundingClientRect()
    const state = el.querySelector('.comment-index-status')!.getBoundingClientRect()
    return {
      bad: boxes.filter(({ box, cut }) => cut || box.width === 0 || box.left < r.left || box.right > r.right || box.top < r.top || box.bottom > r.bottom).map((b) => b.name),
      overlap: state.right > actions.left && actions.right > state.left && state.bottom > actions.top && actions.bottom > state.top,
      sideways: document.documentElement.scrollWidth > innerWidth,
      icon: el.querySelector('.comment-index-state .icon')!.getBoundingClientRect().width,
      pieces: pieces.length,
    }
  })

test('index_text_keeps_its_room_beside_the_longest_state', async ({ page }) => {
  await questionPage(page, 'room', 1280)
  await ask(page, 'Alpha', 'How long would the change take on a full disk?')
  await takeAsks(1)
  const row = rowOf(page, 'How long would')
  await page.route('**/api/pages/room/answers', (route) =>
    route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' }),
  )
  await row.getByRole('button', { name: /^Show/ }).click()
  await card(page).getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('And this')
  await page.keyboard.press('Enter')
  await expect(row).toContainText('Reply Not Sent (version_gone), waiting for the agent')
  await page.keyboard.press('Escape')
  await expect(card(page)).toHaveCount(0)
  // Its option goes in the next version: every word a row can add to its state is there.
  const [question] = QUESTION.questions
  await publish(svc, 'room', 'options', 'Ask Page', { ...QUESTION, questions: [{ ...question, options: question!.options.slice(1) }] })
  await expect(row).toContainText('Made on version 1 · Outdated')
  for (const width of [640, 660, 680, 700, 720, 740, 760, 767, 768, 780, 800, 850, 900, 1000, 1280]) {
    await page.setViewportSize({ width, height: 700 })
    expect(await rowFit(row), `${width} px`).toEqual({ bad: [], overlap: false, sideways: false, icon: 14, pieces: 7 })
    for (const part of ['.comment-index-text', '.comment-index-quote'])
      expect((await row.locator(part).boundingBox())?.width, `${part} at ${width} px`).toBeGreaterThanOrEqual(140)
  }
})

test('refused_reply_leaves_the_ask_waiting', async ({ page }) => {
  await questionPage(page, 'more')
  await ask(page, 'Alpha', 'First?')
  await takeAsks(1)
  const row = rowOf(page, 'First?')
  await expect(row).toContainText('Taken')
  await page.route('**/api/pages/more/answers', (route) =>
    route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' }),
  )
  await row.getByRole('button', { name: /^Show/ }).click()
  await card(page).getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('And this')
  await page.keyboard.press('Enter')
  // The row and the marker speak of both: your reply, and the Ask the agent still has.
  await expect(row.locator('.comment-index-state')).toHaveText('Reply Not Sent (version_gone), waiting for the agent')
  await expect(row.locator('.comment-index-state .icon')).toHaveCount(1)
  await expect(page.locator('.item-marker')).toHaveAttribute('data-mark', 'awaiting')
  await expect(page.locator('.item-marker')).toHaveAccessibleName('Comment: Alpha, Reply Not Sent (version_gone), waiting for the agent')
  await expect(pillText(page)).toHaveText(WAITING)
  // Those words are long: beside the Ask tag, Dismiss and Show they may wrap, but nothing is cut or leaves the row.
  await page.keyboard.press('Escape')
  await expect(card(page)).toHaveCount(0)
  for (const width of [1280, 600, 375, 320]) {
    await page.setViewportSize({ width, height: 700 })
    expect(await rowFit(row), `${width} px`).toEqual({ bad: [], overlap: false, sideways: false, icon: 14, pieces: 7 })
  }
  // Nor do they take the comment's own room.
  await page.setViewportSize({ width: 1280, height: 700 })
  expect((await row.locator('.comment-index-text').boundingBox())?.width).toBeGreaterThan(160)
  await row.getByRole('button', { name: /^Dismiss/ }).click()
  await expect(row.locator('.comment-index-state')).toHaveText('Taken')
  await expect(row.locator('.comment-index-state .icon')).toHaveCount(1)
  await expect(pillText(page)).toHaveText(WAITING)
})
