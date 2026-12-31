import { type BrowserContext, type Locator, type Page, type Route, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  addAsset,
  cli,
  fixture,
  halt,
  pair,
  patchState,
  pngBytes,
  publish,
  publishFixture,
  restart,
  socket,
  startService,
  stopService,
} from './harness'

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

const main = (page: Page) => page.locator('main')
/** The Approve button where the agent recommends approving: the tag is part of its name. */
const APPROVE = 'Approve Recommended'
const radio = (page: Page, name: string) => page.getByRole('radio', { name, exact: true })
/** A radio inside the fieldset named `group` (a question, an ask's decision, a draft's verdict). */
const inGroup = (page: Page, group: string, name: string) =>
  page.getByRole('group', { name: group, exact: true }).getByRole('radio', { name, exact: true })
/** Opens the box of the draft named `name`, which shows its text until you press Edit Text. */
const editText = (page: Page, name: string) =>
  main(page)
    .locator('section.draft', { has: page.getByRole('heading', { name, exact: true }) })
    .getByRole('button', { name: 'Edit Text' })
    .click()
const saved = (page: Page) => main(page).getByRole('status').filter({ hasText: 'Your answer was saved.' })
const staged = (page: Page, id: string) => page.evaluate((key) => localStorage.getItem(key), `ao:staged:${id}`)

/** Questions as the options fixture shapes them, for pages the tests change between versions. */
const question = (id: string, title: string, options: string[]) => ({
  id,
  title,
  options: options.map((o) => ({ id: o.toLowerCase(), name: o })),
})
const TWO_QUESTIONS = {
  summary: 'First version.',
  questions: [question('db', 'Database', ['Postgres', 'MySQL']), question('host', 'Host', ['AWS', 'GCP'])],
}

/** The Submitted tags on the form. */
const tags = (page: Page) => main(page).locator('.tag.submitted')
/** The option card holding the radio named `name`. */
const optionOf = (page: Page, name: string) => main(page).locator('.option', { has: radio(page, name) })
/** The Submitted tag right after the inline choice named `name` in the group named `group`. */
const choiceTag = (page: Page, group: string, name: string) =>
  page
    .getByRole('group', { name: group, exact: true })
    .locator('label.choice', { has: page.getByRole('radio', { name, exact: true }) })
    .locator('+ .tag.submitted')

/** The line over a form pre-picked from your last answer. */
const prefillLine = (page: Page) => main(page).locator('.prefill-line')
const PREFILLED_FROM_1 = 'Picked from your answer to version 1. Check each item before you submit.'

/** Picks both of `TWO_QUESTIONS`'s questions. */
async function pickBoth(page: Page): Promise<void> {
  await radio(page, 'MySQL').check()
  await radio(page, 'GCP').check()
}

test('sent_other_answer_is_read_only', async ({ page }) => {
  const options = [{ id: 'a', name: 'Alpha' }, { id: 'b', name: 'Beta' }]
  await publish(svc, 'other-q', 'options', 'A Question', { questions: [{ id: 'q', title: 'Which?', options }] })
  await publish(svc, 'other-b', 'blocks', 'A Block', { blocks: [{ type: 'choice', id: 'q', label: 'Which?', options, other: true }] })
  await pair(page, svc, '/pages/other-q')
  for (const id of ['other-q', 'other-b']) {
    await page.goto(`${svc.origin}/pages/${id}`)
    const text = page.getByRole('textbox', { name: 'Other answer for Which?' })
    await radio(page, 'Other').check()
    await text.fill('Neither')
    await expect(text).toBeEnabled()
    await main(page).getByRole('button', { name: /^Submit/ }).click()
    await expect(saved(page)).toBeVisible()
    for (const name of ['Alpha', 'Beta', 'Other']) await expect(radio(page, name), `${id} ${name}`).toBeDisabled()
    await expect(radio(page, 'Other')).toBeChecked()
    await expect(text).toBeDisabled()
    await expect(text).toHaveValue('Neither')
  }
})

test('answers_each_question_type_end_to_end', async ({ page }) => {
  for (const name of ['options', 'decisions', 'plan', 'draft']) await publishFixture(svc, `e2e-${name}`, fixture(name))
  await pair(page, svc, '/pages/e2e-options')

  await radio(page, 'Direct AWS Read').check()
  await inGroup(page, 'Rollout Order', 'Other').check()
  await page.getByRole('textbox', { name: 'Other answer for Rollout Order' }).fill('After lab-04')
  await page.getByRole('textbox', { name: 'Note' }).fill('Thanks')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()

  await page.goto(`${svc.origin}/pages/e2e-decisions`)
  await inGroup(page, 'Decision on Delete CloudConsole Volume on Lab-01', APPROVE).check()
  await inGroup(page, 'Decision on Post the Evidence Comment', 'Reject').check()
  await page.getByRole('textbox', { name: 'Note on Post the Evidence Comment' }).fill('Wait for Monday')
  await inGroup(page, 'Decision on Split Metrics Clean-up Into Its Own Item', 'Reject').check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()

  await page.goto(`${svc.origin}/pages/e2e-plan`)
  await radio(page, 'Per App').check()
  await radio(page, 'One Day').check()
  await radio(page, 'Request Changes').check()
  await page.getByRole('textbox', { name: 'Note' }).fill('Soak longer')
  await page.getByRole('button', { name: 'Submit Review' }).click()
  await expect(saved(page)).toBeVisible()

  await page.goto(`${svc.origin}/pages/e2e-draft`)
  await radio(page, 'Ready').check()
  await radio(page, 'Create It for Me').check()
  await editText(page, 'Lower Trace Sampling on Lab-02')
  await page.getByRole('textbox', { name: 'Text of Lower Trace Sampling on Lab-02' }).fill('Short PR text')
  await inGroup(page, 'Verdict on Lower Trace Sampling on Lab-02', APPROVE).check()
  await inGroup(page, 'Verdict on Heads-Up to Systematic', 'Change').check()
  await page.getByRole('textbox', { name: 'Note on Heads-Up to Systematic' }).fill('Friendlier')
  await page.getByRole('button', { name: 'Submit Review' }).click()
  await expect(saved(page)).toBeVisible()

  const taken = await take()
  const byPage = Object.fromEntries(taken.map((t) => [t.page, t]))
  expect(taken).toHaveLength(4)
  for (const t of taken) {
    expect(t.kind).toBe('answer')
    expect(t.version).toBe(1)
    expect(t.by_person).toBe(true)
  }
  expect(byPage['e2e-options']?.data).toEqual({ answers: { secrets: 'irsa' }, other: { order: 'After lab-04' }, note: 'Thanks' })
  expect(byPage['e2e-decisions']?.data).toEqual({
    decisions: { 'delete-pvc': { choice: 'Approve' }, evidence: { choice: 'Reject', note: 'Wait for Monday' }, split: { choice: 'Reject' } },
  })
  expect(byPage['e2e-plan']?.data).toEqual({ answers: { gate: 'app', wait: '1d' }, verdict: 'changes', note: 'Soak longer' })
  expect(byPage['e2e-draft']?.data).toEqual({
    answers: { 'pr-mode': 'ready', slack: 'create' },
    drafts: {
      pr: { verdict: 'approve', edited: true, text: 'Short PR text' },
      slack: { verdict: 'change', edited: false, note: 'Friendlier' },
    },
  })
})

test('submit_names_the_missing_question', async ({ page }) => {
  await publishFixture(svc, 'missing', fixture('options'))
  const posts: string[] = []
  page.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/answers')) posts.push(r.url())
  })
  await pair(page, svc, '/pages/missing')
  await radio(page, 'Direct AWS Read').check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(page.getByRole('alert')).toHaveText('Answer “Rollout Order” first.')
  expect(posts).toEqual([])
  expect(await take()).toEqual([])
})

test('closed_page_disables_submit', async ({ page }) => {
  await publishFixture(svc, 'closing', fixture('options'))
  await pair(page, svc, '/pages/closing')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await radio(page, 'Direct AWS Read').check()
  await expect(submit).toBeEnabled()
  await expect.poll(() => staged(page, 'closing')).not.toBeNull()

  await patchState(svc, 'closing', { closed: true })
  await expect(submit).toBeDisabled()
  // A closed page keeps no staged work.
  await expect.poll(() => staged(page, 'closing')).toBeNull()
})

test('option_card_picks_from_anywhere_on_it', async ({ page }) => {
  await publishFixture(svc, 'whole-card', fixture('options'))
  await pair(page, svc, '/pages/whole-card')
  const card = (name: string) => main(page).locator('.option').filter({ has: radio(page, name) })

  // The summary, a pro and the card's own padding all pick the option.
  await card('Direct AWS Read').getByText('Pods read Secrets Manager with IRSA.').click()
  await expect(radio(page, 'Direct AWS Read')).toBeChecked()
  await expect(radio(page, 'Direct AWS Read')).toBeFocused()
  expect(await radio(page, 'Direct AWS Read').evaluate((e) => e.matches(':focus-visible')), 'no keyboard ring on a click').toBe(false)
  await card('Secrets Library + Hydrate Job').getByText('No new IAM').click()
  await expect(radio(page, 'Secrets Library + Hydrate Job')).toBeChecked()
  await card('Direct AWS Read').click({ position: { x: 600, y: 6 } })
  await expect(radio(page, 'Direct AWS Read')).toBeChecked()
  await expect(radio(page, 'Direct AWS Read')).toBeFocused()

  // So does the Other card, and typing in its box keeps it picked.
  const first = main(page).locator('section.question').first()
  const other = first.getByRole('radio', { name: 'Other', exact: true })
  await first.locator('.option.other').click({ position: { x: 600, y: 6 } })
  await expect(other).toBeChecked()
  await first.getByRole('textbox', { name: /^Other answer for / }).click()
  await expect(other).toBeChecked()
  await card('Direct AWS Read').getByText('Pods read Secrets Manager with IRSA.').click()

  // Selecting text in a card doesn't pick it.
  const summary = card('Secrets Library + Hydrate Job').getByText('Same path as the other labs.')
  const box = (await summary.boundingBox())!
  await page.mouse.move(box.x + 2, box.y + box.height / 2)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width - 2, box.y + box.height / 2, { steps: 5 })
  await page.mouse.up()
  await expect(radio(page, 'Secrets Library + Hydrate Job')).not.toBeChecked()

  // A closed page's cards pick nothing.
  await patchState(svc, 'whole-card', { closed: true })
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeDisabled()
  await card('Secrets Library + Hydrate Job').getByText('No new IAM').click()
  await expect(radio(page, 'Secrets Library + Hydrate Job')).not.toBeChecked()
})

test('race_banner_names_saved_version', async ({ page }) => {
  await publish(svc, 'race', 'options', 'Race', TWO_QUESTIONS)
  await pair(page, svc, '/pages/race')
  await pickBoth(page)
  // The answer reaches the service (and is saved for version 1); its reply
  // is held until version 2 has been published and has reached the page.
  await page.route('**/api/pages/race/answers', async (route) => {
    const reply = await route.fetch()
    await publish(svc, 'race', 'options', 'Race', { ...TWO_QUESTIONS, summary: 'Second version.' })
    await expect(main(page).getByText('Second version.')).toBeVisible()
    await route.fulfill({ response: reply })
  })
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(main(page).getByRole('status').filter({ hasText: /./ })).toHaveText('Your answer was saved for version 1; version 2 has just arrived.')
  // Version 2 isn't the version you answered: it is open, with no Submitted tags.
  await expect(radio(page, 'Postgres')).toBeEnabled()
  await expect(main(page).locator('.tag.submitted')).toHaveCount(0)
  await expect(main(page).getByText('Read Only', { exact: true })).toHaveCount(0)
  // It starts from your answer to version 1.
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  const taken = await take()
  expect(taken.map((t) => t.version)).toEqual([1])
})

test('staged_choices_carry_over_and_changes_are_highlighted', async ({ page }) => {
  await publish(svc, 'carry', 'options', 'Carry', TWO_QUESTIONS)
  await pair(page, svc, '/pages/carry')
  await pickBoth(page)

  // Version 2 rewords Host and adds Cache.
  await publish(svc, 'carry', 'options', 'Carry', {
    questions: [
      question('db', 'Database', ['Postgres', 'MySQL']),
      question('host', 'Where Should It Run?', ['AWS', 'GCP']),
      question('cache', 'Cache', ['Redis', 'None']),
    ],
  })
  const card = (title: string) => main(page).locator('section.question', { has: page.getByRole('heading', { name: title, exact: true }) })
  await expect(card('Cache')).toBeVisible()
  // The unchanged question keeps its pick; the reworded one is cleared, so you pick again.
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).not.toBeChecked()
  await expect(radio(page, 'AWS')).not.toBeChecked()
  await expect(card('Where Should It Run?').getByText('Changed', { exact: true })).toBeVisible()
  await expect(card('Cache').getByText('New', { exact: true })).toBeVisible()
  await expect(card('Database').locator('.tag.mark')).toHaveCount(0)
  // A later version that changes neither keeps both marks until you have seen them answered.
  await publish(svc, 'carry', 'options', 'Carry', {
    summary: 'Third version.',
    questions: [
      question('db', 'Database', ['Postgres', 'MySQL']),
      question('host', 'Where Should It Run?', ['AWS', 'GCP']),
      question('cache', 'Cache', ['Redis', 'None']),
    ],
  })
  await expect(main(page).getByText('Third version.')).toBeVisible()
  await expect(card('Where Should It Run?').getByText('Changed', { exact: true })).toBeVisible()
  await expect(card('Cache').getByText('New', { exact: true })).toBeVisible()

  // A draft whose agent text changed loses its verdict, and your edit is offered back.
  const draft = { drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text: 'Agent text one.' }] }
  await publish(svc, 'carry-draft', 'draft', 'Carry Draft', draft)
  await page.goto(`${svc.origin}/pages/carry-draft`)
  const editor = page.getByRole('textbox', { name: 'Text of The PR' })
  await editText(page, 'The PR')
  await editor.fill('My own words.')
  await radio(page, 'Approve').check()
  await publish(svc, 'carry-draft', 'draft', 'Carry Draft', { drafts: [{ ...draft.drafts[0], text: 'Agent text two.' }] })
  await expect(editor).toHaveValue('Agent text two.')
  await expect(radio(page, 'Approve')).not.toBeChecked()
  const earlier = main(page).locator('.earlier-edit')
  await main(page).getByRole('tab', { name: 'Earlier Edits (1)' }).click()
  await expect(earlier.getByText('Your edit to version 1')).toBeVisible()
  await expect(earlier.locator('.draft-text')).toHaveText('My own words.')
  await earlier.getByRole('button', { name: 'Restore' }).click()
  await expect(editor).toHaveValue('My own words.')
  await expect(earlier).toHaveCount(0)
})

test('plan_summary_change_clears_staged_approve', async ({ page }) => {
  const plan = { summary: 'Ship it on Friday.', sections: [{ heading: 'Rollout', body: 'One region at a time.' }], questions: [] }
  await publish(svc, 'plan-head', 'plan', 'Rollout Plan', plan)
  await pair(page, svc, '/pages/plan-head')
  const approve = radio(page, 'Approve Plan')
  await approve.check()
  const header = main(page).locator('header.page-head')
  await expect(header.locator('.tag.mark')).toHaveCount(0)

  // Version 2 changes only the summary.
  await publish(svc, 'plan-head', 'plan', 'Rollout Plan', { ...plan, summary: 'Ship it on Monday.' })
  await expect(header.getByText('Ship it on Monday.')).toBeVisible()
  await expect(header.getByText('Changed', { exact: true })).toBeVisible()
  await expect(approve).not.toBeChecked()
  await expect(main(page).locator('.plan-section .tag.mark')).toHaveCount(0)
})

test('submit_disabled_until_version_shown_is_current', async ({ page }) => {
  await publish(svc, 'held', 'options', 'Held', TWO_QUESTIONS)
  await pair(page, svc, '/pages/held')
  await pickBoth(page)
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await expect(submit).toBeEnabled()

  // Hold the next read of the page; its event still arrives.
  let release: () => void = () => {}
  const gate = new Promise<void>((r) => (release = r))
  await page.route('**/api/pages/held', async (route) => {
    await gate
    await route.continue()
  })
  await publish(svc, 'held', 'options', 'Held', { ...TWO_QUESTIONS, summary: 'Second version.' })
  await expect(submit).toBeDisabled()
  await expect(main(page).getByText('First version.')).toBeVisible()

  release()
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(submit).toBeEnabled()
})

test('stale_refusal_reloads_and_keeps_staged_choices', async ({ page }) => {
  await publish(svc, 'stale', 'options', 'Stale', TWO_QUESTIONS)
  await pair(page, svc, '/pages/stale')
  await pickBoth(page)
  // Version 2 is published before the held answer reaches the service.
  let held = true
  await page.route('**/api/pages/stale/answers', async (route) => {
    if (held) {
      held = false
      await publish(svc, 'stale', 'options', 'Stale', { ...TWO_QUESTIONS, summary: 'Second version.' })
    }
    await route.continue()
  })
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(main(page).getByRole('status').filter({ hasText: /./ })).toHaveText(
    'The page changed before your answer was saved. Review the marked changes and submit again.',
  )
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  expect(await take()).toEqual([])

  // Submitting again answers version 2.
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  expect((await take()).map((t) => [t.version, t.data])).toEqual([[2, { answers: { db: 'mysql', host: 'gcp' } }]])
})

test('outbox_retries_with_same_client_id', async ({ page }) => {
  await publish(svc, 'outage', 'options', 'Outage', TWO_QUESTIONS)
  const clientIds: string[] = []
  page.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/api/pages/outage/answers')) {
      clientIds.push((JSON.parse(r.postData() ?? '{}') as { client_id: string }).client_id)
    }
  })
  // The page's timers run only when the test says: the outbox's own retry
  // (1 s away) never fires, so only the stream's reconnect can send it.
  await page.clock.install()
  await pair(page, svc, '/pages/outage')
  await pickBoth(page)
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await page.clock.pauseAt(Date.now() + 1_000)

  await halt(svc)
  await submit.click()
  await expect(main(page).getByText('Not sent yet')).toBeVisible()
  // A second press can't make a second answer.
  await expect(submit).toBeDisabled()
  await submit.click({ force: true })

  await restart(svc)
  // The stream's first reconnect is 250 ms after the drop; the outbox's retry is 1 s after the failure.
  await page.clock.runFor(300)
  await expect(saved(page)).toBeVisible({ timeout: 10_000 })
  await expect(main(page).getByText('Not sent yet')).toHaveCount(0)
  expect(clientIds.length).toBeGreaterThanOrEqual(2)
  expect(new Set(clientIds).size).toBe(1)
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.data).toEqual({ answers: { db: 'mysql', host: 'gcp' } })
})

test('answer_sent_after_leaving_and_returning_is_handled_once', async ({ page }) => {
  await publish(svc, 'away', 'options', 'Away Page', TWO_QUESTIONS)
  await pair(page, svc, '/pages/away')
  await pickBoth(page)
  const submit = page.getByRole('button', { name: 'Submit Decisions' })

  await halt(svc)
  await submit.click()
  await expect(main(page).getByText('Not sent yet')).toBeVisible()
  // While it waits, the choices are read-only: an edit now would never be sent.
  await expect(radio(page, 'Postgres')).toBeDisabled()

  // Leave and come back inside the app, so the tab (and its outbox) stays.
  await page.getByRole('link', { name: 'All Pages' }).click()
  await page.getByRole('link', { name: 'Away Page' }).first().click()
  await restart(svc)

  // The view you came back to hears the reply: saved, your answer on the form, staged work gone, and no second answer possible.
  await expect(saved(page)).toBeVisible({ timeout: 15_000 })
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(readOnly(page)).toBeVisible()
  await expect(submit).toBeDisabled()
  expect(await staged(page, 'away')).toBeNull()
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.data).toEqual({ answers: { db: 'mysql', host: 'gcp' } })
})

test('reply_heard_before_the_page_read_still_says_saved', async ({ page }) => {
  await publish(svc, 'first', 'options', 'First Page', TWO_QUESTIONS)
  await pair(page, svc, '/pages/first')
  await pickBoth(page)
  await halt(svc)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(main(page).getByText('Not sent yet')).toBeVisible()

  // The view you come back to reads its page only once the answer's reply is in, so it hears
  // the reply before it has its page.
  let replied!: () => void
  const reply = new Promise<void>((done) => (replied = done))
  page.on('requestfinished', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/api/pages/first/answers')) {
      void r.response().then((res) => res?.ok() && replied())
    }
  })
  await page.route(`${svc.origin}/api/pages/first`, async (route) => {
    await reply
    await route.continue()
  })
  await page.getByRole('link', { name: 'All Pages' }).click()
  await page.getByRole('link', { name: 'First Page' }).first().click()
  await restart(svc)

  await expect(saved(page)).toBeVisible({ timeout: 15_000 })
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeDisabled()
  expect(await staged(page, 'first')).toBeNull()
  expect(await take()).toHaveLength(1)
})

test('two_tabs_store_one_answer', async ({ page, context }) => {
  await publish(svc, 'tabs', 'options', 'Tabs', TWO_QUESTIONS)
  const clientIds: string[] = []
  context.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/api/pages/tabs/answers')) {
      clientIds.push((JSON.parse(r.postData() ?? '{}') as { client_id: string }).client_id)
    }
  })
  const submit = (p: Page) => p.getByRole('button', { name: 'Submit Decisions' })
  await pair(page, svc, '/pages/tabs')
  const open = await context.newPage()
  await open.goto(`${svc.origin}/pages/tabs`)
  await expect(radio(open, 'MySQL')).toBeVisible()

  // Answers can't get through; reads still can.
  const answers = '**/api/pages/tabs/answers'
  await context.route(answers, (route) => route.abort())
  await pickBoth(page)
  await submit(page).click()
  await expect(main(page).getByText('Not sent yet')).toBeVisible()
  // The tab already open shows that answer and says it is on its way, but stays usable,
  // since the tab sending it may close before its reply.
  await expect(radio(open, 'MySQL')).toBeChecked()
  await expect(main(open).getByText('Submitted in another tab')).toBeVisible()
  await expect(radio(open, 'MySQL')).toBeEnabled()
  await expect(submit(open)).toBeEnabled()
  // A tab opened now that submits the same work sends it with the same client id.
  const late = await context.newPage()
  await late.goto(`${svc.origin}/pages/tabs`)
  await expect(radio(late, 'GCP')).toBeChecked()
  await submit(late).click()
  await expect(main(late).getByText('Not sent yet')).toBeVisible()

  // So does the open tab, if you press Submit there too.
  await submit(open).click()
  await expect(main(open).getByText('Not sent yet')).toBeVisible()

  await context.unroute(answers)
  for (const tab of [page, late, open]) await expect(saved(tab)).toBeVisible({ timeout: 15_000 })
  // Each tab shows the one answer stored, read-only.
  await expect(radio(open, 'MySQL')).toBeChecked()
  await expect(main(open).getByText('Submitted in another tab')).toHaveCount(0)
  for (const tab of [page, late, open]) {
    await expect(readOnly(tab)).toBeVisible()
    await expect(submit(tab)).toBeDisabled()
  }
  expect(await staged(page, 'tabs')).toBeNull()
  expect(clientIds.length).toBeGreaterThanOrEqual(2)
  expect(new Set(clientIds).size).toBe(1)
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.data).toEqual({ answers: { db: 'mysql', host: 'gcp' } })
})

test('reload_keeps_staged_choices_and_draft_edits', async ({ page }) => {
  await publishFixture(svc, 'keep', fixture('draft'))
  await pair(page, svc, '/pages/keep')
  await radio(page, 'Draft').check()
  await radio(page, 'I\'ll Send It Myself').check()
  const editor = page.getByRole('textbox', { name: 'Text of Lower Trace Sampling on Lab-02' })
  await editText(page, 'Lower Trace Sampling on Lab-02')
  await editor.fill('Kept across a reload')
  await inGroup(page, 'Verdict on Heads-Up to Systematic', 'Skip').check()

  await page.reload()
  await expect(radio(page, 'Draft')).toBeChecked()
  await expect(radio(page, 'I\'ll Send It Myself')).toBeChecked()
  await expect(editor).toHaveValue('Kept across a reload')
  await expect(inGroup(page, 'Verdict on Heads-Up to Systematic', 'Skip')).toBeChecked()

  await inGroup(page, 'Verdict on Lower Trace Sampling on Lab-02', APPROVE).check()
  await page.getByRole('button', { name: 'Submit Review' }).click()
  await expect(saved(page)).toBeVisible()
  expect(await staged(page, 'keep')).toBeNull()

  // Changed work is kept; changed back to what you sent, it is no work to keep.
  await changeAnswer(page).click()
  await inGroup(page, 'Verdict on Heads-Up to Systematic', APPROVE).check()
  await expect.poll(() => staged(page, 'keep')).not.toBeNull()
  await inGroup(page, 'Verdict on Heads-Up to Systematic', 'Skip').check()
  await expect.poll(() => staged(page, 'keep')).toBeNull()
})

/** The answer rows listed on the page. */
const answerRows = (page: Page) =>
  page.getByRole('region', { name: 'Answers and Messages' }).getByRole('listitem').filter({ hasText: 'Answer' })

/** Counts, in the page, the fewest radios ever checked at once from now on. */
async function watchChecked(page: Page): Promise<() => Promise<number>> {
  await page.evaluate(() => {
    const w = window as unknown as { __fewest: number }
    w.__fewest = Infinity
    const look = () => {
      w.__fewest = Math.min(w.__fewest, document.querySelectorAll('main input[type=radio]:checked').length)
      requestAnimationFrame(look)
    }
    look()
  })
  return () => page.evaluate(() => (window as unknown as { __fewest: number }).__fewest)
}

test('submitted_picks_stay_on_the_form', async ({ page }) => {
  await publish(svc, 'stay', 'options', 'Stay', TWO_QUESTIONS)
  await pair(page, svc, '/pages/stay')
  await pickBoth(page)
  const fewest = await watchChecked(page)
  // The page read that lists the answer is held until the reply is in.
  let release: () => void = () => {}
  const gate = new Promise<void>((r) => (release = r))
  await page.route(`${svc.origin}/api/pages/stay`, async (route) => {
    await gate
    await route.continue()
  })
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(tags(page)).toHaveCount(2)
  await expect(optionOf(page, 'MySQL').locator('.tag.submitted')).toHaveText('Submitted')
  await expect(optionOf(page, 'GCP').locator('.tag.submitted')).toHaveText('Submitted')
  // Each tag describes its control.
  await expect(radio(page, 'MySQL')).toHaveAccessibleDescription('Submitted')
  await expect(radio(page, 'Postgres')).toHaveAccessibleDescription('')
  expect(await staged(page, 'stay')).toBeNull()

  release()
  await expect(answerRows(page)).toHaveCount(1)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  expect(await fewest()).toBe(2)
  await page.unroute(`${svc.origin}/api/pages/stay`)

  await page.reload()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(optionOf(page, 'MySQL').locator('.tag.submitted')).toHaveCount(1)
  await expect(optionOf(page, 'GCP').locator('.tag.submitted')).toHaveCount(1)
  await expect(tags(page)).toHaveCount(2)
  expect(await staged(page, 'stay')).toBeNull()
})

test('each_type_shows_its_submitted_answer', async ({ page }) => {
  for (const name of ['decisions', 'plan', 'draft']) await publishFixture(svc, `back-${name}`, fixture(name))
  await pair(page, svc, '/pages/back-decisions')
  const evidence = page.getByRole('textbox', { name: 'Note on Post the Evidence Comment' })
  await inGroup(page, 'Decision on Delete CloudConsole Volume on Lab-01', APPROVE).check()
  await inGroup(page, 'Decision on Post the Evidence Comment', 'Reject').check()
  await evidence.fill('Wait for Monday')
  await inGroup(page, 'Decision on Split Metrics Clean-up Into Its Own Item', 'Reject').check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await page.reload()
  await expect(inGroup(page, 'Decision on Delete CloudConsole Volume on Lab-01', APPROVE)).toBeChecked()
  await expect(inGroup(page, 'Decision on Post the Evidence Comment', 'Reject')).toBeChecked()
  await expect(evidence).toHaveValue('Wait for Monday')
  await expect(inGroup(page, 'Decision on Split Metrics Clean-up Into Its Own Item', 'Reject')).toBeChecked()
  await expect(tags(page)).toHaveCount(3)
  await expect(choiceTag(page, 'Decision on Post the Evidence Comment', 'Reject')).toHaveCount(1)
  await expect(inGroup(page, 'Decision on Post the Evidence Comment', 'Reject')).toHaveAccessibleDescription('Submitted')

  await page.goto(`${svc.origin}/pages/back-plan`)
  const otherText = page.getByRole('textbox', { name: 'Other answer for Gate Placement' })
  await inGroup(page, 'Gate Placement', 'Other').check()
  await otherText.fill('Per namespace')
  await radio(page, 'One Day').check()
  await radio(page, 'Request Changes').check()
  await page.getByRole('textbox', { name: 'Note' }).fill('Soak longer')
  await page.getByRole('button', { name: 'Submit Review' }).click()
  await expect(saved(page)).toBeVisible()
  await page.reload()
  await expect(inGroup(page, 'Gate Placement', 'Other')).toBeChecked()
  await expect(otherText).toHaveValue('Per namespace')
  await expect(radio(page, 'One Day')).toBeChecked()
  await expect(radio(page, 'Request Changes')).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Note' })).toHaveValue('Soak longer')
  await expect(tags(page)).toHaveCount(3)
  await expect(optionOf(page, 'Other').locator('.tag.submitted')).toHaveCount(1)
  await expect(choiceTag(page, 'Verdict', 'Request Changes')).toHaveCount(1)
  await expect(radio(page, 'Request Changes')).toHaveAccessibleDescription('Submitted')
  await expect(inGroup(page, 'Gate Placement', 'Other')).toHaveAccessibleDescription('Submitted')

  await page.goto(`${svc.origin}/pages/back-draft`)
  const editor = page.getByRole('textbox', { name: 'Text of Lower Trace Sampling on Lab-02' })
  await radio(page, 'Ready').check()
  await radio(page, 'Create It for Me').check()
  await editText(page, 'Lower Trace Sampling on Lab-02')
  await editor.fill('Short PR text')
  await inGroup(page, 'Verdict on Lower Trace Sampling on Lab-02', APPROVE).check()
  await inGroup(page, 'Verdict on Heads-Up to Systematic', 'Skip').check()
  await page.getByRole('button', { name: 'Submit Review' }).click()
  await expect(saved(page)).toBeVisible()
  await page.reload()
  await expect(radio(page, 'Ready')).toBeChecked()
  await expect(radio(page, 'Create It for Me')).toBeChecked()
  // Sent, it opens as text again; the box still opens, read-only.
  await editText(page, 'Lower Trace Sampling on Lab-02')
  await expect(editor).toHaveValue('Short PR text')
  await expect(inGroup(page, 'Verdict on Lower Trace Sampling on Lab-02', APPROVE)).toBeChecked()
  await expect(inGroup(page, 'Verdict on Heads-Up to Systematic', 'Skip')).toBeChecked()
  await expect(tags(page)).toHaveCount(4)
  await expect(choiceTag(page, 'Verdict on Lower Trace Sampling on Lab-02', APPROVE)).toHaveCount(1)
  await expect(choiceTag(page, 'Verdict on Heads-Up to Systematic', 'Skip')).toHaveCount(1)
  await expect(inGroup(page, 'Verdict on Heads-Up to Systematic', 'Skip')).toHaveAccessibleDescription('Submitted')
})

test('closed_page_shows_your_submitted_answer', async ({ page }) => {
  await publish(svc, 'done', 'options', 'Done', TWO_QUESTIONS)
  await pair(page, svc, '/pages/done')
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await patchState(svc, 'done', { closed: true, result: { heading: 'What Happened', text: 'Went with MySQL.', rows: [] } })
  await expect(main(page).getByRole('heading', { name: 'What Happened' })).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeDisabled()
  await expect(tags(page)).toHaveCount(2)
  await expect(main(page).getByText('Read Only', { exact: true })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Change Answer' })).toHaveCount(0)
  await page.reload()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeDisabled()
})

/** The card of the question or ask titled `title`. */
const cardOf = (page: Page, title: string) =>
  main(page).locator('section.card', { has: page.getByRole('heading', { name: title, exact: true }) })

test('new_version_pre_picks_from_your_last_answer', async ({ page }) => {
  await publish(svc, 'pre', 'options', 'Pre', TWO_QUESTIONS)
  await pair(page, svc, '/pages/pre')
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await expect(answerRows(page)).toHaveCount(1)

  // Version 2 changes Host's options.
  await publish(svc, 'pre', 'options', 'Pre', {
    summary: 'Second version.',
    questions: [question('db', 'Database', ['Postgres', 'MySQL']), question('host', 'Host', ['AWS', 'GCP', 'Azure'])],
  })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)
  await expect(radio(page, 'MySQL')).toBeChecked()
  for (const name of ['AWS', 'GCP', 'Azure']) await expect(radio(page, name)).not.toBeChecked()
  await expect(cardOf(page, 'Host').getByText('Changed', { exact: true })).toBeVisible()
  await expect(main(page).locator('.tag.submitted')).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeEnabled()
  // The list still has your answer to version 1.
  await expect(answerRows(page)).toHaveCount(1)
  await expect(answerRows(page)).toContainText('Version 1')
  // It survives a reload.
  await page.reload()
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)
  await expect(radio(page, 'MySQL')).toBeChecked()
  // A change of yours makes it your work: the line goes.
  await radio(page, 'Azure').check()
  await expect(prefillLine(page)).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeChecked()
})

test('untouched_prefill_is_redone_on_the_next_version', async ({ page }) => {
  const ask = (id: string, name: string, change: string) => ({ id, name, change, reason: 'It is next.', ifRejected: 'It stays undone.' })
  const v1 = { asks: [ask('one', 'First Step', 'Do one.'), ask('two', 'Second Step', 'Do two.')] }
  await publish(svc, 'redo', 'decisions', 'Redo', v1)
  await pair(page, svc, '/pages/redo')
  const noteOn = (name: string) => page.getByRole('textbox', { name: `Note on ${name}` })
  await inGroup(page, 'Decision on First Step', APPROVE).check()
  await noteOn('First Step').fill('Go')
  await inGroup(page, 'Decision on Second Step', 'Reject').check()
  await noteOn('Second Step').fill('Not yet')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await expect(answerRows(page)).toHaveCount(1)

  // Version 2 changes nothing you answered: everything is pre-picked, and left alone.
  await publish(svc, 'redo', 'decisions', 'Redo', { ...v1, summary: 'Second version.' })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)
  await expect(noteOn('Second Step')).toHaveValue('Not yet')

  // Version 3 changes the second step: it is pre-picked from version 1 again, so its note goes.
  await publish(svc, 'redo', 'decisions', 'Redo', {
    summary: 'Third version.',
    asks: [ask('one', 'First Step', 'Do one.'), ask('two', 'Second Step', 'Do two, carefully.')],
  })
  await expect(main(page).getByText('Third version.')).toBeVisible()
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)
  await expect(inGroup(page, 'Decision on First Step', APPROVE)).toBeChecked()
  await expect(noteOn('First Step')).toHaveValue('Go')
  await expect(inGroup(page, 'Decision on Second Step', 'Reject')).not.toBeChecked()
  await expect(noteOn('Second Step')).toHaveValue('')
  await expect(cardOf(page, 'Second Step').getByText('Changed', { exact: true })).toBeVisible()
})

test('pruned_version_pre_picks_nothing', async ({ page }) => {
  await publish(svc, 'pruned', 'options', 'Pruned', TWO_QUESTIONS)
  await pair(page, svc, '/pages/pruned')
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  // Away from the page while 11 more versions are published: the store keeps the last 10.
  await page.getByRole('link', { name: 'All Pages' }).click()
  for (let n = 2; n <= 12; n++) await publish(svc, 'pruned', 'options', 'Pruned', { ...TWO_QUESTIONS, summary: `Version ${n}.` })
  const gone = page.waitForResponse((r) => r.url().endsWith('/api/pages/pruned/versions/1'))
  await page.goto(`${svc.origin}/pages/pruned`)
  await expect(main(page).getByText('Version 12.')).toBeVisible()
  expect((await gone).status()).toBe(409)
  await expect(main(page).locator('input[type=radio]:checked')).toHaveCount(0)
  await expect(prefillLine(page)).toHaveCount(0)
})

test('prefill_never_overwrites_your_picks', async ({ page }) => {
  await publish(svc, 'slow', 'options', 'Slow', TWO_QUESTIONS)
  await pair(page, svc, '/pages/slow')
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await expect(answerRows(page)).toHaveCount(1)

  // The read of version 1 is held while you pick on version 2.
  let release: () => void = () => {}
  const gate = new Promise<void>((r) => (release = r))
  let asked = false
  await page.route('**/api/pages/slow/versions/1', async (route) => {
    asked = true
    await gate
    await route.continue()
  })
  await publish(svc, 'slow', 'options', 'Slow', { ...TWO_QUESTIONS, summary: 'Second version.' })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect.poll(() => asked).toBe(true)
  await radio(page, 'Postgres').check()
  const read = page.waitForEvent('requestfinished', (r) => r.url().endsWith('/api/pages/slow/versions/1'))
  release()
  await read
  // Give the page time to deal with the read before looking.
  await page.evaluate(() => new Promise((done) => setTimeout(done, 250)))
  await expect(radio(page, 'Postgres')).toBeChecked()
  await expect(radio(page, 'AWS')).not.toBeChecked()
  await expect(radio(page, 'GCP')).not.toBeChecked()
  await expect(prefillLine(page)).toHaveCount(0)
})

test('new_id_for_same_words_starts_empty', async ({ page }) => {
  await publish(svc, 'renamed', 'options', 'Renamed', TWO_QUESTIONS)
  await pair(page, svc, '/pages/renamed')
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await expect(answerRows(page)).toHaveCount(1)

  // Version 2 asks Database again word for word, under a new id; Host is unchanged.
  await publish(svc, 'renamed', 'options', 'Renamed', {
    summary: 'Second version.',
    questions: [question('database', 'Database', ['Postgres', 'MySQL']), question('host', 'Host', ['AWS', 'GCP'])],
  })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).not.toBeChecked()
  await expect(radio(page, 'Postgres')).not.toBeChecked()
  await expect(cardOf(page, 'Database').getByText('New', { exact: true })).toBeVisible()
})

const readOnly = (page: Page) => main(page).getByText('Read Only', { exact: true })
const lockLine = (page: Page) => main(page).locator('.lock-line')
const changeAnswer = (page: Page) => page.getByRole('button', { name: 'Change Answer' })
const WAITING = /^Read Only Submitted at \d{1,2}:\d{2} (am|pm)\. Waiting for the agent to take it\.$/
const WORKING = /^Read Only Submitted at \d{1,2}:\d{2} (am|pm)\. The agent has your answer and is working on it\.$/

/** A service with the debug build's test hooks, for setting an answer aside. */
async function withHooks(): Promise<void> {
  await stopService(svc)
  svc = await startService({ hooks: true })
}

/**
 * Sets aside `SESSION`'s unfinished answers, as a Stop does: a bare run is
 * opened for the session, stopped from the paired `page`, then closed.
 */
async function setAside(page: Page, id: string): Promise<void> {
  const opened = await socket(svc, 'POST', '/test-hooks/open-run', { session: SESSION })
  expect(opened.status).toBe(200)
  const stopped = await page.evaluate(async (pageId) => {
    const res = await fetch(`/api/pages/${encodeURIComponent(pageId)}/stop`, {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      body: '{}',
    })
    return (await res.json()) as { set_aside: number }
  }, id)
  expect(stopped.set_aside).toBe(1)
  expect((await socket(svc, 'POST', '/test-hooks/close-run', { run: (opened.body as { run: string }).run })).status).toBe(200)
}

test('form_is_read_only_until_the_agent_replies', async ({ page }) => {
  await publish(svc, 'lock', 'options', 'Lock', TWO_QUESTIONS)
  await pair(page, svc, '/pages/lock')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  // Nothing answered yet: no Change Answer.
  await expect(changeAnswer(page)).toHaveCount(0)
  await pickBoth(page)
  await submit.click()
  await expect(saved(page)).toBeVisible()
  await changeAnswer(page).focus()

  await expect(readOnly(page)).toBeVisible()
  await expect(lockLine(page)).toHaveText(WAITING)
  // Announced as it changes, without taking focus.
  await expect(lockLine(page)).toHaveAttribute('aria-live', 'polite')
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeDisabled()
  await expect(submit).toBeDisabled()
  await expect(changeAnswer(page)).not.toHaveAttribute('aria-disabled', 'true')

  // Taken: the agent is working on it.
  expect(await take()).toHaveLength(1)
  await expect(lockLine(page)).toHaveText(WORKING)
  await expect(changeAnswer(page)).toBeFocused()

  // A status is no reply.
  await patchState(svc, 'lock', { status: 'Reading your answer.' })
  await expect(main(page).getByText('Reading your answer.')).toBeVisible()
  await expect(readOnly(page)).toBeVisible()
  await expect(radio(page, 'GCP')).toBeDisabled()
  await expect(changeAnswer(page)).toBeFocused()

  // A result is: the form unlocks, your picks still on it.
  await patchState(svc, 'lock', { result: { heading: 'What Happened', text: 'Went with MySQL.', rows: [] } })
  await expect(main(page).getByRole('heading', { name: 'What Happened' })).toBeVisible()
  await expect(readOnly(page)).toHaveCount(0)
  await expect(lockLine(page)).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(changeAnswer(page)).toHaveAttribute('aria-disabled', 'true')
  await expect(changeAnswer(page)).toHaveAccessibleDescription('Available while your answer waits for the agent')
  await expect(changeAnswer(page)).toBeFocused()

  // So is a new version: open, your picks carried.
  await publish(svc, 'lock', 'options', 'Lock', { ...TWO_QUESTIONS, summary: 'Second version.' })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(readOnly(page)).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(changeAnswer(page)).toHaveAttribute('aria-disabled', 'true')
  await expect(changeAnswer(page)).toBeFocused()
})

test('set_aside_answer_unlocks_the_form', async ({ page }) => {
  await withHooks()
  await publish(svc, 'aside', 'options', 'Aside', TWO_QUESTIONS)
  await pair(page, svc, '/pages/aside')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await pickBoth(page)
  await submit.click()
  await expect(saved(page)).toBeVisible()
  await expect(readOnly(page)).toBeVisible()

  await setAside(page, 'aside')
  await expect(answerRows(page)).toContainText('Set Aside')
  await expect(readOnly(page)).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(submit).toBeEnabled()

  // The same picks go again, as a new answer.
  await submit.click()
  await expect(answerRows(page)).toHaveCount(2)
  await expect(readOnly(page)).toBeVisible()
  const taken = await take()
  expect(taken.map((t) => t.data)).toEqual([{ answers: { db: 'mysql', host: 'gcp' } }])
})

test('set_aside_resend_refused_as_stale_keeps_the_picks', async ({ page }) => {
  await withHooks()
  await publish(svc, 'aside-stale', 'options', 'Aside Stale', TWO_QUESTIONS)
  await pair(page, svc, '/pages/aside-stale')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await pickBoth(page)
  await submit.click()
  await expect(saved(page)).toBeVisible()
  await setAside(page, 'aside-stale')
  await expect(answerRows(page)).toContainText('Set Aside')
  await expect(submit).toBeEnabled()

  // Version 2, with the same questions, is published before the resend reaches the service.
  let held = true
  await page.route('**/api/pages/aside-stale/answers', async (route) => {
    if (held) {
      held = false
      await publish(svc, 'aside-stale', 'options', 'Aside Stale', { ...TWO_QUESTIONS, summary: 'Second version.' })
    }
    await route.continue()
  })
  await submit.click()
  await expect(main(page).getByRole('status').filter({ hasText: /./ })).toHaveText(
    'The page changed before your answer was saved. Review the marked changes and submit again.',
  )
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(readOnly(page)).toHaveCount(0)
  // Your own work, carried: no pre-fill.
  await expect(prefillLine(page)).toHaveCount(0)
  await expect(submit).toBeEnabled()
  expect(await take()).toEqual([])
})

test('set_aside_answer_from_a_closed_tab_goes_again_as_new', async ({ page, context }) => {
  await withHooks()
  await publish(svc, 'aside-closed', 'options', 'Aside Closed', TWO_QUESTIONS)
  await pair(page, svc, '/pages/aside-closed')
  await pickBoth(page)
  // The answer is saved, but the tab closes before its reply.
  const cut = await cutOffAfterSubmit(page, 'aside-closed')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect.poll(() => cut.reached()).toBe(true)
  await page.close()

  // The answer is set aside before the page is opened again.
  const again = await context.newPage()
  await again.goto(`${svc.origin}/`)
  await setAside(again, 'aside-closed')
  await again.goto(`${svc.origin}/pages/aside-closed`)
  await expect(answerRows(again)).toContainText('Set Aside')
  await expect(readOnly(again)).toHaveCount(0)
  await expect(radio(again, 'MySQL')).toBeChecked()
  await expect(radio(again, 'GCP')).toBeChecked()
  expect(await staged(again, 'aside-closed')).toBeNull()

  // The same picks go again, as a new answer.
  await again.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(answerRows(again)).toHaveCount(2)
  await expect(readOnly(again)).toBeVisible()
  expect((await take()).map((t) => t.data)).toEqual([{ answers: { db: 'mysql', host: 'gcp' } }])
})

/** Records, in order, the client id of every answer a tab of `context` sends to page `id`. */
function clientIdsSent(context: BrowserContext, id: string): string[] {
  const ids: string[] = []
  context.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith(`/api/pages/${id}/answers`)) {
      ids.push((JSON.parse(r.postData() ?? '{}') as { client_id: string }).client_id)
    }
  })
  return ids
}

/** The client id kept with page `id`'s staged work while it is on its way, if any. */
const storedSending = async (page: Page, id: string) =>
  (JSON.parse((await staged(page, id)) ?? 'null') as { sending?: string } | null)?.sending

test('set_aside_resend_survives_a_reload', async ({ page, context }) => {
  await withHooks()
  await publish(svc, 'aside-reload', 'options', 'Aside Reload', TWO_QUESTIONS)
  const sent = clientIdsSent(context, 'aside-reload')
  await pair(page, svc, '/pages/aside-reload')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await pickBoth(page)
  await submit.click()
  await expect(saved(page)).toBeVisible()
  await setAside(page, 'aside-reload')
  await expect(answerRows(page)).toContainText('Set Aside')
  await expect(submit).toBeEnabled()

  // The same picks go again, under a new client id, and never reach the service.
  const answers = '**/api/pages/aside-reload/answers'
  await page.route(answers, () => {})
  await submit.click()
  await expect.poll(() => sent.length).toBe(2)
  const resend = sent[1]
  expect(resend).not.toBe(sent[0])
  await expect.poll(() => storedSending(page, 'aside-reload')).toBe(resend)

  // The held request dies with the tab's document; the page lists only the set-aside answer.
  await page.reload()
  await page.unroute(answers)
  await expect(answerRows(page)).toHaveCount(1)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(submit).toBeEnabled()
  // Still on its way as far as anyone knows: kept, with its client id.
  expect(await storedSending(page, 'aside-reload')).toBe(resend)

  await submit.click()
  await expect(answerRows(page)).toHaveCount(2)
  await expect(readOnly(page)).toBeVisible()
  expect(sent[2]).toBe(resend)
  expect((await take()).map((t) => t.data)).toEqual([{ answers: { db: 'mysql', host: 'gcp' } }])
})

test('set_aside_resend_survives_another_tab', async ({ page, context }) => {
  await withHooks()
  await publish(svc, 'aside-tabs', 'options', 'Aside Tabs', TWO_QUESTIONS)
  const sent = clientIdsSent(context, 'aside-tabs')
  const submit = (p: Page) => p.getByRole('button', { name: 'Submit Decisions' })
  await pair(page, svc, '/pages/aside-tabs')
  await pickBoth(page)
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  await setAside(page, 'aside-tabs')
  await expect(answerRows(page)).toContainText('Set Aside')
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/aside-tabs`)
  await expect(answerRows(other)).toContainText('Set Aside')

  // The first tab sends the same picks again; that send is held on its way.
  const held: Route[] = []
  await page.route('**/api/pages/aside-tabs/answers', (route) => void held.push(route))
  await submit(page).click()
  await expect.poll(() => sent.length).toBe(2)
  const resend = sent[1]
  expect(resend).not.toBe(sent[0])
  await expect.poll(() => held.length).toBe(1)
  await expect(main(other).getByText('Submitted in another tab')).toBeVisible()

  // The second tab reads the page again, then the first tab closes before its send gets out.
  await patchState(svc, 'aside-tabs', { status: 'Looking at it.' })
  await expect(main(other).getByText('Looking at it.')).toBeVisible()
  // The held send is ended first: closing a tab drops its routes, which can let a held request
  // through to the service. The outbox would try again only a second later.
  await held[0]!.abort()
  await page.close()

  // The next read still lists only the set-aside answer, and the second tab keeps the resend.
  await patchState(svc, 'aside-tabs', { status: 'Still looking.' })
  await expect(main(other).getByText('Still looking.')).toBeVisible()
  await expect(answerRows(other)).toHaveCount(1)
  await expect(main(other).getByText('Submitted in another tab')).toBeVisible()
  await expect(radio(other, 'MySQL')).toBeChecked()
  await expect(radio(other, 'GCP')).toBeChecked()
  expect(await storedSending(other, 'aside-tabs')).toBe(resend)

  // Its Submit sends the resend's client id.
  await expect(submit(other)).toBeEnabled()
  const before = sent.length
  await submit(other).click()
  await expect(answerRows(other)).toHaveCount(2)
  await expect(readOnly(other)).toBeVisible()
  expect(sent[before]).toBe(resend)
  expect((await take()).map((t) => t.data)).toEqual([{ answers: { db: 'mysql', host: 'gcp' } }])
})

const NOTHING_CHANGED = 'Nothing changed since you submitted'

test('change_answer_unlocks_the_form', async ({ page }) => {
  await publish(svc, 'change', 'options', 'Change', TWO_QUESTIONS)
  await pair(page, svc, '/pages/change')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await pickBoth(page)
  await submit.click()
  await expect(saved(page)).toBeVisible()
  await expect(readOnly(page)).toBeVisible()

  await changeAnswer(page).click()
  await expect(readOnly(page)).toHaveCount(0)
  await expect(radio(page, 'Postgres')).toBeEnabled()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'Postgres')).toBeFocused()
  await expect(submit).toBeDisabled()
  await expect(submit).toHaveAccessibleDescription(NOTHING_CHANGED)
  await expect(main(page).getByText(NOTHING_CHANGED)).toBeVisible()
  await expect(changeAnswer(page)).toHaveAttribute('aria-disabled', 'true')

  await radio(page, 'Postgres').check()
  await expect(submit).toBeEnabled()
  await expect(main(page).getByText(NOTHING_CHANGED)).toHaveCount(0)
  // The Submitted tag stays on the pick you sent.
  await expect(optionOf(page, 'MySQL').locator('.tag.submitted')).toHaveCount(1)
  await expect(optionOf(page, 'Postgres').locator('.tag.submitted')).toHaveCount(0)
  // Unavailable now: pressing it does nothing.
  await changeAnswer(page).click({ force: true })
  await expect(radio(page, 'Postgres')).toBeChecked()
  await expect(submit).toBeEnabled()
})

/** Submits the page's form as it stands, then presses Change Answer. */
async function submitAndChange(page: Page, button: string): Promise<void> {
  await page.getByRole('button', { name: button }).click()
  await expect(readOnly(page)).toBeVisible()
  await changeAnswer(page).click()
  await expect(readOnly(page)).toHaveCount(0)
}

test('change_answer_passes_over_an_asks_mockup', async ({ page }) => {
  const images = [{ asset: await addAsset(svc, pngBytes(40, 20, [200, 30, 30, 255])), alt: 'Red' }]
  await publish(svc, 'change-ask', 'decisions', 'Change Ask', { asks: [{ id: 'a', name: 'Rename it', change: 'One.', reason: 'It reads better.', ifRejected: 'The name stays.', images }] })
  await pair(page, svc, '/pages/change-ask')
  await radio(page, 'Reject').check()
  await submitAndChange(page, 'Submit Decisions')
  await expect(radio(page, APPROVE)).toBeFocused()
  // Space picks; it doesn't open the picture.
  await page.keyboard.press('Space')
  await expect(radio(page, APPROVE)).toBeChecked()
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('change_answer_passes_over_content_blocks', async ({ page }) => {
  const asset = await addAsset(svc, pngBytes(40, 20, [200, 30, 30, 255]))
  const lines = Array.from({ length: 80 }, (_, i) => `let line_${i} = ${i};`)
  const patch = ['diff --git a/a.rs b/a.rs', '--- a/a.rs', '+++ b/a.rs', `@@ -0,0 +1,${lines.length} @@`, ...lines.map((l) => `+${l}`), ''].join('\n')
  const image = { type: 'image', images: [{ asset, alt: 'Red', label: 'Before' }, { asset, alt: 'Red again', label: 'After' }] }
  const code = { type: 'code', language: 'rust', title: 'a.rs', source: lines.join('\n') }
  const fold = { type: 'group', title: 'More', folded: true, blocks: [{ type: 'field', id: 'hidden', label: 'Anything else?', optional: true }] }
  const broken = { type: 'image', images: [{ asset: await addAsset(svc, pngBytes(40, 20, [30, 160, 60, 255])), alt: 'Green' }] }
  await page.route(`**/assets/${broken.images[0]!.asset}`, (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"code":"internal","detail":"internal"}' }))
  // Each page starts with a block that has a button, except the last, which starts with the choice.
  const starts: [string, object | undefined, string][] = [
    ['image', image, 'Enlarge mock-up of Red'],
    ['broken', broken, 'Try Again'],
    ['code', code, 'Copy'],
    ['diff', { type: 'diff', title: 'The patch', patch }, 'Split'],
    ['group', fold, 'More'],
    ['choice', undefined, 'Submit Decisions'],
  ]
  // Optional, so once unlocked it has a Clear button before its choices.
  const choice = { type: 'choice', id: 'plan', label: 'Which plan?', optional: true, options: [{ id: 'a', name: 'Alpha' }, { id: 'b', name: 'Beta' }] }
  for (const [name, first, button] of starts) {
    const id = `change-${name}`
    await publish(svc, id, 'blocks', id, { blocks: first ? [first, choice] : [choice] })
    if (name === 'image') await pair(page, svc, `/pages/${id}`)
    else await page.goto(`${svc.origin}/pages/${id}`)
    await expect(main(page).getByRole('button', { name: button, exact: true })).toBeVisible()
    await radio(page, 'Beta').check()
    await submitAndChange(page, 'Submit Decisions')
    await expect(page.getByRole('button', { name: 'Clear Which plan?' })).toBeVisible()
    await expect.soft(radio(page, 'Alpha'), name).toBeFocused({ timeout: 2000 })
  }
})

test('change_answer_takes_the_group_when_every_input_is_folded', async ({ page }) => {
  const field = { type: 'field', id: 'why', label: 'Why?' }
  const fold = (title: string, blocks: object[]) => ({ type: 'group', title, folded: true, blocks })
  // The page's note stays in sight, and is no choice.
  await publish(svc, 'change-fold', 'blocks', 'Change Fold', {
    blocks: [{ type: 'code', language: 'rust', source: 'fn main() {}' }, fold('Questions', [fold('Inner', [field])])],
  })
  await pair(page, svc, '/pages/change-fold')
  const toggle = (title: string) => main(page).locator('.group-toggle').filter({ hasText: title })
  await toggle('Questions').click()
  await toggle('Inner').click()
  await page.getByRole('textbox', { name: 'Why?' }).fill('Because.')
  await toggle('Questions').click()
  await submitAndChange(page, 'Submit Decisions')
  await expect(toggle('Questions')).toBeFocused()
})

test('change_answer_passes_over_a_plans_code_and_a_drafts_edit_text', async ({ page }) => {
  const fence = ['```rust', ...Array.from({ length: 30 }, (_, i) => `let line_${i} = ${i};`), '```'].join('\n')
  await publish(svc, 'change-plan', 'plan', 'Change Plan', {
    sections: [{ heading: 'Storage', body: fence, questions: ['db'] }],
    questions: [question('db', 'Database', ['Postgres', 'MySQL'])],
  })
  await pair(page, svc, '/pages/change-plan')
  await expect(main(page).getByRole('button', { name: 'Copy', exact: true })).toBeVisible()
  await radio(page, 'MySQL').check()
  await radio(page, 'Approve Plan').check()
  await submitAndChange(page, 'Submit Review')
  await expect.soft(radio(page, 'Postgres')).toBeFocused()

  await publish(svc, 'change-draft', 'draft', 'Change Draft', {
    drafts: [{ id: 'd', target: 'GitHub', name: 'The issue', text: '**Bold** words.', markdown: true, editable: true }],
  })
  await page.goto(`${svc.origin}/pages/change-draft`)
  await expect(main(page).getByRole('button', { name: 'Edit Text' })).toBeVisible()
  await radio(page, 'Skip').check()
  await submitAndChange(page, 'Submit Review')
  await expect(radio(page, 'Approve')).toBeFocused()
})

test('unchanged_answer_keeps_submit_off', async ({ page }) => {
  await publish(svc, 'same', 'options', 'Same', TWO_QUESTIONS)
  await pair(page, svc, '/pages/same')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await pickBoth(page)
  await submit.click()
  await expect(saved(page)).toBeVisible()
  await patchState(svc, 'same', { result: { heading: 'What Happened', text: 'Noted.', rows: [] } })
  await expect(main(page).getByRole('heading', { name: 'What Happened' })).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(submit).toBeDisabled()
  await expect(main(page).getByText(NOTHING_CHANGED)).toBeVisible()
  expect(await staged(page, 'same')).toBeNull()

  // Changed, then changed back: stored only while it differs.
  await radio(page, 'Postgres').check()
  await expect(submit).toBeEnabled()
  await expect.poll(() => staged(page, 'same')).not.toBeNull()
  await radio(page, 'MySQL').check()
  await expect(submit).toBeDisabled()
  await expect(main(page).getByText(NOTHING_CHANGED)).toBeVisible()
  await expect.poll(() => staged(page, 'same')).toBeNull()

  // Changed again and sent: a second answer, and the form stays open, since the result still stands.
  await radio(page, 'Postgres').check()
  await expect.poll(() => staged(page, 'same')).not.toBeNull()
  await submit.click()
  await expect(answerRows(page)).toHaveCount(2)
  await expect(readOnly(page)).toHaveCount(0)
  await expect(radio(page, 'Postgres')).toBeChecked()
  await expect(radio(page, 'Postgres')).toBeEnabled()
  await expect(submit).toBeDisabled()
  expect((await take()).map((t) => t.data)).toEqual([
    { answers: { db: 'mysql', host: 'gcp' } },
    { answers: { db: 'postgres', host: 'gcp' } },
  ])
})

/**
 * Lets the answer for page `id` reach the service but holds its reply, and
 * holds every later read of the page, until `open` (requests already held
 * stay held, and end when the tab reloads; closing it may let them through).
 */
async function cutOffAfterSubmit(page: Page, id: string): Promise<{ reached: () => boolean; open: () => void }> {
  let reached = false
  let cut = true
  await page.route(`**/api/pages/${id}/answers`, async (route) => {
    if (!cut) return route.continue()
    await route.fetch()
    reached = true
  })
  await page.route(`${svc.origin}/api/pages/${id}`, async (route) => {
    if (!cut) await route.continue()
  })
  return { reached: () => reached, open: () => (cut = false) }
}

test('reload_during_send_restores_the_lock', async ({ page }) => {
  await publish(svc, 'midway', 'options', 'Midway', TWO_QUESTIONS)
  await pair(page, svc, '/pages/midway')
  await pickBoth(page)
  // The answer is saved, but neither its reply nor the page read that lists it reaches the tab.
  const cut = await cutOffAfterSubmit(page, 'midway')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect.poll(() => cut.reached()).toBe(true)
  const kept = JSON.parse((await staged(page, 'midway')) ?? 'null') as { sending?: string } | null
  expect(kept?.sending).toBeDefined()

  // Held requests die with the tab's document; the reloaded tab's go through.
  cut.open()
  await page.reload()
  await expect(lockLine(page)).toHaveText(WAITING)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeDisabled()
  expect(await staged(page, 'midway')).toBeNull()
  expect(await take()).toHaveLength(1)
})

test('other_tab_answer_shows_over_your_locked_answer', async ({ page, context }) => {
  await publish(svc, 'shared', 'options', 'Shared', TWO_QUESTIONS)
  const submit = (p: Page) => p.getByRole('button', { name: 'Submit Decisions' })
  await pair(page, svc, '/pages/shared')
  await pickBoth(page)
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  await expect(readOnly(page)).toBeVisible()
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/shared`)
  await expect(readOnly(other)).toBeVisible()
  const fewest = await watchChecked(page)

  // The other tab changes the answer and sends it; it is held on its way.
  let release: () => void = () => {}
  let gate = new Promise<void>((r) => (release = r))
  await context.route('**/api/pages/shared/answers', async (route) => {
    await gate
    await route.continue()
  })
  await changeAnswer(other).click()
  await radio(other, 'Postgres').check()
  await submit(other).click()
  await expect(main(page).getByText('Submitted in another tab')).toBeVisible()
  await expect(radio(page, 'Postgres')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  // Saved: this tab shows that answer, read-only.
  release()
  await expect(answerRows(page)).toHaveCount(2)
  await expect(readOnly(page)).toBeVisible()
  await expect(radio(page, 'Postgres')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(main(page).getByText('Submitted in another tab')).toHaveCount(0)
  expect(await fewest()).toBe(2)

  // This tab sends changed work; meanwhile the other tab edits its copy back to the answer.
  gate = new Promise<void>((r) => (release = r))
  await expect(readOnly(other)).toBeVisible()
  await changeAnswer(page).click()
  await radio(page, 'MySQL').check()
  await submit(page).click()
  await expect(main(other).getByText('Submitted in another tab')).toBeVisible()
  await radio(other, 'Postgres').check()
  await expect.poll(() => staged(other, 'shared')).toBeNull()
  // This tab keeps its own work on its way.
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  release()
  await expect(answerRows(page)).toHaveCount(3)
  await expect(readOnly(page)).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeChecked()
  expect(await fewest()).toBe(2)
  expect((await take()).map((t) => t.data)).toEqual([
    { answers: { db: 'mysql', host: 'gcp' } },
    { answers: { db: 'postgres', host: 'gcp' } },
    { answers: { db: 'mysql', host: 'gcp' } },
  ])
  await other.close()
})

test('other_tabs_newer_send_survives_this_tabs_reply', async ({ page, context }) => {
  await publish(svc, 'newer', 'options', 'Newer', TWO_QUESTIONS)
  const submit = (p: Page) => p.getByRole('button', { name: 'Submit Decisions' })
  await pair(page, svc, '/pages/newer')
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/newer`)
  await expect(radio(other, 'MySQL')).toBeVisible()
  const otherIds: string[] = []
  other.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/api/pages/newer/answers')) {
      otherIds.push((JSON.parse(r.postData() ?? '{}') as { client_id: string }).client_id)
    }
  })
  const stored = async () => JSON.parse((await staged(other, 'newer')) ?? 'null') as { values: Record<string, string>; sending?: string } | null

  // This tab's answer is held on its way.
  let release: () => void = () => {}
  const gate = new Promise<void>((r) => (release = r))
  await page.route('**/api/pages/newer/answers', async (route) => {
    await gate
    await route.continue()
  })
  await pickBoth(page)
  await submit(page).click()
  await expect(main(other).getByText('Submitted in another tab')).toBeVisible()

  // The other tab changes the work and sends it, but its answers can't get through.
  await other.route('**/api/pages/newer/answers', (route) => route.abort())
  await radio(other, 'Postgres').check()
  await submit(other).click()
  await expect(main(other).getByText('Not sent yet')).toBeVisible()
  const newer = otherIds[0]
  expect(newer).toBeDefined()
  await expect.poll(async () => (await stored())?.sending).toBe(newer)

  // This tab's answer is saved; storage still holds the other tab's newer send.
  release()
  await expect(saved(page)).toBeVisible({ timeout: 15_000 })
  await expect(answerRows(other)).toHaveCount(1)
  expect(await stored()).toMatchObject({ values: { 'q:db': 'postgres', 'q:host': 'gcp' }, sending: newer })

  // So it survives a reload of the other tab, and its Submit sends it under the same client id.
  await other.reload()
  await expect(radio(other, 'Postgres')).toBeChecked()
  await expect(radio(other, 'GCP')).toBeChecked()
  expect((await stored())?.sending).toBe(newer)
  await other.unroute('**/api/pages/newer/answers')
  await submit(other).click()
  await expect(saved(other)).toBeVisible({ timeout: 15_000 })
  expect(otherIds.at(-1)).toBe(newer)
  expect((await take()).map((t) => t.data)).toEqual([
    { answers: { db: 'mysql', host: 'gcp' } },
    { answers: { db: 'postgres', host: 'gcp' } },
  ])
  await other.close()
})

test('reload_during_send_then_new_version_pre_picks', async ({ page }) => {
  await publish(svc, 'midway-two', 'options', 'Midway Two', TWO_QUESTIONS)
  await pair(page, svc, '/pages/midway-two')
  await pickBoth(page)
  // The answer is saved, but neither its reply nor any later page read reaches the tab.
  const cut = await cutOffAfterSubmit(page, 'midway-two')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect.poll(() => cut.reached()).toBe(true)
  // Version 2, with the same questions, arrives before the reload.
  await publish(svc, 'midway-two', 'options', 'Midway Two', { ...TWO_QUESTIONS, summary: 'Second version.' })
  expect((JSON.parse((await staged(page, 'midway-two')) ?? 'null') as { sending?: string } | null)?.sending).toBeDefined()

  cut.open()
  await page.reload()
  await expect(main(page).getByText('Second version.')).toBeVisible()
  // The copy on its way was your saved answer: version 2 is pre-picked from it, not carried as unsent work.
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect
    .poll(async () => JSON.parse((await staged(page, 'midway-two')) ?? 'null') as unknown)
    .toMatchObject({ version: 2, prefilledFrom: 1 })
  expect(JSON.parse((await staged(page, 'midway-two')) ?? '{}')).not.toHaveProperty('sending')
  expect(await take()).toHaveLength(1)
})

test('restore_read_that_never_settles_carries_the_work', async ({ page }) => {
  test.setTimeout(45_000)
  await publish(svc, 'midway-slow', 'options', 'Midway Slow', TWO_QUESTIONS)
  await pair(page, svc, '/pages/midway-slow')
  await pickBoth(page)
  const cut = await cutOffAfterSubmit(page, 'midway-slow')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect.poll(() => cut.reached()).toBe(true)
  await publish(svc, 'midway-slow', 'options', 'Midway Slow', { ...TWO_QUESTIONS, summary: 'Second version.' })
  // The read of version 1 never comes back.
  await page.route('**/api/pages/midway-slow/versions/1', () => {})

  cut.open()
  await page.reload()
  await expect(main(page).getByText('Second version.')).toBeVisible()
  const checking = main(page).getByText('Checking your last answer…')
  await expect(checking).toBeVisible()
  // Meanwhile the new version shows nothing of the old one's picks.
  await expect(main(page).locator('input[type=radio]:checked')).toHaveCount(0)
  // Given up on: the work carries over as unsent work.
  await expect(checking).toHaveCount(0, { timeout: 15_000 })
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(prefillLine(page)).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Submit Decisions' })).toBeEnabled()
})

test('answer_row_lists_what_was_sent', async ({ page }) => {
  await publishFixture(svc, 'summary', fixture('options'))
  await pair(page, svc, '/pages/summary')
  await radio(page, 'Direct AWS Read').check()
  await inGroup(page, 'Rollout Order', 'Other').check()
  await page.getByRole('textbox', { name: 'Other answer for Rollout Order' }).fill('After lab-04')
  await page.getByRole('textbox', { name: 'Note' }).fill('<b>Thanks</b>')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()

  const row = page.getByRole('region', { name: 'Answers and Messages' }).getByRole('listitem')
  await expect(row).toHaveCount(1)
  await expect(row.locator('.answer-text')).toHaveText(
    ['Secret Source: Direct AWS Read', 'Rollout Order: Other, "After lab-04"', 'Note: <b>Thanks</b>'].join('\n'),
  )
  // Plain text, never markup.
  await expect(row.locator('b')).toHaveCount(0)
})

/** What the banner says over a page being rewritten, before the agent's reason. */
const REWRITING =
  "The agent is rewriting this page. You can't submit this version. The new one shows here when it's ready, and you can still comment or send a message."
const NOT_WHILE_REWRITING = 'Not available while the agent rewrites this page'
const CAUGHT = "Your answer wasn't saved, because the agent was rewriting this page. Your choices are kept."
const REVIEW = 'The page changed before your answer was saved. Review the marked changes and submit again.'
const rewritingBanner = (page: Page) => main(page).getByRole('status').filter({ hasText: 'The agent is rewriting this page.' })
const rewritingTag = (page: Page) => main(page).locator('.page-head').getByText('Rewriting', { exact: true })

test('page_being_rewritten_locks_and_says_why', async ({ page }) => {
  const plan = fixture('plan')
  await publishFixture(svc, 'redo', plan)
  await patchState(svc, 'redo', { status: 'Reading your comments.' })
  await pair(page, svc, '/pages/redo')
  const submit = page.getByRole('button', { name: 'Submit Review' })
  await expect(main(page).locator('.page-head .status')).toHaveText('Reading your comments.')
  await expect(submit).toBeEnabled()
  // The live region is there before the lock, so a screen reader hears what comes into it.
  // The line about a change of type has one of its own.
  const live = main(page).locator('[role="status"]:empty:not(.type-line > *)')
  await expect(live).toHaveCount(1)
  // A new reason is read alone, not the whole banner again.
  await expect(live).toHaveAttribute('aria-atomic', 'false')
  await live.evaluate((el) => ((window as unknown as { __aoLive: Element }).__aoLive = el))

  // You are writing a message when the lock comes.
  const message = page.getByRole('textbox', { name: 'Message' })
  await message.click()
  await page.keyboard.type('Half a mess')
  await page.keyboard.press('ArrowLeft')
  const at = () =>
    message.evaluate((el: HTMLTextAreaElement) => ({ top: Math.round(el.getBoundingClientRect().top), caret: el.selectionStart }))
  const before = await at()
  await patchState(svc, 'redo', { rewriting: true, status: 'Splitting step 2 in two, as you asked.' })

  await expect(rewritingBanner(page)).toHaveText(`${REWRITING} Splitting step 2 in two, as you asked.`)
  expect(
    await rewritingBanner(page).evaluate((el) => el === (window as unknown as { __aoLive: Element }).__aoLive),
    'the banner comes into the region that was there',
  ).toBe(true)
  await expect(rewritingTag(page)).toBeVisible()
  // The reason is said once: not in the header too.
  await expect(main(page).getByText('Splitting step 2 in two, as you asked.')).toHaveCount(1)
  await expect(main(page).locator('.page-head .status')).toHaveCount(0)
  for (const r of await main(page).getByRole('radio').all()) await expect(r).toBeDisabled()
  await expect(page.getByRole('textbox', { name: 'Note' })).toBeDisabled()
  await expect(submit).toBeDisabled()
  await expect(submit).toHaveAccessibleDescription(`${REWRITING} Splitting step 2 in two, as you asked.`)
  // Neither focus, the caret nor what you see moved.
  await expect(message).toBeFocused()
  await expect(message).toHaveValue('Half a mess')
  expect(await at()).toEqual(before)

  // A message and a comment still send.
  await message.fill('Keep step 3.')
  await page.getByRole('button', { name: 'Send Message', exact: true }).click()
  await page.getByRole('button', { name: 'Comment on Ingress Annotation', exact: true }).click()
  await page.getByRole('form', { name: 'Comment on Ingress Annotation', exact: true }).getByRole('textbox').fill('Why here?')
  await page.keyboard.press('Enter')
  await expect
    .poll(async () => (await take()).map((t) => [t.kind, (t.data as { text: string }).text]))
    .toEqual([['message', 'Keep step 3.'], ['comment', 'Why here?']])

  // The new version: open, with no banner.
  await publish(svc, 'redo', 'plan', plan.title, { ...plan.data, summary: 'Step 2 is two steps now.' })
  await expect(main(page).getByText('Step 2 is two steps now.')).toBeVisible()
  await expect(rewritingBanner(page)).toHaveCount(0)
  await expect(rewritingTag(page)).toHaveCount(0)
  await expect(radio(page, 'One Day')).toBeEnabled()
  await expect(submit).toBeEnabled()
  await expect(submit).toHaveAccessibleDescription('')
  expect(await page.evaluate(() => '__aoLive' in window), 'never reloaded').toBe(true)
})

test('unsent_work_survives_a_rewrite', async ({ page }) => {
  const draft = (id: string, name: string, text: string) => ({ id, target: 'PR', name, text, why: 'It says what changed.', recommend: 'approve' })
  const data = (summary: string, old: string) => ({
    summary,
    questions: [question('host', 'Host', ['AWS', 'GCP'])],
    drafts: [draft('pr', 'The PR', 'The agent wrote this.'), draft('issue', 'The Issue', old)],
  })
  await publish(svc, 'mine', 'draft', 'Mine', data('One.', 'Old issue.'))
  await pair(page, svc, '/pages/mine')
  const box = (name: string) => page.getByRole('textbox', { name: `Text of ${name}`, exact: true })
  const cardNamed = (name: string) =>
    main(page).locator('section.draft', { has: page.getByRole('heading', { name, exact: true }) })
  // An edit the next version sets aside, then a pick, a note and an edit not sent.
  await editText(page, 'The Issue')
  await box('The Issue').fill('My issue.')
  await publish(svc, 'mine', 'draft', 'Mine', data('Two.', 'New issue.'))
  await expect(cardNamed('The Issue').getByRole('tab', { name: 'Earlier Edits (1)' })).toBeVisible()
  await radio(page, 'GCP').check()
  await inGroup(page, 'Verdict on The Issue', 'Change').check()
  await page.getByRole('textbox', { name: 'Note on The Issue' }).fill('Shorter.')
  await editText(page, 'The PR')
  await box('The PR').fill('My words.')
  const kept = await staged(page, 'mine')
  expect(kept).toContain('My words.')

  await patchState(svc, 'mine', { rewriting: true, status: 'Starting over.' })
  await expect(rewritingBanner(page)).toBeVisible()
  // The box you had open stays open, disabled; a reload opens the draft as text.
  const mine = async (step: string, boxed = false) => {
    await expect(radio(page, 'GCP'), step).toBeChecked()
    if (boxed) await expect(box('The PR'), step).toHaveValue('My words.')
    else await expect(cardNamed('The PR').locator('.draft-text'), step).toHaveText('My words.')
    await expect(page.getByRole('textbox', { name: 'Note on The Issue' }), step).toHaveValue('Shorter.')
  }
  await mine('locked', true)
  await expect(box('The PR')).toBeDisabled()
  expect(await staged(page, 'mine')).toBe(kept)
  await page.reload()
  await expect(rewritingBanner(page)).toBeVisible()
  await mine('reloaded')
  await expect(radio(page, 'GCP')).toBeDisabled()
  expect(await staged(page, 'mine')).toBe(kept)
  // The earlier edit can be read, not restored.
  await cardNamed('The Issue').getByRole('tab', { name: 'Earlier Edits (1)' }).click()
  await expect(cardNamed('The Issue').locator('.earlier-edit .draft-text')).toHaveText('My issue.')
  await expect(cardNamed('The Issue').getByRole('button', { name: /^Restore/ })).toBeDisabled()
  await cardNamed('The Issue').getByRole('tab', { name: 'Draft', exact: true }).click()

  await publish(svc, 'mine', 'draft', 'Mine', data('Three.', 'New issue.'))
  await expect(main(page).getByText('Three.')).toBeVisible()
  await expect(rewritingBanner(page)).toHaveCount(0)
  await mine('carried over')
  await expect(radio(page, 'GCP')).toBeEnabled()
  await expect(cardNamed('The Issue').getByRole('tab', { name: 'Earlier Edits (1)' })).toBeVisible()
})

/** Holds `page`'s reads of page `id` until the returned function is called. */
async function holdReads(page: Page, id: string): Promise<() => void> {
  let go = () => {}
  const gate = new Promise<void>((done) => (go = done))
  await page.route(`**/api/pages/${id}`, async (route) => {
    await gate
    await route.continue()
  })
  return go
}

test('new_version_keeps_work_from_another_tab', async ({ page, context }) => {
  const data = (summary: string) => ({
    summary,
    questions: [question('host', 'Host', ['AWS', 'GCP'])],
    drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text: 'The agent wrote this.' }],
  })
  const box = page.getByRole('textbox', { name: 'Text of The PR', exact: true })
  await pair(page, svc)
  for (const id of ['open', 'locked']) {
    await publish(svc, id, 'draft', 'Tabs', data('One.'))
    await page.goto(`${svc.origin}/pages/${id}`)
    // Each way another tab can hold something else: nothing, and an older copy of your work.
    const idle = await context.newPage()
    await idle.goto(`${svc.origin}/pages/${id}`)
    await expect(radio(idle, 'GCP')).not.toBeChecked()
    await radio(page, 'AWS').check()
    const older = await context.newPage()
    await older.goto(`${svc.origin}/pages/${id}`)
    await expect(radio(older, 'AWS')).toBeChecked()
    await radio(page, 'GCP').check()
    await editText(page, 'The PR')
    await box.fill('My words.')
    if (id === 'locked') {
      await patchState(svc, id, { rewriting: true })
      for (const tab of [page, idle, older]) await expect(rewritingBanner(tab)).toBeVisible()
    }
    // The other tabs draw the new version after this one, so theirs is the last word on the store.
    const go = [await holdReads(idle, id), await holdReads(older, id)]
    await publish(svc, id, 'draft', 'Tabs', data('Two.'))
    await expect(main(page).getByText('Two.')).toBeVisible()
    await expect(box).toHaveValue('My words.')
    for (const release of go) release()
    for (const tab of [idle, older]) {
      await expect(main(tab).getByText('Two.')).toBeVisible()
      await expect(radio(tab, 'GCP')).toBeEnabled()
    }
    expect(await staged(page, id), id).toContain('My words.')
    await page.reload()
    await expect(radio(page, 'GCP'), id).toBeChecked()
    await expect(box, id).toHaveValue('My words.')
    await idle.close()
    await older.close()
  }
})

test('pre_fill_leaves_work_from_another_tab', async ({ page, context }) => {
  await publish(svc, 'both', 'options', 'Both', TWO_QUESTIONS)
  await pair(page, svc, '/pages/both')
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/both`)
  await expect(readOnly(other)).toBeVisible()
  await changeAnswer(page).click()
  await radio(page, 'Postgres').check()

  const go = await holdReads(other, 'both')
  await publish(svc, 'both', 'options', 'Both', { ...TWO_QUESTIONS, summary: 'Second version.' })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(radio(page, 'Postgres')).toBeChecked()
  go()
  // The other tab is pre-picked from your answer; the store keeps what you changed here.
  await expect(prefillLine(other)).toHaveText(PREFILLED_FROM_1)
  await expect(radio(other, 'MySQL')).toBeChecked()
  await page.reload()
  await expect(radio(page, 'Postgres')).toBeChecked()
  await expect(prefillLine(page)).toHaveCount(0)
})

test('change_answer_leaves_work_from_another_tab', async ({ page, context }) => {
  await pair(page, svc)
  // Whichever tab draws the new version first.
  for (const last of ['mine', 'other'] as const) {
    const id = `change-${last}`
    await publish(svc, id, 'options', 'Both', TWO_QUESTIONS)
    await page.goto(`${svc.origin}/pages/${id}`)
    await pickBoth(page)
    await page.getByRole('button', { name: 'Submit Decisions' }).click()
    await expect(saved(page)).toBeVisible()
    const other = await context.newPage()
    await other.goto(`${svc.origin}/pages/${id}`)
    await expect(readOnly(other)).toBeVisible()
    await changeAnswer(page).click()
    await radio(page, 'Postgres').check()
    await expect.poll(() => staged(page, id)).toContain('postgres')
    // Pressed in the other tab too, which changes nothing there.
    await changeAnswer(other).click()
    await expect(radio(other, 'MySQL')).toBeEnabled()
    expect(await staged(page, id), last).toContain('postgres')

    const [first, second] = last === 'mine' ? [other, page] : [page, other]
    const go = await holdReads(second, id)
    await publish(svc, id, 'options', 'Both', { ...TWO_QUESTIONS, summary: 'Second version.' })
    await expect(main(first).getByText('Second version.')).toBeVisible()
    go()
    await expect(main(second).getByText('Second version.')).toBeVisible()
    await page.reload()
    await expect(radio(page, 'Postgres'), last).toBeChecked()
    await other.close()
  }
})

test('work_you_clear_leaves_the_store', async ({ page, context }) => {
  const draft = (id: string, name: string) => ({ id, target: 'PR', name, text: 'The agent wrote this.', why: 'It says what changed.', recommend: 'approve' })
  await publish(svc, 'clear', 'draft', 'Clear', { summary: 'One.', drafts: [draft('pr', 'The PR'), draft('issue', 'The Issue')] })
  await pair(page, svc, '/pages/clear')
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/clear`)
  const box = (tab: Page) => tab.getByRole('textbox', { name: 'Text of The PR', exact: true })
  const reset = (tab: Page) => main(tab).locator('section.draft').first().getByRole('button', { name: /^Reset to Agent Text/ })
  await editText(page, 'The PR')
  await box(page).fill('Mine.')
  await expect.poll(() => staged(page, 'clear')).toContain('Mine.')
  await reset(page).click()
  await expect.poll(() => staged(page, 'clear')).toBeNull()
  // So does work this tab took from the store when it opened.
  await box(page).fill('Mine.')
  await other.reload()
  await expect(box(other)).toHaveValue('Mine.')
  await reset(other).click()
  await expect.poll(() => staged(page, 'clear')).toBeNull()
  // And work whose item the new version drops.
  await box(other).fill('Again.')
  await expect.poll(() => staged(other, 'clear')).toContain('Again.')
  await page.close()
  await publish(svc, 'clear', 'draft', 'Clear', { summary: 'Two.', drafts: [draft('issue', 'The Issue')] })
  await expect(main(other).getByText('Two.')).toBeVisible()
  await expect.poll(() => staged(other, 'clear')).toBeNull()
})

test('dropped_rewrite_gives_the_form_back', async ({ page }) => {
  await publish(svc, 'dropped', 'options', 'Dropped', TWO_QUESTIONS)
  await pair(page, svc, '/pages/dropped')
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await pickBoth(page)
  for (const off of [null, false]) {
    await patchState(svc, 'dropped', { rewriting: true, status: 'Starting over.' })
    await expect(rewritingBanner(page)).toBeVisible()
    await expect(radio(page, 'MySQL')).toBeDisabled()
    await expect(submit).toBeDisabled()
    await patchState(svc, 'dropped', { rewriting: off, status: 'No need after all.' })
    await expect(rewritingBanner(page)).toHaveCount(0)
    await expect(rewritingTag(page)).toHaveCount(0)
    await expect(main(page).locator('.page-head .status')).toHaveText('No need after all.')
    await expect(radio(page, 'MySQL')).toBeEnabled()
    await expect(radio(page, 'MySQL')).toBeChecked()
    await expect(radio(page, 'GCP')).toBeChecked()
    await expect(submit).toBeEnabled()
  }
  await submit.click()
  await expect(saved(page)).toBeVisible()
  expect((await take()).map((t) => t.data)).toEqual([{ answers: { db: 'mysql', host: 'gcp' } }])
})

test('rewrite_after_a_submit_holds_change_answer', async ({ page }) => {
  await publishFixture(svc, 'redraft', fixture('plan'))
  await pair(page, svc, '/pages/redraft')
  await radio(page, 'Per App').check()
  await radio(page, 'One Day').check()
  await radio(page, 'Request Changes').check()
  await page.getByRole('textbox', { name: 'Note' }).fill('Redraft step 2.')
  await page.getByRole('button', { name: 'Submit Review' }).click()
  await expect(readOnly(page)).toBeVisible()
  await changeAnswer(page).focus()
  await expect(changeAnswer(page)).not.toHaveAttribute('aria-disabled', 'true')

  await patchState(svc, 'redraft', { rewriting: true, status: 'Redrafting step 2.' })
  await expect(rewritingBanner(page)).toBeVisible()
  await expect(changeAnswer(page)).toBeFocused()
  await expect(changeAnswer(page)).toHaveAttribute('aria-disabled', 'true')
  await expect(changeAnswer(page)).toHaveAccessibleDescription(NOT_WHILE_REWRITING)
  await page.keyboard.press('Enter')
  await changeAnswer(page).click({ force: true })
  await expect(changeAnswer(page)).toBeFocused()
  await expect(readOnly(page)).toBeVisible()
  await expect(radio(page, 'Per App')).toBeChecked()
  await expect(radio(page, 'Per App')).toBeDisabled()

  // A result ends the read-only state, with your answer unchanged on the form: the banner alone says why Submit is off.
  await patchState(svc, 'redraft', { result: { heading: 'So Far', text: 'Step 1 stands.', rows: [] } })
  await expect(main(page).getByRole('heading', { name: 'So Far' })).toBeVisible()
  await expect(readOnly(page)).toHaveCount(0)
  await expect(main(page).getByText(NOTHING_CHANGED)).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Submit Review' })).toHaveAccessibleDescription(`${REWRITING} Redrafting step 2.`)
  await expect(changeAnswer(page)).toHaveAccessibleDescription(NOT_WHILE_REWRITING)
  await expect(changeAnswer(page)).toBeFocused()

  // Dropped: it works again, never having lost focus.
  await patchState(svc, 'redraft', { rewriting: null, result: null })
  await expect(rewritingBanner(page)).toHaveCount(0)
  await expect(changeAnswer(page)).toBeFocused()
  await expect(changeAnswer(page)).not.toHaveAttribute('aria-disabled', 'true')
  await page.keyboard.press('Enter')
  await expect(radio(page, 'Per App')).toBeEnabled()
})

test('submit_caught_by_a_rewrite_keeps_your_picks', async ({ page }) => {
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  const caught = main(page).getByText(CAUGHT, { exact: true })
  await publish(svc, 'caught', 'options', 'Caught', TWO_QUESTIONS)
  await pair(page, svc, '/pages/caught')
  await pickBoth(page)
  // The agent starts its rewrite before each held answer reaches the service.
  let starts = true
  await page.route('**/api/pages/caught/answers', async (route) => {
    if (starts) await patchState(svc, 'caught', { rewriting: true, status: 'Starting over.' })
    await route.continue()
  })
  await submit.click()
  await expect(caught).toBeVisible()
  await expect(main(page).getByText('page_rewriting')).toHaveCount(0)
  await expect(rewritingBanner(page)).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeDisabled()
  expect(await take()).toEqual([])
  // Its client id is let go of.
  expect(await staged(page, 'caught')).toContain('mysql')
  expect(await storedSending(page, 'caught')).toBeUndefined()

  // Dropped: the words stay while you change a pick, and go when you submit again.
  await patchState(svc, 'caught', { rewriting: null })
  await expect(rewritingBanner(page)).toHaveCount(0)
  await expect(caught).toBeVisible()
  await radio(page, 'AWS').check()
  await expect(caught).toBeVisible()
  starts = false
  const held = new Promise<Route>((resolve) => void page.route('**/api/pages/caught/answers', resolve, { times: 1 }))
  await submit.click()
  const route = await held
  await expect(caught).toHaveCount(0)

  // Caught again: this time the new version comes, and the words go with the old one.
  await patchState(svc, 'caught', { rewriting: true })
  await route.continue()
  await expect(caught).toBeVisible()
  await publish(svc, 'caught', 'options', 'Caught', { ...TWO_QUESTIONS, summary: 'Second version.' })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(caught).toHaveCount(0)
  await expect(main(page).getByText(REVIEW)).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'AWS')).toBeChecked()
  await submit.click()
  await expect(saved(page)).toBeVisible()
  expect((await take()).map((t) => [t.version, t.data])).toEqual([[2, { answers: { db: 'mysql', host: 'aws' } }]])
})

test('refusal_after_the_new_version_asks_for_a_review', async ({ page }) => {
  await publish(svc, 'late', 'options', 'Late', TWO_QUESTIONS)
  await pair(page, svc, '/pages/late')
  await pickBoth(page)
  // The service refuses it, and the new version is shown before the refusal arrives.
  await page.route('**/api/pages/late/answers', async (route) => {
    await patchState(svc, 'late', { rewriting: true })
    const refusal = await route.fetch()
    expect([refusal.status(), ((await refusal.json()) as { code: string }).code]).toEqual([409, 'page_rewriting'])
    await publish(svc, 'late', 'options', 'Late', { ...TWO_QUESTIONS, summary: 'Second version.' })
    await expect(main(page).getByText('Second version.')).toBeVisible()
    await route.fulfill({ response: refusal })
  }, { times: 1 })
  const submit = page.getByRole('button', { name: 'Submit Decisions' })
  await submit.click()
  await expect(main(page).getByRole('status').filter({ hasText: REVIEW })).toBeVisible()
  await expect(main(page).getByText(CAUGHT)).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await submit.click()
  await expect(saved(page)).toBeVisible()
  expect((await take()).map((t) => t.version)).toEqual([2])
})

test('refusal_after_a_close_says_it_was_not_saved', async ({ page }) => {
  await publish(svc, 'gone', 'options', 'Gone', TWO_QUESTIONS)
  await pair(page, svc, '/pages/gone')
  await pickBoth(page)
  // The service refuses it, and the page is shown closed before the refusal arrives.
  await page.route('**/api/pages/gone/answers', async (route) => {
    await patchState(svc, 'gone', { rewriting: true })
    const refusal = await route.fetch()
    expect([refusal.status(), ((await refusal.json()) as { code: string }).code]).toEqual([409, 'page_rewriting'])
    await patchState(svc, 'gone', { closed: true })
    await expect(main(page).locator('.page-head .tag.closed')).toBeVisible()
    await route.fulfill({ response: refusal })
  }, { times: 1 })
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(main(page).getByRole('alert')).toHaveText("Your answer wasn't saved, because the agent was rewriting this page.")
  await expect(radio(page, 'MySQL')).not.toBeChecked()
  // A new version is open again, and takes the words with it.
  await publish(svc, 'gone', 'options', 'Gone', { ...TWO_QUESTIONS, summary: 'Second version.' })
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(main(page).getByRole('alert')).toHaveCount(0)
})

test('closed_wins_over_rewriting', async ({ page }) => {
  await publish(svc, 'both', 'options', 'Both', TWO_QUESTIONS)
  await patchState(svc, 'both', { closed: true, rewriting: true, status: 'Done here.' })
  await pair(page, svc, '/pages/both')
  await expect(main(page).locator('.page-head .tag.closed')).toHaveText('Closed')
  await expect(rewritingTag(page)).toHaveCount(0)
  await expect(rewritingBanner(page)).toHaveCount(0)
  await expect(main(page).locator('.page-head .status')).toHaveText('Done here.')
  await expect(radio(page, 'MySQL')).toBeDisabled()

  await page.goto(`${svc.origin}/`)
  const listed = main(page).locator('.row', { has: page.getByRole('link', { name: 'Both', exact: true }) })
  await expect(listed.locator('.row-state')).toHaveText('Closed')
})

/** Submits on page `id`, shown on `page`, just as its agent starts a rewrite. */
async function submitCaught(page: Page, id: string): Promise<void> {
  await page.route(`**/api/pages/${id}/answers`, async (route) => {
    await patchState(svc, id, { rewriting: true })
    await route.continue()
  }, { times: 1 })
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(main(page).getByText(CAUGHT)).toBeVisible()
}

test('caught_submit_words_go_once_untrue', async ({ page, context }) => {
  const caught = main(page).getByText(CAUGHT)
  // The agent closes the page, which lets go of your choices.
  await publish(svc, 'shuts', 'options', 'Shuts', TWO_QUESTIONS)
  await pair(page, svc, '/pages/shuts')
  await pickBoth(page)
  await submitCaught(page, 'shuts')
  await patchState(svc, 'shuts', { closed: true })
  await expect(main(page).locator('.page-head .tag.closed')).toBeVisible()
  await expect(caught).toHaveCount(0)
  // Open again, they don't come back.
  await patchState(svc, 'shuts', { closed: null, rewriting: null })
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(caught).toHaveCount(0)

  // The rewrite is dropped, and you submit in another tab.
  await publish(svc, 'tabs', 'options', 'Tabs', TWO_QUESTIONS)
  await page.goto(`${svc.origin}/pages/tabs`)
  await pickBoth(page)
  await submitCaught(page, 'tabs')
  await patchState(svc, 'tabs', { rewriting: null })
  await expect(radio(page, 'MySQL')).toBeEnabled()
  await expect(caught).toBeVisible()
  const other = await context.newPage()
  await other.goto(`${svc.origin}/pages/tabs`)
  await expect(radio(other, 'MySQL')).toBeChecked()
  await other.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(other)).toBeVisible()
  await expect(readOnly(page)).toBeVisible()
  await expect(caught).toHaveCount(0)
  // Nor once the agent's result opens the form.
  await patchState(svc, 'tabs', { result: { heading: 'What Happened', text: 'Done.', rows: [] } })
  await expect(readOnly(page)).toHaveCount(0)
  await expect(caught).toHaveCount(0)
})

test('lock_hides_lines_about_submitting', async ({ page }) => {
  const second = { ...TWO_QUESTIONS, summary: 'Second version.' }
  // Pre-picked from your answer to version 1.
  await publish(svc, 'picked', 'options', 'Picked', TWO_QUESTIONS)
  await pair(page, svc, '/pages/picked')
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(saved(page)).toBeVisible()
  await publish(svc, 'picked', 'options', 'Picked', second)
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)
  await patchState(svc, 'picked', { rewriting: true })
  await expect(rewritingBanner(page)).toBeVisible()
  await expect(prefillLine(page)).toHaveCount(0)
  await expect(radio(page, 'MySQL')).toBeChecked()
  await patchState(svc, 'picked', { rewriting: null })
  await expect(prefillLine(page)).toHaveText(PREFILLED_FROM_1)

  // Refused as stale: the new version asks for a review.
  await publish(svc, 'review', 'options', 'Review', TWO_QUESTIONS)
  await page.goto(`${svc.origin}/pages/review`)
  await pickBoth(page)
  await page.route('**/api/pages/review/answers', async (route) => {
    await publish(svc, 'review', 'options', 'Review', second)
    await route.continue()
  }, { times: 1 })
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(main(page).getByText(REVIEW)).toBeVisible()
  await patchState(svc, 'review', { rewriting: true })
  await expect(rewritingBanner(page)).toBeVisible()
  await expect(main(page).getByText(REVIEW)).toHaveCount(0)
  await patchState(svc, 'review', { rewriting: null })
  await expect(main(page).getByText(REVIEW)).toBeVisible()

  // What Submit found missing.
  await publish(svc, 'missing', 'options', 'Missing', TWO_QUESTIONS)
  await page.goto(`${svc.origin}/pages/missing`)
  const alert = main(page).getByRole('alert')
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(alert).toHaveText('Answer “Database” first.')
  await patchState(svc, 'missing', { rewriting: true })
  await expect(rewritingBanner(page)).toBeVisible()
  await expect(alert).toHaveCount(0)
  await patchState(svc, 'missing', { rewriting: null })
  await expect(alert).toHaveText('Answer “Database” first.')

  // What the service refused stays: it asks for nothing.
  await page.route('**/api/pages/missing/answers', (route) =>
    route.fulfill({ status: 413, json: { code: 'too_large', detail: 'Too large.' } }), { times: 1 })
  await pickBoth(page)
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(alert).toHaveText("Your answer wasn't saved (too_large).")
  await patchState(svc, 'missing', { rewriting: true })
  await expect(rewritingBanner(page)).toBeVisible()
  await expect(alert).toHaveText("Your answer wasn't saved (too_large).")
})

/** How see-through `box` is drawn, by itself and all it sits in. */
const opacityOf = (box: Locator) =>
  box.evaluate((el) => {
    let all = 1
    for (let at: Element | null = el; at; at = at.parentElement) all *= Number(getComputedStyle(at).opacity)
    return Math.round(all * 100) / 100
  })

test('locked_text_boxes_look_locked', async ({ page }) => {
  await pair(page, svc)
  const asks = [{ ...question('db', 'Database', ['Postgres', 'MySQL']), other: true }]
  const pages = [
    ['options', { summary: 'S.', allowNote: true, questions: asks }, ['Other answer for Database', 'Note']],
    ['plan', fixture('plan').data, ['Note']],
    ['decisions', { asks: [{ id: 'a', name: 'The Ask', change: 'As shown.', reason: 'It is next.', ifRejected: 'It stays.' }] }, ['Note on The Ask']],
    ['draft', { drafts: [{ id: 'd', target: 'PR', name: 'The PR', text: 'Words.' }] }, ['Text of The PR', 'Note on The PR']],
    ['blocks', { allowNote: true, blocks: [{ type: 'field', id: 't', label: 'Why' }] }, ['Why', 'Note']],
  ] as const
  for (const [type, data, names] of pages) {
    await publish(svc, `look-${type}`, type, 'Look', data)
    await page.goto(`${svc.origin}/pages/look-${type}`)
    if (type === 'options') await main(page).getByRole('radio', { name: /^Other/ }).check()
    if (type === 'draft') {
      await editText(page, 'The PR')
      await inGroup(page, 'Verdict on The PR', 'Change').check()
    }
    const boxes = names.map((name) => page.getByRole('textbox', { name, exact: true }))
    for (const [i, box] of boxes.entries()) expect(await opacityOf(box), `${type} ${names[i]}, open`).toBe(1)
    await patchState(svc, `look-${type}`, { rewriting: true })
    await expect(rewritingBanner(page)).toBeVisible()
    for (const [i, box] of boxes.entries()) {
      await expect(box).toBeDisabled()
      expect(await opacityOf(box), `${type} ${names[i]}, locked`).toBe(0.6)
    }
    expect(await opacityOf(page.getByRole('textbox', { name: 'Message' })), `${type}, the message box`).toBe(1)
  }
})
