import { type Locator, type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, pair, patchState, publish, serveStored, startService, stopService } from './harness'

// Drafts open as text (add-comments-everywhere D9). Whatever shows them, the
// text you typed is never lost or changed on its way to the answer.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

const main = (page: Page) => page.locator('main')
const cardOf = (page: Page, name: string) => main(page).locator('section.draft', { has: page.getByRole('heading', { name, exact: true }) })
const boxOf = (page: Page, name: string) => page.getByRole('textbox', { name: `Text of ${name}`, exact: true })
const edit = (card: Locator) => card.getByRole('button', { name: 'Edit Text' })
const show = (card: Locator) => card.getByRole('button', { name: /^Show (Text|Rendered) / })
const approve = (card: Locator) => card.getByRole('radio', { name: /^Approve( Recommended)?$/ })
const submit = (page: Page) => page.getByRole('button', { name: 'Submit Review' })
const lockLine = (page: Page) => main(page).locator('.lock-line')
/** The element's text exactly, white space and all. */
const raw = (l: Locator) => l.evaluate((el) => el.textContent)

/** The data of each answer the agent takes. */
async function take(): Promise<unknown[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((line) => line.trim() !== '')
    .map((line) => (JSON.parse(line) as { data: unknown }).data)
}

const AGENTS = 'The agent wrote this.'
const pr = { id: 'pr', target: 'PR Description', name: 'The PR', text: AGENTS, limit: 80 }
/** `pr` on a page of several, where each says which verdict the agent recommends. */
const oneOfMany = { ...pr, why: 'It says what changed.', recommend: 'approve' }
/** Yours, with the white space a careless step would lose. */
const MINE = '  My   words,\n\n\tkept *exactly*  \nas typed. '

test('draft_marks_the_recommended_verdict', async ({ page }) => {
  const drafts = [
    { ...pr, why: 'It can send people to the **wrong** cluster.', recommend: 'approve' },
    { ...pr, id: 'skip', name: 'To Skip', why: 'It only matters after two hours.', recommend: 'skip' },
    { ...pr, id: 'older', name: 'From Before', why: 'Opens the pull request.', recommend: 'approve' },
  ]
  await publish(svc, 'marks', 'draft', 'Marks', { drafts })
  // Published before a draft on a page of several had to say.
  await serveStored(page, 'marks', { drafts: [drafts[0], drafts[1], { ...drafts[2], recommend: undefined }] })
  await pair(page, svc, '/pages/marks')
  const verdicts = (card: Locator) => card.getByRole('radio')
  const names = async (card: Locator, expected: string[]) => {
    await expect(verdicts(card)).toHaveCount(3)
    for (const [i, name] of expected.entries()) await expect(verdicts(card).nth(i)).toHaveAccessibleName(name)
  }

  const first = cardOf(page, 'The PR')
  await names(first, ['Approve Recommended', 'Change', 'Skip'])
  await expect(first.locator('.field-label')).toHaveText(['Why I Recommend Approving'])
  await expect(first.locator('.why strong')).toHaveText('wrong')

  const second = cardOf(page, 'To Skip')
  await names(second, ['Approve', 'Change', 'Skip Recommended'])
  await expect(second.locator('.field-label')).toHaveText(['Why I Recommend Skipping'])
  await expect(second.locator('.why')).toHaveText('It only matters after two hours.')

  const third = cardOf(page, 'From Before')
  await names(third, ['Approve', 'Change', 'Skip'])
  await expect(third.locator('.field-label, .tag.recommended')).toHaveCount(0)
  await expect(third.locator('.why')).toHaveText('Opens the pull request.')

  await expect(main(page).getByRole('radio', { checked: true })).toHaveCount(0)
})

test('draft_edit_survives_every_path', async ({ page }) => {
  const data = (summary: string) => ({ summary, drafts: [pr] })
  await publish(svc, 'keep', 'draft', 'Keep', data('One.'))
  await pair(page, svc, '/pages/keep')
  const card = cardOf(page, 'The PR')
  const text = card.locator('.draft-text')
  const box = boxOf(page, 'The PR')
  const counter = card.locator('.counter')
  const asText = async () => {
    await expect(box).toHaveCount(0)
    await expect.poll(() => raw(text)).toBe(MINE)
    await expect(counter).toHaveText(`${MINE.length} / 80`)
  }
  await expect(counter).toHaveText(`${AGENTS.length} / 80`)
  await edit(card).click()
  await box.fill(MINE)
  await expect(counter).toHaveText(`${MINE.length} / 80`)
  await approve(card).check()

  // Show Text and Edit Text.
  await show(card).click()
  await asText()
  await edit(card).click()
  await expect(box).toHaveValue(MINE)

  // A new version, in the box and as text: neither changes which one shows.
  await publish(svc, 'keep', 'draft', 'Keep', data('Two.'))
  await expect(main(page).getByText('Two.')).toBeVisible()
  await expect(box).toHaveValue(MINE)
  await show(card).click()
  await publish(svc, 'keep', 'draft', 'Keep', data('Three.'))
  await expect(main(page).getByText('Three.')).toBeVisible()
  await asText()

  // A reload.
  await page.reload()
  await expect(box).toHaveValue(MINE)
  await expect(approve(card)).toBeChecked()

  // A Submit the service refuses: shown as text, still yours to send.
  await page.route('**/api/pages/keep/answers', (route) =>
    route.fulfill({ status: 400, contentType: 'application/json', body: '{"code":"invalid_data","detail":"no"}' }),
  )
  await submit(page).click()
  await expect(main(page).locator('.problem')).toContainText('invalid_data')
  await asText()
  await edit(card).click()
  await expect(box).toBeEnabled()
  await expect(box).toHaveValue(MINE)
  await page.unroute('**/api/pages/keep/answers')

  // One refused as stale: carried to the new version.
  let held = true
  await page.route('**/api/pages/keep/answers', async (route) => {
    if (held) {
      held = false
      await publish(svc, 'keep', 'draft', 'Keep', data('Four.'))
    }
    await route.continue()
  })
  await submit(page).click()
  await expect(main(page).getByRole('status').filter({ hasText: /./ })).toContainText('The page changed before your answer was saved.')
  await expect(main(page).getByText('Four.')).toBeVisible()
  await asText()

  // Sent, read-only, and after a reload.
  await submit(page).click()
  await expect(lockLine(page)).toBeVisible()
  await asText()
  await page.reload()
  await expect(lockLine(page)).toBeVisible()
  await asText()

  // Change Answer: as text, to change from there.
  await page.getByRole('button', { name: 'Change Answer' }).click()
  await expect(lockLine(page)).toHaveCount(0)
  await asText()
  // Changed elsewhere, the edit is still the one you sent, so it opens as text again.
  await card.getByRole('radio', { name: 'Skip', exact: true }).check()
  await page.reload()
  await expect(card.getByRole('radio', { name: 'Skip', exact: true })).toBeChecked()
  await expect(card.getByRole('radio', { name: 'Skip', exact: true })).toBeEnabled()
  await asText()
  await approve(card).check()
  await edit(card).click()
  await expect(box).toHaveValue(MINE)
  await box.press('ControlOrMeta+a')
  await box.press('ArrowRight')
  await box.pressSequentially('More.')
  await expect(box).toHaveValue(`${MINE}More.`)
  await submit(page).click()
  await expect(lockLine(page)).toBeVisible()
  expect((await take()).at(-1)).toEqual({ drafts: { pr: { verdict: 'approve', edited: true, text: `${MINE}More.` } } })
})

test('draft_only_looked_at_is_not_edited', async ({ page }) => {
  // Opening the box, and typing back to the agent's own words, is no edit.
  await publish(svc, 'look', 'draft', 'Look', { drafts: [oneOfMany, { ...oneOfMany, id: 'two', name: 'Second' }] })
  await pair(page, svc, '/pages/look')
  const [first, second] = [cardOf(page, 'The PR'), cardOf(page, 'Second')]
  await edit(first).click()
  await show(first).click()
  await edit(second).click()
  await boxOf(page, 'Second').fill('Other words')
  await boxOf(page, 'Second').fill(AGENTS)
  for (const card of [first, second]) await approve(card).check()
  await page.reload()
  await expect(approve(first)).toBeChecked()
  await expect(main(page).getByRole('textbox', { name: /^Text of/ })).toHaveCount(0)
  await submit(page).click()
  await expect(lockLine(page)).toBeVisible()
  const sent = { verdict: 'approve', edited: false }
  expect(await take()).toEqual([{ drafts: { pr: sent, two: sent } }])
})

test('plain_draft_is_drawn_as_written', async ({ page }) => {
  const long = 'x'.repeat(400)
  const text = `# Not a heading\n\n  indented,  with   runs\tand a tab\n<b>raw</b> **stars**\n${long}\nlast line`
  await publish(svc, 'plain', 'draft', 'Plain', {
    drafts: [
      { id: 'a', target: 'T', name: 'Editable', text, why: 'It says what changed.', recommend: 'approve' },
      { id: 'b', target: 'T', name: 'Fixed', text, editable: false, markdown: false, why: 'It says what changed.', recommend: 'approve' },
    ],
  })
  await pair(page, svc, '/pages/plain')
  for (const width of [1280, 375]) {
    await page.setViewportSize({ width, height: 900 })
    for (const name of ['Editable', 'Fixed']) {
      const drawn = cardOf(page, name).locator('.draft-text')
      expect(await raw(drawn), name).toBe(text)
      expect(await drawn.evaluate((el) => el.children.length), name).toBe(0)
      // Its spaces and line breaks show, and a long line wraps in its box.
      expect(await drawn.evaluate((el: HTMLElement) => el.innerText), name).toBe(text)
      expect(await drawn.evaluate((el) => el.scrollWidth <= el.clientWidth), name).toBe(true)
    }
  }
  await expect(edit(cardOf(page, 'Fixed'))).toHaveCount(0)
})

for (const touch of [false, true]) {
  test(`edit_text_and_show_text_move_focus${touch ? ' on touch' : ' from the keyboard'}`, async ({ browser }) => {
    await publish(svc, 'focus', 'draft', 'Focus', { drafts: [oneOfMany, { ...oneOfMany, id: 'md', name: 'Rendered', markdown: true }] })
    const context = await browser.newContext(touch ? { viewport: { width: 375, height: 800 }, hasTouch: true, isMobile: true } : {})
    try {
      const page = await context.newPage()
      await pair(page, svc, '/pages/focus')
      for (const name of ['The PR', 'Rendered']) {
        const card = cardOf(page, name)
        const box = boxOf(page, name)
        const press = async (button: Locator) => {
          if (touch) return button.tap()
          await button.focus()
          await page.keyboard.press('Enter')
        }
        await press(edit(card))
        await expect(box).toBeFocused()
        // At the start, where you were reading.
        expect(await box.evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd, el.scrollTop])).toEqual([0, 0, 0])
        await page.keyboard.type('Now: ')
        await expect(box).toHaveValue(`Now: ${AGENTS}`)
        await press(show(card))
        await expect(box).toHaveCount(0)
        await expect(edit(card)).toBeFocused()
      }
    } finally {
      await context.close()
    }
  })
}

test('new_version_moves_nothing_in_an_open_draft_box', async ({ page }) => {
  const lines = Array.from({ length: 60 }, (_, i) => `Line ${i}`).join('\n')
  const one = { ...oneOfMany, id: 'one', name: 'First', limit: undefined, text: lines }
  const two = { ...one, id: 'two', name: 'Second' }
  await publish(svc, 'still', 'draft', 'Still', { summary: 'v1', drafts: [one, two] })
  await pair(page, svc, '/pages/still')
  let version = 1
  for (const [name, edited] of [['First', false], ['Second', true]] as const) {
    const box = boxOf(page, name)
    await edit(cardOf(page, name)).click()
    if (edited) await page.keyboard.type('Mine. ')
    await box.evaluate((el: HTMLTextAreaElement) => {
      el.setSelectionRange(100, 104, 'backward')
      el.scrollTop = 150
    })
    const state = () =>
      box.evaluate((el: HTMLTextAreaElement) => [document.activeElement === el, el.selectionStart, el.selectionEnd, el.selectionDirection, el.scrollTop, el.value])
    const before = await state()
    expect(before[0]).toBe(true)
    // The drafts change places twice, so each one is moved once.
    for (const drafts of [[two, one], [one, two], [two, { ...one, id: 'new', name: `New ${name}` }, one], [one, two]]) {
      version += 1
      await publish(svc, 'still', 'draft', 'Still', { summary: `v${version}`, drafts })
      await expect(main(page).getByText(`v${version}`, { exact: true })).toBeVisible()
      expect(await state(), `${name}, version ${version}`).toEqual(before)
    }
  }
  // Its own text rewritten under an open box you typed nothing in: the box stays, with the new text and the caret near by.
  const box = boxOf(page, 'First')
  await box.focus()
  await box.evaluate((el: HTMLTextAreaElement) => {
    el.setSelectionRange(100, 100)
    el.scrollTop = 150
  })
  await publish(svc, 'still', 'draft', 'Still', { summary: 'last', drafts: [{ ...one, text: `${lines}\nOne more` }, two] })
  await expect(box).toHaveValue(`${lines}\nOne more`)
  await expect(box).toBeFocused()
  expect(await box.evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd, el.scrollTop])).toEqual([100, 100, 150])
})

test('typing_goes_on_at_the_end_of_a_rewritten_draft', async ({ page }) => {
  // New words from the agent have no place for your caret: what you type next never lands in the middle of one.
  const data = (text: string) => ({ drafts: [{ ...pr, text }] })
  await publish(svc, 'rewrite', 'draft', 'Rewrite', data('Old words.'))
  await pair(page, svc, '/pages/rewrite')
  const card = cardOf(page, 'The PR')
  const box = boxOf(page, 'The PR')
  await edit(card).click()
  await page.keyboard.type('Mine ')
  await expect(box).toHaveValue('Mine Old words.')
  await publish(svc, 'rewrite', 'draft', 'Rewrite', data('Completely new words here.'))
  await expect(box).toHaveValue('Completely new words here.')
  await expect(box).toBeFocused()
  await page.keyboard.type(' And mine.')
  await expect(box).toHaveValue('Completely new words here. And mine.')
  await card.getByRole('tab', { name: 'Earlier Edits (1)' }).click()
  await expect(card.locator('.earlier-edit .draft-text')).toHaveText('Mine Old words.')
  await card.getByRole('tab', { name: 'Draft' }).click()

  // The words before the caret stay as they were: it stays after them, and so does what you type.
  await page.getByRole('button', { name: 'Reset to Agent Text' }).click()
  await box.focus()
  await box.evaluate((el: HTMLTextAreaElement) => el.setSelectionRange(10, 10))
  await publish(svc, 'rewrite', 'draft', 'Rewrite', data('Completely other words here.'))
  await expect(box).toHaveValue('Completely other words here.')
  await expect(box).toBeFocused()
  await page.keyboard.type(',')
  await expect(box).toHaveValue('Completely, other words here.')
})

test('draft_buttons_are_named_for_their_draft', async ({ page }) => {
  await publish(svc, 'names', 'draft', 'Names', { drafts: [oneOfMany, { ...oneOfMany, id: 'md', name: 'Rendered', markdown: true }] })
  await pair(page, svc, '/pages/names')
  // The visible words come first in the name, so it can still be said to press it.
  for (const [name, back] of [['The PR', 'Show Text'], ['Rendered', 'Show Rendered']] as const) {
    const toggle = cardOf(page, name).locator('.draft-title > button')
    await expect(toggle).toHaveText('Edit Text')
    await expect(toggle).toHaveAccessibleName(`Edit Text of ${name}`)
    await toggle.click()
    await expect(toggle).toHaveText(back)
    await expect(toggle).toHaveAccessibleName(back === 'Show Text' ? `Show Text of ${name}` : `Show Rendered Text of ${name}`)
    const reset = cardOf(page, name).locator('.draft-tools > button')
    await expect(reset).toHaveText('Reset to Agent Text')
    await expect(reset).toHaveAccessibleName(`Reset to Agent Text of ${name}`)
  }
})

test('restore_is_named_for_its_draft', async ({ page }) => {
  const drafts = (text: string) => ({ drafts: [{ ...oneOfMany, text }, { ...oneOfMany, id: 'md', name: 'Rendered', markdown: true, text }] })
  await publish(svc, 'restore', 'draft', 'Restore', drafts('One.'))
  await pair(page, svc, '/pages/restore')
  for (const name of ['The PR', 'Rendered']) {
    await edit(cardOf(page, name)).click()
    await boxOf(page, name).fill(`Mine for ${name}`)
  }
  await publish(svc, 'restore', 'draft', 'Restore', drafts('Two.'))
  for (const name of ['The PR', 'Rendered']) {
    await cardOf(page, name).getByRole('tab', { name: 'Earlier Edits (1)' }).click()
    const restore = cardOf(page, name).locator('.earlier-edit button')
    await expect(restore).toHaveText('Restore')
    await expect(restore).toHaveAccessibleName(`Restore Your Edit to Version 1 of ${name}`)
  }
  await page.getByRole('button', { name: 'Restore Your Edit to Version 1 of Rendered', exact: true }).click()
  await expect(boxOf(page, 'Rendered')).toHaveValue('Mine for Rendered')
  await expect(boxOf(page, 'Rendered')).toBeFocused()
  await cardOf(page, 'The PR').getByRole('tab', { name: 'Draft' }).click()
  await expect(boxOf(page, 'The PR')).toHaveValue('Two.')
})

test('read_only_form_closes_the_draft_box', async ({ page }) => {
  await publish(svc, 'shut', 'draft', 'Shut', { drafts: [pr] })
  await pair(page, svc, '/pages/shut')
  const card = cardOf(page, 'The PR')
  const box = boxOf(page, 'The PR')
  await edit(card).click()
  await page.keyboard.type('Half a ')
  const scroll = await page.evaluate(() => scrollY)
  await patchState(svc, 'shut', { closed: true })
  await expect(main(page).locator('.tag.closed')).toBeVisible()
  // Focus was in the box, which went: it is on the button in its place, and nothing scrolled.
  await expect(box).toHaveCount(0)
  await expect(edit(card)).toBeFocused()
  expect(await page.evaluate(() => scrollY)).toBe(scroll)
  // Edit Text still opens it, to read, and keeps focus, which a disabled box can't take.
  await page.keyboard.press('Enter')
  await expect(box).toBeDisabled()
  await expect(box).toHaveValue(AGENTS)
  await expect(show(card)).toBeFocused()
})

test('lock_leaves_an_open_draft_box_in_place', async ({ page }) => {
  const data = (summary: string) => ({ summary, drafts: [oneOfMany, { ...oneOfMany, id: 'next', name: 'The Next' }] })
  await publish(svc, 'held', 'draft', 'Held', data('One.'))
  await pair(page, svc, '/pages/held')
  const box = boxOf(page, 'The PR')
  await edit(cardOf(page, 'The PR')).click()
  await page.keyboard.type('Half a ')
  /** How far the next card sits below this one's top. */
  const drop = async () => (await cardOf(page, 'The Next').boundingBox())!.y - (await cardOf(page, 'The PR').boundingBox())!.y
  const before = await drop()
  const typed = `Half a ${AGENTS}`

  await patchState(svc, 'held', { rewriting: true, status: 'Starting over.' })
  await expect(main(page).getByText('The agent is rewriting this page.')).toBeVisible()
  await expect(box).toBeDisabled()
  await expect(box).toHaveValue(typed)
  expect(await drop()).toBe(before)
  // Focus went to no other control, so what you go on typing presses nothing.
  expect(await page.evaluate(() => document.activeElement?.closest('button, a, input') ?? null)).toBeNull()
  await page.keyboard.type('sentence ')
  await page.keyboard.press('Enter')
  await expect(box).toBeDisabled()
  await expect(box).toHaveValue(typed)

  // Dropped, and again with a new version: the box is still open, with your text to go on with.
  await patchState(svc, 'held', { rewriting: null })
  await expect(box).toBeEnabled()
  await expect(box).toHaveValue(typed)
  await patchState(svc, 'held', { rewriting: true })
  await expect(box).toBeDisabled()
  await publish(svc, 'held', 'draft', 'Held', data('Two.'))
  await expect(main(page).getByText('Two.')).toBeVisible()
  await expect(box).toBeEnabled()
  await expect(box).toHaveValue(typed)
  await box.pressSequentially('!')
  await expect(box).not.toHaveValue(typed)

  // Closed while it is locked: shown as text, as any closed page is.
  await patchState(svc, 'held', { rewriting: true })
  await expect(box).toBeDisabled()
  await patchState(svc, 'held', { closed: true })
  await expect(main(page).locator('.tag.closed')).toBeVisible()
  await expect(box).toHaveCount(0)
})

test('edit_picked_again_from_your_answer_opens_as_text', async ({ page }) => {
  // You sent it already, on version 1: on version 2 it is text to check, live and after a reload.
  await publish(svc, 'again', 'draft', 'Again', { summary: 'One.', drafts: [pr] })
  await pair(page, svc, '/pages/again')
  const card = cardOf(page, 'The PR')
  const box = boxOf(page, 'The PR')
  await edit(card).click()
  await box.fill('Sent words')
  await approve(card).check()
  await submit(page).click()
  await expect(lockLine(page)).toBeVisible()
  await publish(svc, 'again', 'draft', 'Again', { summary: 'Two.', drafts: [pr] })
  for (const step of ['live', 'reloaded', 'reloaded again']) {
    await expect(main(page).locator('.prefill-line'), step).toBeVisible()
    await expect(card.locator('.draft-text'), step).toHaveText('Sent words')
    await expect(box, step).toHaveCount(0)
    await page.reload()
  }
})

test('unsent_edit_checked_on_load_opens_in_its_box', async ({ page }) => {
  // Work sent on version 1 whose reply never came, with version 2 shown: it is checked first, and
  // the read of version 1 fails, so it carries over as work you haven't sent.
  await publish(svc, 'check', 'draft', 'Check', { summary: 'One.', drafts: [pr] })
  await pair(page, svc, '/pages/check')
  const card = cardOf(page, 'The PR')
  const box = boxOf(page, 'The PR')
  await edit(card).click()
  await box.fill('Checked words')
  await approve(card).check()
  let reached = false
  await page.route('**/api/pages/check/answers', async (route) => {
    await route.fetch()
    reached = true
  })
  await page.route(`${svc.origin}/api/pages/check`, () => {})
  await submit(page).click()
  await expect.poll(() => reached).toBe(true)
  await publish(svc, 'check', 'draft', 'Check', { summary: 'Two.', drafts: [pr] })
  await page.unroute(`${svc.origin}/api/pages/check`)
  let fail: () => void = () => {}
  const gate = new Promise<void>((done) => (fail = done))
  await page.route('**/api/pages/check/versions/1', async (route) => {
    await gate
    await route.fulfill({ status: 500, contentType: 'application/json', body: '{"code":"internal","detail":"no"}' })
  })
  await page.reload()
  await expect(main(page).getByText('Checking your last answer…')).toBeVisible()
  await expect(card.locator('.draft-text')).toHaveText(AGENTS)
  fail()
  await expect(box).toHaveValue('Checked words')
  await expect(box).toBeEnabled()
})

// Earlier edits (fix-lost-draft-edits): what you typed is on offer until you submit.

const rewrite = (id: string, text: string) => publish(svc, id, 'draft', 'Earlier', { drafts: [{ ...pr, text }] })
const tab = (card: Locator, name: string | RegExp) => card.getByRole('tab', { name })
const stored = (page: Page, id: string) => page.evaluate((key) => localStorage.getItem(key), `ao:earlier:${id}`)
/** The earlier edits listed, each as its version's line and its text exactly, newest first. Leaves the list open. */
async function listed(card: Locator): Promise<[string, string][]> {
  await tab(card, /^Earlier Edits/).click()
  return card.locator('.earlier-edit').evaluateAll((els) =>
    els.map((el): [string, string] => [el.querySelector('summary > span')!.textContent!, el.querySelector('.draft-text')!.textContent!]),
  )
}
/** Edits the draft of a new page to `mine`, and has the agent rewrite it: the edit is on offer on version 2. */
async function setAside(page: Page, id: string, mine: string): Promise<{ card: Locator; box: Locator }> {
  await rewrite(id, 'One.')
  await pair(page, svc, `/pages/${id}`)
  const [card, box] = [cardOf(page, 'The PR'), boxOf(page, 'The PR')]
  await expect(card.getByRole('tab')).toHaveCount(0)
  await edit(card).click()
  await box.fill(mine)
  await rewrite(id, 'Two.')
  await expect(box).toHaveValue('Two.')
  return { card, box }
}

test('second_rewrite_keeps_the_first_earlier_edit', async ({ page }) => {
  const { card, box } = await setAside(page, 'twice', MINE)
  await box.press('ControlOrMeta+a')
  await box.press('ArrowRight')
  await box.pressSequentially('x')
  await rewrite('twice', 'Three.')
  await expect(box).toHaveValue('Three.')
  // The box you were typing in is the same one, still with focus.
  await expect(box).toBeFocused()
  const both: [string, string][] = [['Your edit to version 2', 'Two.x'], ['Your edit to version 1', MINE]]
  expect(await listed(card)).toEqual(both)
  await page.reload()
  expect(await listed(card)).toEqual(both)
})

test('reload_keeps_earlier_edits', async ({ page }) => {
  const { card } = await setAside(page, 'reload', MINE)
  await page.reload()
  await expect(tab(card, 'Draft')).toHaveAttribute('aria-selected', 'true')
  expect(await listed(card)).toEqual([['Your edit to version 1', MINE]])
  // Rewritten while no tab was open.
  await page.goto('about:blank')
  await rewrite('reload', 'Three.')
  await page.goto(`${svc.origin}/pages/reload`)
  expect(await listed(card)).toEqual([['Your edit to version 1', MINE]])
})

test('prefill_keeps_earlier_edits', async ({ page }) => {
  // Answered with one edit, then edited again with Change Answer: the next version is picked from
  // the answer, which offers the edit it sent, beside the one set aside.
  await rewrite('pre', 'One.')
  await pair(page, svc, '/pages/pre')
  const [card, box] = [cardOf(page, 'The PR'), boxOf(page, 'The PR')]
  await edit(card).click()
  await box.fill('Sent words')
  await approve(card).check()
  await submit(page).click()
  await expect(lockLine(page)).toBeVisible()
  await page.getByRole('button', { name: 'Change Answer' }).click()
  await edit(card).click()
  await box.fill('Changed after sending')
  await rewrite('pre', 'Two.')
  await expect(tab(card, 'Earlier Edits (2)')).toBeVisible()
  expect((await listed(card)).map(([, text]) => text).sort()).toEqual(['Changed after sending', 'Sent words'])
  // The pre-fill offers the sent edit again on each version and load: it stays one.
  await rewrite('pre', 'Three.')
  await page.reload()
  await expect(tab(card, 'Earlier Edits (2)')).toBeVisible()
})

test('restore_keeps_what_you_typed_since', async ({ page }) => {
  const { card, box } = await setAside(page, 'swap', MINE)
  await box.fill('Second edit')
  await listed(card)
  await card.getByRole('button', { name: /^Restore/ }).click()
  await expect(box).toHaveValue(MINE)
  await expect(box).toBeFocused()
  expect(await listed(card)).toEqual([['Your edit to version 2', 'Second edit']])
  // And back, after a reload.
  await page.reload()
  await listed(card)
  await card.getByRole('button', { name: /^Restore/ }).click()
  await expect(box).toHaveValue('Second edit')
  expect(await listed(card)).toEqual([['Your edit to version 2', MINE]])
  // Nothing typed in its place: the list, and its tabs, are gone.
  await tab(card, 'Draft').click()
  await card.getByRole('button', { name: /^Reset/ }).click()
  await listed(card)
  await card.getByRole('button', { name: /^Restore/ }).click()
  await expect(box).toHaveValue(MINE)
  await expect(card.getByRole('tab')).toHaveCount(0)
  expect(await stored(page, 'swap')).toBeNull()
})

test('submit_clears_the_earlier_edits_it_showed', async ({ page }) => {
  const { card } = await setAside(page, 'sent', MINE)
  await approve(card).check()
  // Refused: still on offer.
  await page.route('**/api/pages/sent/answers', (route) =>
    route.fulfill({ status: 400, contentType: 'application/json', body: '{"code":"invalid_data","detail":"no"}' }),
  )
  await submit(page).click()
  await expect(main(page).locator('.problem')).toContainText('invalid_data')
  expect(await listed(card)).toEqual([['Your edit to version 1', MINE]])
  await page.unroute('**/api/pages/sent/answers')
  await submit(page).click()
  await expect(lockLine(page)).toBeVisible()
  await expect(card.getByRole('tab')).toHaveCount(0)
  await expect(card.locator('.draft-text')).toHaveText('Two.')
  expect(await stored(page, 'sent')).toBeNull()
  await page.reload()
  await expect(lockLine(page)).toBeVisible()
  await expect(card.getByRole('tab')).toHaveCount(0)
  await page.getByRole('button', { name: 'Change Answer' }).click()
  await expect(lockLine(page)).toHaveCount(0)
  await expect(card.getByRole('tab')).toHaveCount(0)
})

test('sent_edit_rewritten_before_the_reply_is_listed', async ({ page }) => {
  const { card, box } = await setAside(page, 'race', MINE)
  await box.fill('Sent words')
  await approve(card).check()
  let release: () => void = () => {}
  const gate = new Promise<void>((done) => (release = done))
  let saved = false
  await page.route('**/api/pages/race/answers', async (route) => {
    const response = await route.fetch()
    saved = true
    await gate
    await route.fulfill({ response })
  })
  await submit(page).click()
  await expect.poll(() => saved).toBe(true)
  await rewrite('race', 'Three.')
  await expect(card.locator('.draft-text')).toHaveText('Three.')
  release()
  await expect(main(page).getByRole('status').filter({ hasText: /./ })).toContainText('Your answer was saved for version 2')
  await expect(tab(card, 'Earlier Edits (1)')).toBeVisible()
  expect(await listed(card)).toEqual([['Your edit to version 2', 'Sent words']])
})

for (const later of [false, true]) test(`reload_mid_send_clears_earlier_edits${later ? ' with a new version' : ''}`, async ({ page }) => {
  const { card } = await setAside(page, 'mid', MINE)
  await approve(card).check()
  let saved = false
  await page.route('**/api/pages/mid/answers', async (route) => {
    await route.fetch()
    saved = true
  })
  // The page's reads are held back, so nothing tells this tab before it reloads.
  await page.route(`${svc.origin}/api/pages/mid`, () => {})
  await submit(page).click()
  await expect.poll(() => saved).toBe(true)
  expect(await stored(page, 'mid')).toContain('kept *exactly*')
  // The form is read-only until the reply: nothing is restored under it.
  expect(await listed(card)).toEqual([['Your edit to version 1', MINE]])
  await expect(card.getByRole('button', { name: /^Restore/ })).toBeDisabled()
  if (later) await rewrite('mid', 'Three.')
  await page.unroute(`${svc.origin}/api/pages/mid`)
  await page.reload()
  if (later) await expect(card.locator('.draft-text')).toHaveText('Three.')
  else await expect(lockLine(page)).toBeVisible()
  await expect(main(page).getByText('Checking your last answer…')).toHaveCount(0)
  await expect(card.getByRole('tab')).toHaveCount(0)
  expect(await stored(page, 'mid')).toBeNull()
})

test('reload_after_the_rewrite_clears_earlier_edits', async ({ page }) => {
  // As above, but the tab has drawn the new version before it reloads.
  const { card } = await setAside(page, 'seen', MINE)
  await approve(card).check()
  let saved = false
  await page.route('**/api/pages/seen/answers', async (route) => {
    await route.fetch()
    saved = true
  })
  await submit(page).click()
  await expect.poll(() => saved).toBe(true)
  await rewrite('seen', 'Three.')
  await expect(card.locator('.draft-text')).toHaveText('Three.')
  await page.reload()
  await expect(card.locator('.draft-text')).toHaveText('Three.')
  await expect(card.getByRole('tab')).toHaveCount(0)
  expect(await stored(page, 'seen')).toBeNull()
})

test('submit_in_another_tab_keeps_this_tabs_earlier_edits', async ({ page, context }) => {
  await rewrite('tabs', 'One.')
  await pair(page, svc, '/pages/tabs')
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/tabs`)
  const [card, box] = [cardOf(page, 'The PR'), boxOf(page, 'The PR')]
  await edit(card).click()
  await box.fill(MINE)
  await expect(cardOf(other, 'The PR').locator('.draft-text')).toHaveText('One.')
  await rewrite('tabs', 'Two.')
  await expect(tab(card, 'Earlier Edits (1)')).toBeVisible()
  // The other tab never listed the edit, so its Submit doesn't take it.
  await expect(cardOf(other, 'The PR').locator('.draft-text')).toHaveText('Two.')
  await expect(cardOf(other, 'The PR').getByRole('tab')).toHaveCount(0)
  await approve(cardOf(other, 'The PR')).check()
  // This tab sees the send start and end in storage before it reads the page that lists the answer.
  let release: () => void = () => {}
  const gate = new Promise<void>((done) => (release = done))
  await page.route(`${svc.origin}/api/pages/tabs`, async (route) => {
    await gate
    await route.continue()
  })
  await submit(other).click()
  await expect(lockLine(other)).toBeVisible()
  release()
  await expect(lockLine(page)).toBeVisible()
  expect(await listed(card)).toEqual([['Your edit to version 1', MINE]])
  await page.reload()
  await expect(lockLine(page)).toBeVisible()
  expect(await listed(card)).toEqual([['Your edit to version 1', MINE]])
})

test('earlier_edit_waits_for_a_draft_that_comes_back', async ({ page }) => {
  const { card } = await setAside(page, 'back', MINE)
  await publish(svc, 'back', 'draft', 'Earlier', { summary: 'Without it.', drafts: [{ ...pr, id: 'other', name: 'Other' }] })
  await expect(main(page).getByText('Without it.')).toBeVisible()
  await expect(main(page).getByRole('tab')).toHaveCount(0)
  await rewrite('back', 'Four.')
  expect(await listed(card)).toEqual([['Your edit to version 1', MINE]])
})

test('deleted_page_drops_earlier_edits', async ({ page }) => {
  // Deleted by its agent while you look at it, then by you.
  const { card } = await setAside(page, 'gone', MINE)
  expect(await stored(page, 'gone')).not.toBeNull()
  expect((await cli(svc, 'delete', 'gone', '--session', SESSION)).code).toBe(0)
  await expect(card).toHaveCount(0)
  await expect.poll(() => stored(page, 'gone')).toBeNull()
  await rewrite('gone', 'Again.')
  await page.goto(`${svc.origin}/pages/gone`)
  await edit(card).click()
  await boxOf(page, 'The PR').fill(MINE)
  await rewrite('gone', 'Again, reworded.')
  await expect(tab(card, 'Earlier Edits (1)')).toBeVisible()
  await main(page).getByRole('button', { name: 'Delete', exact: true }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete', exact: true }).click()
  await expect(page).toHaveURL(`${svc.origin}/`)
  expect(await stored(page, 'gone')).toBeNull()
})

test('closed_page_drops_earlier_edits', async ({ page }) => {
  const { card } = await setAside(page, 'done', MINE)
  await listed(card)
  await card.locator('summary').focus()
  await patchState(svc, 'done', { closed: true })
  await expect(main(page).locator('.tag.closed')).toBeVisible()
  await expect(card.getByRole('tab')).toHaveCount(0)
  await expect(card.locator('.draft-text')).toHaveText('Two.')
  // Focus was in the list, which went.
  await expect(card.locator('.draft-title > button')).toBeFocused()
  expect(await stored(page, 'done')).toBeNull()
})

test('earlier_edits_open_in_a_tab', async ({ page }) => {
  const { card, box } = await setAside(page, 'tabs', MINE)
  await box.fill('Second edit')
  await rewrite('tabs', 'Three.')
  await expect(box).toHaveValue('Three.')
  await listed(card)
  await expect(box).toHaveCount(0)
  const texts = card.locator('.earlier-edit .draft-text')
  // Of two, neither is opened for you.
  await expect(texts.first()).toBeHidden()
  await card.getByText('Your edit to version 1').click()
  await expect(texts.last()).toBeVisible()
  await expect(texts.first()).toBeHidden()
  // A new version leaves the tab and the edit as you had them.
  await publish(svc, 'tabs', 'draft', 'Earlier', { summary: 'Fourth.', drafts: [{ ...pr, text: 'Four.' }] })
  await expect(main(page).getByText('Fourth.')).toBeVisible()
  await expect(texts.last()).toBeVisible()
  await expect(tab(card, 'Earlier Edits (2)')).toHaveAttribute('aria-selected', 'true')
  // No verdict on a text you can't see.
  await expect(card.getByRole('radio')).toHaveCount(0)
  // The button on the title row goes back to the draft, as it says.
  await show(card).click()
  await expect(card.locator('.draft-text')).toHaveText('Four.')
  await expect(tab(card, 'Draft')).toHaveAttribute('aria-selected', 'true')
})

test('earlier_edits_tab_from_the_keyboard', async ({ page }) => {
  const { card } = await setAside(page, 'keys', MINE)
  await tab(card, 'Draft').focus()
  await page.keyboard.press('ArrowRight')
  await expect(tab(card, 'Earlier Edits (1)')).toBeFocused()
  await expect(tab(card, 'Earlier Edits (1)')).toHaveAttribute('aria-selected', 'true')
  // The only edit is open, so Restore is two stops away.
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await expect(card.getByRole('button', { name: 'Restore Your Edit to Version 1 of The PR' })).toBeFocused()
  await tab(card, 'Earlier Edits (1)').focus()
  // With a modifier a key is the browser's, such as its Back.
  await page.keyboard.press('Shift+ArrowLeft')
  await expect(tab(card, 'Earlier Edits (1)')).toBeFocused()
  await page.keyboard.press('Home')
  await expect(tab(card, 'Draft')).toBeFocused()
  await expect(boxOf(page, 'The PR')).toHaveValue('Two.')
})

test('edited_tag_shows_while_the_text_is_yours', async ({ page }) => {
  await rewrite('tag', 'One.')
  await pair(page, svc, '/pages/tag')
  const [card, box] = [cardOf(page, 'The PR'), boxOf(page, 'The PR')]
  const tags = card.locator('.card-head > .tag')
  await expect(tags).toHaveText(['PR Description'])
  await edit(card).click()
  await expect(tags).toHaveText(['PR Description'])
  await box.pressSequentially('x')
  await expect(tags).toHaveText(['PR Description', 'Edited'])
  // Typed back to the agent's text, it is the agent's again.
  await box.press('Backspace')
  await expect(tags).toHaveText(['PR Description'])
  await box.fill(MINE)
  await show(card).click()
  await expect(tags).toHaveText(['PR Description', 'Edited'])
  const [target, edited] = await tags.evaluateAll((els) => els.map((el) => el.getBoundingClientRect().toJSON() as DOMRect))
  expect(edited!.top).toBe(target!.top)
  expect(edited!.left - target!.right).toBeCloseTo(8, 1)
  await page.reload()
  await expect(tags).toHaveText(['PR Description', 'Edited'])
  await card.getByRole('button', { name: /^Reset/ }).click()
  await expect(tags).toHaveText(['PR Description'])
  // Rewritten, the draft is the agent's, though your edit is on offer; restored, it is yours.
  await box.fill(MINE)
  await rewrite('tag', 'Two.')
  await expect(tab(card, 'Earlier Edits (1)')).toBeVisible()
  await expect(tags).toHaveText(['PR Description', 'Changed'])
  // It is about the draft, so it stays while the list is open.
  await box.fill('Again')
  await listed(card)
  await expect(tags).toHaveText(['PR Description', 'Edited', 'Changed'])
  await card.getByRole('button', { name: /^Restore/ }).click()
  await expect(tags).toHaveText(['PR Description', 'Edited', 'Changed'])
  await approve(card).check()
  await submit(page).click()
  await expect(lockLine(page)).toBeVisible()
  await expect(tags).toHaveText(['PR Description', 'Edited'])
})
