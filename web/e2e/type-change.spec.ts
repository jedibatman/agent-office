import { type BrowserContext, type Page, type Route, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, pair, publish, startService, stopService } from './harness'

// A page that becomes another type at the same address (change-page-type):
// what happens to the work you hadn't sent.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

const main = (page: Page) => page.locator('main')
const radio = (page: Page, name: string) => page.getByRole('radio', { name, exact: true })
const note = (page: Page) => page.getByRole('textbox', { name: 'Note', exact: true })
const submitButton = (page: Page) => main(page).locator('.submit-row button.primary')
const saved = (page: Page) => main(page).getByRole('status').filter({ hasText: 'Your answer was saved.' })
const checked = (page: Page) => main(page).locator('input[type=radio]:checked')
/** The change marks on the form. */
const marks = (page: Page) => main(page).locator('.answer-form').getByText(/^(New|Changed)$/)
const shows = (page: Page, text: string) => expect(main(page).getByText(text, { exact: true })).toBeVisible()

interface Stored {
  type?: string
  version: number
  values: Record<string, string>
  notes: Record<string, string>
}
/** The page's unsent work in local storage. */
const staged = (page: Page, id: string) =>
  page.evaluate((key) => JSON.parse(localStorage.getItem(key) ?? 'null') as unknown, `ao:staged:${id}`) as Promise<Stored | null>
/** What is stored of your kept text, as `label: text`. */
const keptText = (page: Page, id: string) =>
  page.evaluate((key) => {
    const { edits = {} } = JSON.parse(localStorage.getItem(key) ?? '{}') as { edits?: Record<string, { text: string }[]> }
    return Object.entries(edits).flatMap(([k, list]) => list.map((e) => `${k.slice(2)}: ${e.text}`))
  }, `ao:earlier:${id}`)

type FormType = 'options' | 'decisions' | 'plan' | 'draft' | 'blocks'
type AnyType = FormType | 'report'

const HOST = [
  { id: 'aws', name: 'AWS' },
  { id: 'gcp', name: 'GCP' },
]
const QUESTION = { id: 'host', title: 'Host', options: HOST }

/** A page of `type` that asks for the host, the same way wherever the type can, with `summary`. */
function dataOf(type: AnyType, summary: string): unknown {
  switch (type) {
    case 'options':
      return { summary, questions: [QUESTION] }
    case 'decisions':
      return { summary, asks: [{ id: 'host', name: 'Host', change: 'Use GCP.', reason: 'It is next.', ifRejected: 'AWS stays.' }] }
    case 'plan':
      return { summary, sections: [{ heading: 'Steps', body: 'Move over.' }], questions: [QUESTION] }
    case 'draft':
      return { summary, drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text: 'The agent wrote this.' }], questions: [QUESTION] }
    case 'blocks':
      return { summary, blocks: [{ type: 'choice', id: 'host', label: 'Host', options: HOST }] }
    case 'report':
      return { summary, format: 'markdown', body: 'Nothing to pick here.' }
  }
}
/** Publishes page `id` as `type`, with a summary of its own to wait for. */
const become = (id: string, type: AnyType, summary: string) => publish(svc, id, type, 'Changing', dataOf(type, summary))
/** The pick each type offers for the host. */
const pick = (page: Page, type: FormType) => radio(page, type === 'decisions' ? 'Reject' : 'GCP')
const pickOn = (page: Page, type: FormType) => pick(page, type).check()

/** Types `text` where a page of `type` has a box, and gives what that box is called in the kept text. */
async function typeOn(page: Page, type: FormType, text: string): Promise<string> {
  if (type === 'draft') {
    await main(page).getByRole('button', { name: 'Edit Text' }).click()
    await page.getByRole('textbox', { name: 'Text of The PR', exact: true }).fill(text)
    return 'Your edit of The PR'
  }
  // A decisions page has a note on each card, and none for the page.
  const name = type === 'decisions' ? 'Note on Host' : 'Note'
  await page.getByRole('textbox', { name, exact: true }).fill(text)
  return type === 'decisions' ? 'Note on Host' : 'Page note'
}
/** What the form's text boxes hold, those with nothing left out. */
const typedOn = (page: Page) =>
  main(page)
    .locator('.answer-form textarea, .answer-form input:not([type=radio], [type=checkbox])')
    .evaluateAll((boxes) => boxes.map((b) => (b as HTMLInputElement).value).filter((text) => text !== ''))

/** Holds this tab's reads of page `id` until the function returned is called. */
async function holdReads(page: Page, id: string): Promise<() => void> {
  let go = () => {}
  const gate = new Promise<void>((done) => (go = done))
  await page.route(`**/api/pages/${id}`, async (route: Route) => {
    await gate
    await route.continue()
  })
  return go
}

/** Another tab on page `id`. */
async function tabOn(context: BrowserContext, id: string): Promise<Page> {
  const tab = await context.newPage()
  await tab.goto(`${svc.origin}/pages/${id}`)
  await expect(main(tab).locator('h1')).toBeVisible()
  return tab
}

/** How many answers the service holds. */
async function answersHeld(): Promise<number> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  return out.stdout.split('\n').filter((l) => l.trim() !== '').length
}

test('nothing_staged_crosses_a_type_change', async ({ page }) => {
  test.slow()
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  await pair(page, svc)
  const forms: FormType[] = ['options', 'decisions', 'plan', 'draft', 'blocks']
  for (const from of forms) {
    for (const to of forms.filter((t) => t !== from)) {
      const id = `${from}-${to}`
      await become(id, from, 'Before.')
      await page.goto(`${svc.origin}/pages/${id}`)
      await pickOn(page, from)
      const label = await typeOn(page, from, 'Typed before')
      await expect.poll(async () => JSON.stringify(await staged(page, id)), id).toContain('Typed before')
      await become(id, to, 'After.')
      await shows(page, 'After.')
      await expect(checked(page), id).toHaveCount(0)
      await expect(pick(page, to), id).toBeEnabled()
      expect(await typedOn(page), id).toEqual([])
      await expect(marks(page), id).toHaveCount(0)
      expect(await staged(page, id), id).toBeNull()
      expect(await keptText(page, id), id).toEqual([`${label}: Typed before`])
      // Nor does it come back with a reload.
      await page.reload()
      await shows(page, 'After.')
      await expect(checked(page), id).toHaveCount(0)
      expect(await typedOn(page), id).toEqual([])
    }
  }
  expect(errors).toEqual([])
})

test('nothing_staged_returns_after_a_report', async ({ page }) => {
  await become('trip', 'options', 'One.')
  await pair(page, svc, '/pages/trip')
  await pickOn(page, 'options')
  await become('trip', 'report', 'Two.')
  await shows(page, 'Nothing to pick here.')
  expect(await staged(page, 'trip')).toBeNull()
  await become('trip', 'options', 'Three.')
  await shows(page, 'Three.')
  await expect(radio(page, 'GCP')).toBeEnabled()
  await expect(checked(page)).toHaveCount(0)
  await expect(marks(page)).toHaveCount(0)
})

test('stored_work_of_another_type_is_not_restored', async ({ page, context }) => {
  await become('shut', 'plan', 'One.')
  await pair(page, svc)
  const tab = await tabOn(context, 'shut')
  await pickOn(tab, 'plan')
  await note(tab).fill('Typed on the plan')
  await expect.poll(async () => (await staged(tab, 'shut'))?.type).toBe('plan')
  await tab.close()
  await become('shut', 'options', 'Two.')
  await page.goto(`${svc.origin}/pages/shut`)
  await shows(page, 'Two.')
  await expect(radio(page, 'GCP')).toBeEnabled()
  await expect(checked(page)).toHaveCount(0)
  await expect(note(page)).toHaveValue('')
  await expect.poll(() => staged(page, 'shut')).toBeNull()
  expect(await keptText(page, 'shut')).toEqual(['Page note: Typed on the plan'])
})

test('staged_work_keeps_its_type_through_a_version_and_a_reload', async ({ page }) => {
  await become('kept', 'options', 'One.')
  await pair(page, svc, '/pages/kept')
  await pickOn(page, 'options')
  await become('kept', 'options', 'Two.')
  await shows(page, 'Two.')
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect.poll(async () => (await staged(page, 'kept'))?.version).toBe(2)
  expect((await staged(page, 'kept'))?.type).toBe('options')
  await page.reload()
  await expect(radio(page, 'GCP')).toBeChecked()
  // So it is still known as the options page's when the page is a plan.
  await become('kept', 'plan', 'Three.')
  await shows(page, 'Three.')
  await expect(radio(page, 'GCP')).toBeEnabled()
  await expect(checked(page)).toHaveCount(0)
})

test('late_tab_leaves_the_other_tabs_new_picks', async ({ page, context }) => {
  await become('late', 'options', 'One.')
  await pair(page, svc, '/pages/late')
  const other = await tabOn(context, 'late')
  await note(page).fill('Typed first')
  await note(other).fill('Typed second')
  const go = await holdReads(other, 'late')
  await become('late', 'plan', 'Two.')
  await shows(page, 'Two.')
  await pickOn(page, 'plan')
  go()
  await shows(other, 'Two.')
  // The late tab shows the work stored on the plan, and leaves it.
  await expect(radio(other, 'GCP')).toBeChecked()
  await expect(note(other)).toHaveValue('')
  await page.reload()
  await expect(radio(page, 'GCP')).toBeChecked()
  expect((await keptText(page, 'late')).sort()).toEqual(['Page note: Typed first', 'Page note: Typed second'])
})

test('typing_in_a_late_tab_leaves_the_other_tabs_form', async ({ page, context }) => {
  await pair(page, svc)
  for (const first of ['plan tab', 'late tab']) {
    const id = first.replace(' ', '-')
    await become(id, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${id}`)
    const late = await tabOn(context, id)
    await note(late).fill('Early')
    const go = await holdReads(late, id)
    await become(id, 'plan', 'Two.')
    await shows(page, 'Two.')
    await pickOn(page, 'plan')
    await note(page).fill('On the plan')
    await note(late).pressSequentially(', then late')
    await expect(note(late)).toHaveValue('Early, then late')
    // Either tab reads the page next.
    if (first === 'plan tab') {
      await become(id, 'plan', 'Three.')
      await shows(page, 'Three.')
    } else {
      go()
      await shows(late, 'Two.')
      await expect(note(late)).toHaveValue('On the plan')
    }
    await expect(radio(page, 'GCP')).toBeChecked()
    await expect(note(page)).toHaveValue('On the plan')
    await page.reload()
    await expect(radio(page, 'GCP'), first).toBeChecked()
    await expect(note(page), first).toHaveValue('On the plan')
    // One text for all the keys pressed, beside what was kept when the page changed.
    expect((await keptText(page, id)).sort(), first).toEqual(['Page note: Early', 'Page note: Early, then late'])
    go()
    await late.close()
  }
})

test('clearing_or_submitting_in_a_late_tab_leaves_the_other_tabs_work', async ({ page, context }) => {
  await pair(page, svc)
  for (const way of ['undo', 'submit']) {
    await become(way, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${way}`)
    // This tab hears of nothing, so its Submit stays on.
    const late = await context.newPage()
    await late.addInitScript(() => Object.defineProperty(window, 'BroadcastChannel', { value: undefined }))
    await late.route('**/api/events', () => {})
    await late.goto(`${svc.origin}/pages/${way}`)
    // The only work in the late tab, stored before the change.
    if (way === 'undo') await note(late).fill('Mine')
    else await radio(late, 'AWS').check()
    const go = await holdReads(late, way)
    await become(way, 'plan', 'Two.')
    await shows(page, 'Two.')
    await pickOn(page, 'plan')
    if (way === 'undo') await note(late).fill('')
    else {
      const refused = late.waitForResponse((r) => r.url().endsWith(`/api/pages/${way}/answers`))
      await submitButton(late).click()
      expect((await refused).status()).toBe(409)
    }
    await expect.poll(async () => (await staged(page, way))?.type, way).toBe('plan')
    await page.reload()
    await expect(radio(page, 'GCP'), way).toBeChecked()
    go()
    await late.close()
  }
  expect(await answersHeld()).toBe(0)
})

test('no_pre_fill_from_an_answer_of_another_type', async ({ page }) => {
  await pair(page, svc)
  for (const [from, to] of [['options', 'plan'], ['plan', 'options']] as const) {
    await become(from, from, 'One.')
    await page.goto(`${svc.origin}/pages/${from}`)
    await pickOn(page, from)
    if (from === 'plan') {
      await radio(page, 'Request Changes').check()
      await note(page).fill('Slower')
    }
    await submitButton(page).click()
    await expect(saved(page)).toBeVisible()
    await become(from, to, 'Two.')
    await shows(page, 'Two.')
    for (const when of ['open', 'reloaded']) {
      await expect(radio(page, 'GCP')).toBeEnabled()
      // Give a read of version 1 the time to pick something.
      await page.evaluate(() => new Promise((done) => setTimeout(done, 250)))
      await expect(checked(page), `${to}, ${when}`).toHaveCount(0)
      await expect(main(page).locator('.prefill-line')).toHaveCount(0)
      await page.reload()
      await shows(page, 'Two.')
    }
  }
})
