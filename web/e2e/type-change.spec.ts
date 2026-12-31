import { type BrowserContext, type Locator, type Page, type Route, expect, test } from '@playwright/test'
import { SESSION, type Service, addAsset, cli, pair, patchState, pngBytes, publish, startService, stopService } from './harness'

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

/** A point in `el`, moved by `by` pixels from its middle. */
async function middle(el: Locator, by: number): Promise<[number, number]> {
  const box = (await el.boundingBox())!
  return [box.x + box.width / 2 + by, box.y + box.height / 2]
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

/** A decisions page with an ask for each of `ids`. */
const asks = (...ids: string[]) => ({
  summary: `Asks ${ids.join(' and ')}.`,
  asks: ids.map((id) => ({ id, name: `Step ${id}`, change: 'Do it.', reason: 'It is next.', ifRejected: 'It stays undone.' })),
})

test('late_pre_fill_gives_way_to_newer_work', async ({ page, context }) => {
  await publish(svc, 'filled', 'decisions', 'Changing', asks('a'))
  await pair(page, svc, '/pages/filled')
  await radio(page, 'Reject').check()
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  await publish(svc, 'filled', 'decisions', 'Changing', asks('a', 'b'))
  await shows(page, 'Asks a and b.')

  // A second tab's first read is of version 2, and arrives only after version 3 has a note.
  const late = await context.newPage()
  let arrive = () => {}
  const inTransit = new Promise<void>((done) => (arrive = done))
  let answered = () => {}
  const read = new Promise<void>((done) => (answered = done))
  let next = () => {}
  const later = new Promise<void>((done) => (next = done))
  let reads = 0
  await late.route('**/api/pages/filled', async (route) => {
    if (reads++ > 0) {
      await later
      return route.continue()
    }
    const response = await route.fetch()
    answered()
    await inTransit
    await route.fulfill({ response })
  })
  await late.goto(`${svc.origin}/pages/filled`)
  await read
  await publish(svc, 'filled', 'decisions', 'Changing', asks('a', 'b', 'c'))
  await shows(page, 'Asks a and b and c.')
  const noteOnC = (tab: Page) => tab.getByRole('textbox', { name: 'Note on Step c', exact: true })
  await noteOnC(page).fill('For c')
  await expect.poll(async () => Object.values((await staged(page, 'filled'))?.notes ?? {})).toEqual(['For c'])
  arrive()
  await shows(late, 'Asks a and b.')
  await expect(checked(late)).toHaveCount(1)
  next()
  await shows(late, 'Asks a and b and c.')
  await expect(noteOnC(late)).toHaveValue('For c')
})

test('late_read_leaves_newer_work_on_the_new_type', async ({ page, context }) => {
  await become('transit', 'options', 'One.')
  await pair(page, svc)
  const late = await tabOn(context, 'transit')
  await page.goto(`${svc.origin}/pages/transit`)
  await shows(page, 'One.')

  // The late tab's read of version 2 is answered, but arrives only after version 3 has work on it.
  let arrive = () => {}
  const inTransit = new Promise<void>((done) => (arrive = done))
  let answered = () => {}
  const read = new Promise<void>((done) => (answered = done))
  let next = () => {}
  const later = new Promise<void>((done) => (next = done))
  let reads = 0
  await late.route('**/api/pages/transit', async (route) => {
    if (reads++ > 0) {
      await later
      return route.continue()
    }
    const response = await route.fetch()
    answered()
    await inTransit
    await route.fulfill({ response })
  })
  await publish(svc, 'transit', 'decisions', 'Changing', asks('a'))
  await read
  await publish(svc, 'transit', 'decisions', 'Changing', asks('a', 'b'))
  await shows(page, 'Asks a and b.')
  const noteOnB = page.getByRole('textbox', { name: 'Note on Step b', exact: true })
  await noteOnB.fill('For b')
  await expect.poll(async () => (await staged(page, 'transit'))?.version).toBe(3)
  const mine = await staged(page, 'transit')
  arrive()
  await shows(late, 'Asks a.')
  expect(await staged(page, 'transit')).toEqual(mine)
  next()
  await shows(late, 'Asks a and b.')
  // Caught up, the late tab has the note on its form, so a pick there keeps it.
  await expect(late.getByRole('textbox', { name: 'Note on Step b', exact: true })).toHaveValue('For b')
  expect(await staged(page, 'transit')).toEqual(mine)
  await main(late).getByRole('radio', { name: 'Reject', exact: true }).first().check()
  await expect.poll(async () => Object.values((await staged(page, 'transit'))?.values ?? {})).toEqual(['Reject'])
  await page.reload()
  await expect(noteOnB).toHaveValue('For b')
})

test('work_stored_before_the_update_restores_without_an_error', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  await become('untyped', 'options', 'One.')
  await pair(page, svc, '/pages/untyped')
  await pickOn(page, 'options')
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  await page.goto(svc.origin)
  // Sent from another tab under an id the page doesn't list, and stored with no type.
  await page.evaluate(() => {
    const work = { version: 1, prints: {}, values: { 'q:host': 'aws' }, other: {}, notes: { page: 'Old' }, verdicts: {}, drafts: {}, sending: 'X' }
    localStorage.setItem('ao:staged:untyped', JSON.stringify(work))
  })
  await become('untyped', 'decisions', 'Two.')
  await page.goto(`${svc.origin}/pages/untyped`)
  await shows(page, 'Two.')
  await expect(pick(page, 'decisions')).toBeEnabled()
  await expect(checked(page)).toHaveCount(0)
  expect(errors).toEqual([])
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

const panel = (page: Page) => main(page).getByRole('region', { name: 'What You Had Typed', exact: true })
const words = (page: Page, text: string) => panel(page).locator('.kept-words').filter({ hasText: text })
/** What the panel lists, as `label, version: text`. */
const listed = (page: Page) =>
  main(page)
    .locator('.kept-text li')
    .evaluateAll((items) =>
      items.map((li) => {
        const of = (part: string) => li.querySelector(part)?.textContent ?? ''
        return `${of('.kept-name')}, ${of('.kept-version')}: ${of('.kept-words')}`
      }),
    )
const lists = (page: Page, ...lines: string[]) => expect.poll(async () => (await listed(page)).sort()).toEqual([...lines].sort())
const listsNothing = (page: Page) => expect(panel(page)).toHaveCount(0)

test('typed_text_is_listed_after_a_type_change', async ({ page }) => {
  const size = { id: 'size', title: 'Size', options: [{ id: 's', name: 'Small' }] }
  await publish(svc, 'typed', 'options', 'Changing', { summary: 'One.', questions: [QUESTION, size] })
  await pair(page, svc, '/pages/typed')
  await listsNothing(page)
  await page.getByRole('group', { name: 'Host', exact: true }).getByRole('radio', { name: 'Other', exact: true }).check()
  await page.getByRole('textbox', { name: 'Other answer for Host' }).fill(' Both, <b>slowly</b> ')
  await radio(page, 'Small').check()
  await note(page).fill('First line\n  second line\n')
  await become('typed', 'decisions', 'Two.')
  await shows(page, 'Two.')
  await expect(panel(page)).toBeVisible()
  // Above the form, and nothing took focus.
  expect(await page.evaluate(() => document.activeElement?.closest('.kept-text') === null)).toBe(true)
  const order = await main(page)
    .locator('.kept-text, .answer-form')
    .evaluateAll((els) => els.map((e) => e.className))
  expect(order).toEqual(['kept-text card', 'answer-form'])
  await lists(page, 'Other text for Host, Version 1:  Both, <b>slowly</b> ', 'Page note, Version 1: First line\n  second line\n')
  // Another change adds nothing, and takes nothing away.
  await become('typed', 'report', 'Three.')
  await shows(page, 'Nothing to pick here.')
  await lists(page, 'Other text for Host, Version 1:  Both, <b>slowly</b> ', 'Page note, Version 1: First line\n  second line\n')
})

test('old_saved_line_goes_with_the_old_type', async ({ page }) => {
  await become('old', 'options', 'One.')
  await pair(page, svc, '/pages/old')
  await pickOn(page, 'options')
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  // A new version of the same type leaves it, as before.
  await become('old', 'options', 'Two.')
  await shows(page, 'Two.')
  await expect(saved(page)).toBeVisible()
  await become('old', 'plan', 'Three.')
  await shows(page, 'Three.')
  await expect(saved(page)).toHaveCount(0)
  await expect(main(page).getByText('Host: GCP')).toBeVisible()
})

test('late_saved_line_goes_with_the_old_type', async ({ page }) => {
  await become('late', 'options', 'One.')
  await pair(page, svc, '/pages/late')
  await pickOn(page, 'options')
  // The answer is saved, and its reply comes once version 2 is on the page.
  let answered = () => {}
  const newer = new Promise<void>((done) => (answered = done))
  await page.route('**/api/pages/late/answers', async (route) => {
    const reply = await route.fetch()
    await newer
    await route.fulfill({ response: reply })
  })
  await submitButton(page).click()
  await expect.poll(answersHeld).toBe(1)
  await become('late', 'options', 'Two.')
  await shows(page, 'Two.')
  answered()
  const line = main(page).getByText('Your answer was saved for version 1; version 2 has just arrived.')
  await expect(line).toBeVisible()
  await become('late', 'plan', 'Three.')
  await shows(page, 'Three.')
  await expect(line).toHaveCount(0)
})

test('refused_answer_still_says_so_after_a_type_change', async ({ page, context }) => {
  await become('refused', 'options', 'One.')
  await pair(page, svc, '/pages/refused')
  await pickOn(page, 'options')
  // Version 2 comes while the answer is on its way.
  await page.route('**/api/pages/refused/answers', async (route) => {
    await become('refused', 'options', 'Two.')
    await route.continue()
  })
  await submitButton(page).click()
  await expect(main(page).getByText(/Review the marked changes/)).toBeVisible()
  await become('refused', 'plan', 'Three.')
  await shows(page, 'Three.')
  await expect(main(page).getByText(/Review the marked changes/)).toHaveCount(0)
  await expect(main(page).getByText(/^Your answer wasn't saved: the page changed to another type first\./)).toBeVisible()

  // Refused because the page was being rewritten, still open or closed by then.
  for (const [id, state, said] of [
    ['rewriting', { rewriting: true }, /because the agent was rewriting this page\. Your choices are kept/],
    ['closed', { rewriting: true, closed: true }, /because the agent was rewriting this page\.$/],
  ] as const) {
    await become(id, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${id}`)
    await pickOn(page, 'options')
    await page.route(`**/api/pages/${id}/answers`, async (route) => {
      await patchState(svc, id, state)
      await route.continue()
    })
    await submitButton(page).click()
    await expect(main(page).getByText(said)).toBeVisible()
    await become(id, 'plan', 'Two.')
    await shows(page, 'Two.')
    await expect(main(page).getByText(said)).toHaveCount(0)
    await expect(main(page).getByText(/^Your answer wasn't saved: the page changed to another type first\./)).toBeVisible()
  }

  // Refused for a reason of its own: that reason stays, through a second change too.
  const tooLarge = main(page).getByText("Your answer wasn't saved (too_large).", { exact: true })
  await become('large', 'options', 'One.')
  await page.goto(`${svc.origin}/pages/large`)
  await pickOn(page, 'options')
  await page.route('**/api/pages/large/answers', (route) =>
    route.fulfill({ status: 413, contentType: 'application/json', body: JSON.stringify({ code: 'too_large', detail: 'answer' }) }),
  )
  await submitButton(page).click()
  await expect(tooLarge).toBeVisible()
  for (const [type, summary] of [['plan', 'Two.'], ['blocks', 'Three.']] as const) {
    await become('large', type, summary)
    await shows(page, summary)
    await expect(tooLarge).toBeVisible()
    await expect(main(page).getByText(/changed to another type first/)).toHaveCount(0)
  }

  // Refused here, then answered in another tab: that answer was saved, so nothing says it wasn't.
  await become('elsewhere', 'options', 'One.')
  await page.goto(`${svc.origin}/pages/elsewhere`)
  await pickOn(page, 'options')
  await page.route('**/api/pages/elsewhere/answers', async (route) => {
    await become('elsewhere', 'options', 'Two.')
    await route.continue()
  })
  await submitButton(page).click()
  await expect(main(page).getByText(/Review the marked changes/)).toBeVisible()
  const other = await tabOn(context, 'elsewhere')
  await pickOn(other, 'options')
  await submitButton(other).click()
  await expect(saved(other)).toBeVisible()
  await become('elsewhere', 'plan', 'Three.')
  await shows(page, 'Three.')
  await expect(main(page).getByText(/wasn't saved|Review the marked changes/)).toHaveCount(0)

  // The same when the type changed before the answer in the other tab: the line goes as soon as that is listed.
  await become('later', 'options', 'One.')
  await page.goto(`${svc.origin}/pages/later`)
  await pickOn(page, 'options')
  await page.route('**/api/pages/later/answers', async (route) => {
    await become('later', 'plan', 'Two.')
    await route.continue()
  })
  await submitButton(page).click()
  await expect(main(page).getByText(/changed to another type first/)).toBeVisible()
  await other.goto(`${svc.origin}/pages/later`)
  await pickOn(other, 'plan')
  await radio(other, 'Approve Plan').check()
  await submitButton(other).click()
  await expect(saved(other)).toBeVisible()
  await expect(main(page).getByText(/wasn't saved/)).toHaveCount(0)
  await become('later', 'blocks', 'Three.')
  await shows(page, 'Three.')
  await expect(main(page).getByText(/wasn't saved/)).toHaveCount(0)

  // The same when that answer is first read together with its result, or with a close.
  for (const id of ['resulted', 'closed-since']) {
    await become(id, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${id}`)
    await pickOn(page, 'options')
    await page.route(`**/api/pages/${id}/answers`, async (route) => {
      await become(id, 'plan', 'Two.')
      await route.continue()
    })
    await submitButton(page).click()
    await expect(main(page).getByText(/changed to another type first/)).toBeVisible()
    const read = await holdReads(page, id)
    await other.goto(`${svc.origin}/pages/${id}`)
    await pickOn(other, 'plan')
    await radio(other, 'Approve Plan').check()
    await submitButton(other).click()
    await expect(saved(other)).toBeVisible()
    await patchState(svc, id, { result: { heading: 'Moved', text: 'It is on GCP.', rows: [] }, ...(id === 'resulted' ? {} : { closed: true }) })
    await expect(main(other).getByText('It is on GCP.')).toBeVisible()
    read()
    await expect(main(page).getByText('It is on GCP.')).toBeVisible()
    await expect(main(page).getByText(/wasn't saved/)).toHaveCount(0)
  }

  // The words about a rewrite end with the version they were about, and a later change of type doesn't bring them back.
  await become('past', 'options', 'One.')
  await page.goto(`${svc.origin}/pages/past`)
  await pickOn(page, 'options')
  await page.route('**/api/pages/past/answers', async (route) => {
    await patchState(svc, 'past', { rewriting: true })
    await route.continue()
  })
  await submitButton(page).click()
  await expect(main(page).getByText(/because the agent was rewriting this page/)).toBeVisible()
  await become('past', 'options', 'Two.')
  await shows(page, 'Two.')
  await expect(main(page).getByText(/because the agent was rewriting this page/)).toHaveCount(0)
  await become('past', 'plan', 'Three.')
  await shows(page, 'Three.')
  await expect(main(page).getByText(/wasn't saved/)).toHaveCount(0)

  // What the form itself held back was never sent: the words go with the form.
  await become('unfinished', 'options', 'One.')
  await page.goto(`${svc.origin}/pages/unfinished`)
  await note(page).fill('Later.')
  await submitButton(page).click()
  await expect(main(page).locator('.problem')).toBeVisible()
  await become('unfinished', 'plan', 'Two.')
  await shows(page, 'Two.')
  await expect(main(page).locator('.problem')).toHaveCount(0)
  await expect(main(page).getByText(/wasn't saved/)).toHaveCount(0)
})

test('clicking_kept_text_copies_it', async ({ context, page }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: svc.origin })
  const clipboard = () => page.evaluate(() => navigator.clipboard.readText())
  const clear = () => page.evaluate(() => navigator.clipboard.writeText('empty'))
  await become('copy', 'options', 'One.')
  await pair(page, svc, '/pages/copy')
  const text = 'Alpha bravo charlie\nDelta echo foxtrot'
  await note(page).fill(text)
  await become('copy', 'plan', 'Two.')
  await expect(panel(page)).toBeVisible()
  const kept = words(page, 'Alpha')
  const icon = panel(page).getByRole('button', { name: 'Copy Page note', exact: true })
  const status = panel(page).getByRole('status')
  const tip = panel(page).locator('.tip')

  // Plain to see: the icon always, and under the pointer a pointer, a stripe and a tooltip.
  await expect(icon).toBeVisible()
  await expect(icon).toHaveText('')
  await expect(panel(page)).toContainText('Click a text to copy it.')
  const ground = () => kept.evaluate((el) => getComputedStyle(el).backgroundColor)
  const before = await ground()
  await kept.hover()
  await page.mouse.move(...(await middle(kept, 3)))
  await expect(tip).toHaveText('Click to copy')
  expect(await kept.evaluate((el) => getComputedStyle(el).cursor)).toBe('pointer')
  expect(await ground()).not.toBe(before)
  // The tooltip is at the words under the pointer, or at the icon under it.
  const left = async (el: Locator) => (await el.boundingBox())!.x
  expect(await left(tip)).toBeCloseTo(await left(kept), 0)
  await icon.hover()
  await page.mouse.move(...(await middle(icon, 3)))
  await expect(tip).toHaveCount(1)
  expect(await left(tip)).toBeGreaterThan((await middle(kept, 0))[0])
  // It stays while the pointer moves onto it, from the icon or from the words.
  for (const from of [icon, kept]) {
    await page.mouse.move(0, 0)
    await expect(tip).toHaveCount(0)
    await from.hover()
    const start = (await from.boundingBox())!
    // Straight down from a point that is over the tooltip.
    const x = start.x + 10
    await page.mouse.move(x, start.y + start.height / 2)
    await expect(tip).toHaveCount(1)
    const at = await left(tip)
    await page.mouse.move(x, (await middle(tip, 0))[1], { steps: 8 })
    await page.evaluate(() => new Promise((done) => setTimeout(done, 200)))
    expect(await left(tip)).toBe(at)
  }

  await clear()
  await kept.click()
  await expect(status).toHaveText('Copied')
  await expect(tip).toHaveText('Copied')
  await expect(icon.locator('svg path')).toHaveAttribute('d', 'M20 6 9 17l-5-5')
  expect(await clipboard()).toBe(text)
  // The check, and the words, are there for 2 seconds.
  await expect(status).toHaveText('')
  await expect(tip).toHaveText('Click to copy')
  await expect(icon.locator('svg rect')).toHaveCount(1)

  await clear()
  await page.mouse.move(0, 0)
  await icon.focus()
  await page.keyboard.press('Enter')
  await expect(status).toHaveText('Copied')
  expect(await clipboard()).toBe(text)
  await expect(status).toHaveText('')

  // Dragging across a word selects it.
  await clear()
  const box = await kept.evaluate((el) => {
    const range = document.createRange()
    const node = el.firstChild!
    range.setStart(node, 6)
    range.setEnd(node, 11)
    const { left, right, top, bottom } = range.getBoundingClientRect()
    return { left, right, y: (top + bottom) / 2 }
  })
  await page.mouse.move(box.left + 1, box.y)
  await page.mouse.down()
  await page.mouse.move(box.right, box.y, { steps: 5 })
  await page.mouse.up()
  expect(await page.evaluate(() => getSelection()?.toString())).toBe('bravo')
  await page.evaluate(() => new Promise((done) => setTimeout(done, 250)))
  await expect(status).toHaveText('')
  expect(await clipboard()).toBe('empty')
  // The words stay selected: a plain click on the text copies it all the same, as it does with all of it selected.
  await kept.click()
  await expect(status).toHaveText('Copied')
  expect(await clipboard()).toBe(text)
  await expect(status).toHaveText('')
  await clear()
  await kept.evaluate((el) => getSelection()?.selectAllChildren(el))
  await kept.click()
  await expect(status).toHaveText('Copied')
  expect(await clipboard()).toBe(text)
  await expect(status).toHaveText('')
  // So does the icon, whatever is selected.
  await clear()
  await kept.evaluate((el) => getSelection()?.selectAllChildren(el))
  await icon.click()
  await expect(status).toHaveText('Copied')
  expect(await clipboard()).toBe(text)
  await expect(status).toHaveText('')
  // Your own words are not the page's to comment on.
  await expect(page.getByRole('group', { name: 'Comment on the selection' })).toHaveCount(0)

  // A copy the browser refuses says so.
  await page.evaluate(() => Object.defineProperty(navigator.clipboard, 'writeText', { value: () => Promise.reject(new Error('no')) }))
  await icon.click()
  await expect(status).toHaveText('Copy failed')
})

test('typed_text_from_blocks_and_drafts_is_listed', async ({ page }) => {
  await publish(svc, 'inputs', 'blocks', 'Changing', {
    blocks: [
      { type: 'field', id: 'name', label: 'Name' },
      { type: 'number', id: 'count', label: 'Count' },
      { type: 'date', id: 'day', label: 'Day' },
      { type: 'choice', id: 'host', label: 'Host', options: HOST },
      {
        type: 'rows',
        id: 'steps',
        label: 'Steps',
        columns: ['Step'],
        rows: [{ id: 'build', cells: ['Build'] }],
        choices: ['Keep', 'Drop'],
        note: true,
      },
    ],
  })
  await pair(page, svc, '/pages/inputs')
  await page.getByRole('textbox', { name: 'Name', exact: true }).fill('Ada')
  await page.getByRole('spinbutton', { name: 'Count', exact: true }).fill('12')
  await page.getByLabel('Day', { exact: true }).fill('2026-12-31')
  await radio(page, 'GCP').check()
  await main(page).locator('.rows-note').getByRole('textbox').fill('Not yet')
  await become('inputs', 'report', 'Two.')
  await shows(page, 'Nothing to pick here.')
  await lists(
    page,
    'Name, Version 1: Ada',
    'Count, Version 1: 12',
    'Day, Version 1: 2026-12-31',
    'Note on Steps: Build, Version 1: Not yet',
  )

  const draft = (text: string) => ({ drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text }] })
  const box = page.getByRole('textbox', { name: 'Text of The PR', exact: true })
  await publish(svc, 'edits', 'draft', 'Changing', draft('Agent one.'))
  await page.goto(`${svc.origin}/pages/edits`)
  await main(page).getByRole('button', { name: 'Edit Text' }).click()
  await box.fill('My first edit')
  await publish(svc, 'edits', 'draft', 'Changing', draft('Agent two.'))
  await expect(main(page).getByRole('tab', { name: 'Earlier Edits (1)' })).toBeVisible()
  await box.fill('My second edit')
  await become('edits', 'report', 'Three.')
  await shows(page, 'Nothing to pick here.')
  await lists(page, 'Your edit of The PR, Version 2: My second edit', 'Your edit of The PR, Version 1: My first edit')
})

test('typed_text_is_listed_when_the_tab_was_closed', async ({ page, context }) => {
  await pair(page, svc)
  for (const kept of [true, false]) {
    const id = kept ? 'kept' : 'pruned'
    await become(id, 'decisions', 'Before.')
    const tab = await tabOn(context, id)
    await typeOn(tab, 'decisions', 'Not on a Friday')
    await expect.poll(async () => JSON.stringify(await staged(tab, id))).toContain('Friday')
    await tab.close()
    // The service keeps the last 10 versions.
    for (let n = kept ? 11 : 2; n <= 12; n++) await become(id, 'options', `Now ${n}.`)
    await page.goto(`${svc.origin}/pages/${id}`)
    await shows(page, 'Now 12.')
    await lists(page, `${kept ? 'Note on Host' : 'Note'}, Version 1: Not on a Friday`)
    await expect(radio(page, 'GCP')).toBeEnabled()
    expect(await staged(page, id)).toBeNull()
    await page.reload()
    await lists(page, `${kept ? 'Note on Host' : 'Note'}, Version 1: Not on a Friday`)
  }
})

test('earlier_edits_are_listed_when_nothing_else_is_unsent', async ({ page, context }) => {
  const draft = (text: string) => ({ drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text }] })
  await publish(svc, 'early', 'draft', 'Changing', draft('Agent one.'))
  await pair(page, svc)
  const tab = await tabOn(context, 'early')
  await typeOn(tab, 'draft', 'My edit')
  await publish(svc, 'early', 'draft', 'Changing', draft('Agent two.'))
  await expect(main(tab).getByRole('tab', { name: 'Earlier Edits (1)' })).toBeVisible()
  await expect.poll(() => staged(tab, 'early')).toBeNull()
  await tab.close()
  await become('early', 'plan', 'Three.')
  await page.goto(`${svc.origin}/pages/early`)
  await lists(page, 'Your edit of The PR, Version 1: My edit')
  await pickOn(page, 'plan')
  await radio(page, 'Request Changes').check()
  await note(page).fill('Slower')
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  await listsNothing(page)
  expect(await keptText(page, 'early')).toEqual([])
})

test('submit_saved_before_a_type_change_keeps_no_text', async ({ page }) => {
  await pair(page, svc)
  for (const way of ['open', 'reloaded']) {
    await become(way, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${way}`)
    await pickOn(page, 'options')
    await note(page).fill('Sent with it')
    // Saved, but the reply is held until the page is another type.
    let reply = () => {}
    const gate = new Promise<void>((done) => (reply = done))
    let stored = () => {}
    const saving = new Promise<void>((done) => (stored = done))
    await page.route(`**/api/pages/${way}/answers`, async (route) => {
      const response = await route.fetch()
      stored()
      await gate
      await route.fulfill({ response }).catch(() => {})
    })
    await submitButton(page).click()
    await saving
    await become(way, 'plan', 'Two.')
    if (way === 'reloaded') await page.reload()
    await shows(page, 'Two.')
    reply()
    if (way === 'open') await expect(main(page).getByText(/^Your answer was saved/)).toBeVisible()
    await expect(radio(page, 'GCP'), way).toBeEnabled()
    await expect(checked(page), way).toHaveCount(0)
    await listsNothing(page)
    expect(await keptText(page, way), way).toEqual([])
    expect(await staged(page, way), way).toBeNull()
    await page.unrouteAll({ behavior: 'ignoreErrors' })
  }
})

test('kept_text_never_claims_it_was_not_sent', async ({ page }) => {
  await pair(page, svc)
  const draft = (text: string) => ({ summary: text, drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text }] })
  // An edit you sent, which the agent's rewording then set aside.
  await publish(svc, 'sent', 'draft', 'Changing', draft('One.'))
  await page.goto(`${svc.origin}/pages/sent`)
  await typeOn(page, 'draft', 'My own words')
  await radio(page, 'Approve').check()
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  await publish(svc, 'sent', 'draft', 'Changing', draft('Two.'))
  await expect(main(page).getByText('Two.', { exact: true }).first()).toBeVisible()
  await become('sent', 'report', 'Three.')
  await shows(page, 'Three.')
  await lists(page, 'Your edit of The PR, Version 1: My own words')
  await expect(panel(page)).toContainText('none of this is on the new page. Click a text to copy it.')
  await expect(panel(page)).not.toContainText(/\b(sent|unsent)\b/)
})

test('kept_text_goes_on_submit_dismiss_and_close', async ({ page }) => {
  await pair(page, svc)
  /** Page `id`, once options, with a note typed on it, as `type`. */
  const typedThen = async (id: string, type: AnyType) => {
    await become(id, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${id}`)
    await note(page).fill('Kept words')
    await become(id, type, 'Two.')
    await lists(page, 'Page note, Version 1: Kept words')
    await page.reload()
    await lists(page, 'Page note, Version 1: Kept words')
  }
  const gone = async (id: string) => {
    await listsNothing(page)
    await expect.poll(() => page.evaluate((key) => localStorage.getItem(key), `ao:earlier:${id}`), id).toBeNull()
    await page.reload()
    await expect(main(page).locator('h1')).toBeVisible()
    await listsNothing(page)
  }

  await typedThen('sent', 'blocks')
  await pickOn(page, 'blocks')
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  await gone('sent')

  await typedThen('dismissed', 'report')
  await panel(page).getByRole('button', { name: 'Dismiss', exact: true }).click()
  await listsNothing(page)
  await expect(main(page).locator('h1')).toBeFocused()
  await gone('dismissed')

  for (const type of ['plan', 'report'] as const) {
    await typedThen(`closed-${type}`, type)
    await patchState(svc, `closed-${type}`, { closed: true })
    await gone(`closed-${type}`)
  }
})

test('two_tabs_keep_typed_text_once', async ({ page, context }) => {
  await become('two', 'decisions', 'One.')
  await pair(page, svc, '/pages/two')
  const other = await tabOn(context, 'two')
  await typeOn(page, 'decisions', 'Only once')
  await expect.poll(async () => JSON.stringify(await staged(page, 'two'))).toContain('Only once')
  await become('two', 'plan', 'Two.')
  for (const tab of [page, other]) {
    await shows(tab, 'Two.')
    await lists(tab, 'Note on Host, Version 1: Only once')
  }
  for (const tab of [page, other]) {
    await tab.reload()
    await shows(tab, 'Two.')
    await lists(tab, 'Note on Host, Version 1: Only once')
  }
})

test('closed_tabs_typed_text_survives_a_pick_here', async ({ page, context }) => {
  await pair(page, svc)
  for (const typed of ['before', 'after']) {
    const id = `gone-${typed}`
    await become(id, 'decisions', 'One.')
    await page.goto(`${svc.origin}/pages/${id}`)
    const other = await tabOn(context, id)
    if (typed === 'before') {
      await typeOn(other, 'decisions', 'From the other tab')
      await expect.poll(async () => JSON.stringify(await staged(other, id))).toContain('From the other tab')
      await other.close()
      await become(id, 'options', 'Two.')
      await shows(page, 'Two.')
    } else {
      await holdReads(other, id)
      await become(id, 'options', 'Two.')
      await shows(page, 'Two.')
      // Stored on the old type after this tab went to the new one.
      await typeOn(other, 'decisions', 'From the other tab')
      await expect.poll(async () => JSON.stringify(await staged(other, id))).toContain('From the other tab')
      await other.close()
    }
    await pickOn(page, 'options')
    await expect.poll(async () => (await staged(page, id))?.type).toBe('options')
    await page.reload()
    await lists(page, 'Note on Host, Version 1: From the other tab')
    await expect(radio(page, 'GCP')).toBeChecked()
  }
})

const CHANGED_FIRST = "Your answer wasn't saved: the page changed to another type first."
const KEPT_ABOVE = ' What you typed is kept above.'
const says = (page: Page, text: string) => expect(main(page).locator('p.banner[role=status]')).toHaveText(text)

/**
 * Holds the reply to the next answer to page `id`: `asked` settles once the
 * service has refused it, `reply` lets the refusal through.
 */
async function holdRefusal(page: Page, id: string, before: () => Promise<unknown>): Promise<{ asked: Promise<string>; reply: () => void }> {
  let reply = () => {}
  const gate = new Promise<void>((done) => (reply = done))
  let settle: (code: string) => void = () => {}
  const asked = new Promise<string>((done) => (settle = done))
  await page.route(`**/api/pages/${id}/answers`, async (route) => {
    await before()
    const response = await route.fetch()
    settle(((await response.json()) as { code?: string }).code ?? 'saved')
    await gate
    await route.fulfill({ response })
  })
  return { asked, reply }
}

/** Leaves the page for the list and comes back, in the same tab. */
async function leaveAndReturn(page: Page): Promise<void> {
  await page.getByRole('link', { name: 'All Pages' }).click()
  await expect(main(page).locator('.answer-form')).toHaveCount(0)
  await page.goBack()
  await expect(main(page).locator('.answer-form')).toBeVisible()
}

test('submit_caught_by_a_type_change_keeps_the_text', async ({ page }) => {
  await pair(page, svc)
  for (const typed of [true, false]) {
    const id = typed ? 'with-text' : 'picks-only'
    await become(id, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${id}`)
    await pickOn(page, 'options')
    if (typed) await note(page).fill('Keep this')
    const { asked, reply } = await holdRefusal(page, id, () => become(id, 'plan', 'Two.'))
    await submitButton(page).click()
    expect(await asked).toBe('stale_version')
    reply()
    await shows(page, 'Two.')
    await says(page, CHANGED_FIRST + (typed ? KEPT_ABOVE : ''))
    if (typed) {
      await lists(page, 'Page note, Version 1: Keep this')
      // With nothing listed any more, nothing is above.
      await panel(page).getByRole('button', { name: 'Dismiss', exact: true }).click()
      await says(page, CHANGED_FIRST)
    }
    await listsNothing(page)
    await expect(checked(page)).toHaveCount(0)
    await expect(marks(page)).toHaveCount(0)
  }
  expect(await answersHeld()).toBe(0)
})

test('submit_caught_by_a_rewrite_into_another_type_says_so', async ({ page }) => {
  await pair(page, svc)
  for (const view of ['same', 'returned']) {
    await become(view, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${view}`)
    await pickOn(page, 'options')
    await note(page).fill('Keep this')
    const { asked, reply } = await holdRefusal(page, view, () => patchState(svc, view, { rewriting: true }))
    await submitButton(page).click()
    expect(await asked).toBe('page_rewriting')
    await become(view, 'plan', 'Two.')
    await shows(page, 'Two.')
    if (view === 'returned') await leaveAndReturn(page)
    reply()
    await says(page, CHANGED_FIRST + KEPT_ABOVE)
    await expect(main(page).getByText(/marked changes|was rewriting/)).toHaveCount(0)
    await lists(page, 'Page note, Version 1: Keep this')
  }
  expect(await answersHeld()).toBe(0)
})

test('submit_caught_by_a_change_and_back_says_so', async ({ page }) => {
  await pair(page, svc)
  for (const view of ['same', 'returned']) {
    await become(view, 'options', 'One.')
    await page.goto(`${svc.origin}/pages/${view}`)
    await pickOn(page, 'options')
    await note(page).fill('Keep this')
    const { asked, reply } = await holdRefusal(page, view, () => become(view, 'plan', 'Two.'))
    await submitButton(page).click()
    expect(await asked).toBe('stale_version')
    await shows(page, 'Two.')
    await become(view, 'options', 'Three.')
    await shows(page, 'Three.')
    if (view === 'returned') await leaveAndReturn(page)
    reply()
    await says(page, CHANGED_FIRST + KEPT_ABOVE)
    await expect(main(page).getByText(/marked changes/)).toHaveCount(0)
    await lists(page, 'Page note, Version 1: Keep this')
    await expect(checked(page)).toHaveCount(0)
  }
  expect(await answersHeld()).toBe(0)
})

const typeLine = (page: Page) => main(page).locator('.type-line')
const gotIt = (page: Page) => main(page).getByRole('button', { name: 'Got It', exact: true })
const HELD_REASON = 'The page changed type: press Got It above, or change something, to submit'
const reason = (page: Page) => main(page).locator('#submit-reason')
/** The line about a change from `from` to `to` shows. */
const linesUp = (page: Page, from: string, to: string) =>
  expect(typeLine(page).getByRole('status')).toHaveText(`The agent changed this page from ${from} to ${to}.`)
/** Submit is off for the change of type, and says so. */
async function isHeld(page: Page): Promise<void> {
  await expect(submitButton(page)).toBeDisabled()
  await expect(reason(page)).toHaveText(HELD_REASON)
  await expect(submitButton(page)).toHaveAttribute('aria-describedby', 'submit-reason')
}
async function noLine(page: Page): Promise<void> {
  await expect(gotIt(page)).toHaveCount(0)
  await expect(typeLine(page)).toHaveText('')
  await expect(reason(page)).toHaveCount(0)
}
/** A blocks page that can be sent as it is: its only input is a toggle with a default. */
const becomeToggle = (id: string, summary: string) =>
  publish(svc, id, 'blocks', 'Changing', { summary, blocks: [{ type: 'toggle', id: 'ship', label: 'Ship It', default: true }] })

test('submit_waits_after_a_type_change', async ({ page }) => {
  await become('wait', 'options', 'One.')
  await pair(page, svc, '/pages/wait')
  await pickOn(page, 'options')
  // The line's live region is there before the line, so a screen reader hears it come in.
  await expect(typeLine(page).getByRole('status')).toHaveCount(1)
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()
  // Notes a Submit that is on over the new form, however briefly.
  await page.evaluate(() => {
    const w = window as unknown as { __open: number }
    w.__open = 0
    const look = () => {
      const submit = document.querySelector<HTMLButtonElement>('.submit-row button.primary')
      if (document.querySelector('.blocks-page') && submit && !submit.disabled) w.__open++
    }
    new MutationObserver(look).observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true })
  })
  const everOpen = () => page.evaluate(() => (window as unknown as { __open: number }).__open)
  await page.evaluate(() => window.scrollTo(0, 40))
  const before = await page.evaluate(() => ({ y: scrollY, focus: document.activeElement?.tagName }))

  await becomeToggle('wait', 'Two.')
  await shows(page, 'Two.')
  await linesUp(page, 'Options', 'Blocks')
  await isHeld(page)
  // Nothing scrolled, and focus wasn't put anywhere: the radio that had it went with its form.
  expect(await page.evaluate(() => scrollY)).toBeLessThanOrEqual(before.y)
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true)
  const box = (await submitButton(page).boundingBox())!
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
  await submitButton(page).evaluate((el: HTMLButtonElement) => el.click())

  // A new version of the same type, or a status, is no answer to the line.
  await becomeToggle('wait', 'Three.')
  await shows(page, 'Three.')
  await patchState(svc, 'wait', { status: 'Reading on.' })
  await expect(main(page).getByText('Reading on.')).toBeVisible()
  await linesUp(page, 'Options', 'Blocks')
  await isHeld(page)
  // A message isn't held.
  await page.getByRole('textbox', { name: 'Message', exact: true }).fill('Still reading')
  await page.keyboard.press('Enter')
  await expect(main(page).locator('.answers')).toContainText('Still reading')
  await isHeld(page)
  const waiting = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(waiting.stdout).toContain('Still reading')
  expect(waiting.stdout).not.toContain('"kind":"answer"')
  expect(await everOpen()).toBe(0)

  await gotIt(page).click()
  await noLine(page)
  await expect(page.getByRole('checkbox', { name: 'Ship It' })).toBeFocused()
  await expect(submitButton(page)).toBeEnabled()
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  const sent = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect((JSON.parse(sent.stdout.trim()) as { data: unknown }).data).toEqual({ values: { ship: true } })
})

test('changing_the_form_ends_the_type_notice', async ({ page, context }) => {
  await become('change', 'options', 'One.')
  await pair(page, svc, '/pages/change')
  await expect(radio(page, 'GCP')).toBeEnabled()
  await become('change', 'decisions', 'Two.')
  await linesUp(page, 'Options', 'Decisions')
  await isHeld(page)
  await pickOn(page, 'decisions')
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()

  // What the app puts on the form ends nothing: here a pre-fill from your last answer on this type.
  await become('refill', 'options', 'One.')
  await page.goto(`${svc.origin}/pages/refill`)
  await pickOn(page, 'options')
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  await become('refill', 'plan', 'Two.')
  await linesUp(page, 'Options', 'Plan')
  await become('refill', 'options', 'Three.')
  await expect(main(page).locator('.prefill-line')).toBeVisible()
  await expect(radio(page, 'GCP')).toBeChecked()
  await linesUp(page, 'Plan', 'Options')
  await isHeld(page)
  await note(page).fill('As before')
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()

  // And here the work another tab has stored on the new type.
  await become('stored', 'options', 'One.')
  await page.goto(`${svc.origin}/pages/stored`)
  await expect(radio(page, 'GCP')).toBeEnabled()
  const other = await tabOn(context, 'stored')
  const go = await holdReads(page, 'stored')
  await become('stored', 'plan', 'Two.')
  await shows(other, 'Two.')
  await pickOn(other, 'plan')
  await radio(other, 'Approve Plan').check()
  await expect.poll(async () => (await staged(other, 'stored'))?.type).toBe('plan')
  go()
  await shows(page, 'Two.')
  await expect(radio(page, 'GCP')).toBeChecked()
  await linesUp(page, 'Options', 'Plan')
  await isHeld(page)
  await gotIt(page).click()
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()
})

test('type_notice_names_the_latest_change', async ({ page }) => {
  await become('again', 'options', 'One.')
  await pair(page, svc, '/pages/again')
  await shows(page, 'One.')
  // From the type drawn before, whatever came between.
  const go = await holdReads(page, 'again')
  await become('again', 'plan', 'Two.')
  await become('again', 'decisions', 'Three.')
  go()
  await shows(page, 'Three.')
  await linesUp(page, 'Options', 'Decisions')
  await page.unrouteAll({ behavior: 'wait' })
  await become('again', 'report', 'Four.')
  await shows(page, 'Nothing to pick here.')
  await linesUp(page, 'Decisions', 'Report')
  // A report has no form: Got It goes to the page's heading.
  await gotIt(page).click()
  await noLine(page)
  await expect(main(page).locator('h1')).toBeFocused()

  // Changed and back, both drawn: the way back is the latest change, and the picks went.
  await become('again', 'options', 'Five.')
  await linesUp(page, 'Report', 'Options')
  await become('again', 'plan', 'Six.')
  await linesUp(page, 'Options', 'Plan')
  await become('again', 'options', 'Seven.')
  await shows(page, 'Seven.')
  await linesUp(page, 'Plan', 'Options')
  await isHeld(page)
  await pickOn(page, 'options')
  await noLine(page)

  // Changed and back unseen: for this view the type never changed, and the pick carries as on any new version.
  const goOn = await holdReads(page, 'again')
  await become('again', 'plan', 'Eight.')
  await become('again', 'options', 'Nine.')
  goOn()
  await shows(page, 'Nine.')
  await noLine(page)
  await expect(radio(page, 'GCP')).toBeChecked()
  await expect(submitButton(page)).toBeEnabled()
})

test('no_type_notice_on_a_fresh_page', async ({ page, context }) => {
  await become('fresh', 'options', 'One.')
  await pair(page, svc, '/pages/fresh')
  await shows(page, 'One.')
  await becomeToggle('fresh', 'Two.')
  await linesUp(page, 'Options', 'Blocks')
  // Reloaded, and opened for the first time.
  await page.reload()
  const opened = await tabOn(context, 'fresh')
  for (const tab of [page, opened]) {
    await shows(tab, 'Two.')
    await expect(submitButton(tab)).toBeEnabled()
    await noLine(tab)
  }

  // Another page, of another type, shown next in the same view; and back.
  await publish(svc, 'other', 'blocks', 'Other Page', { summary: 'Other.', blocks: [{ type: 'toggle', id: 'ship', label: 'Ship It', default: true }] })
  await become('fresh', 'options', 'Three.')
  await linesUp(page, 'Blocks', 'Options')
  await page.keyboard.press('ControlOrMeta+k')
  await page.getByRole('dialog', { name: 'Find a page' }).getByRole('combobox').fill('Other Page')
  await expect(page.getByRole('dialog', { name: 'Find a page' }).getByRole('option')).toHaveCount(1)
  await page.keyboard.press('Enter')
  await shows(page, 'Other.')
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()
  await page.goBack()
  await shows(page, 'Three.')
  await noLine(page)

  // Another page under a deleted page's id, whether or not this view saw it go.
  const go = await holdReads(page, 'fresh')
  expect((await cli(svc, 'delete', 'fresh', '--session', SESSION)).code).toBe(0)
  await becomeToggle('fresh', 'Four.')
  go()
  await shows(page, 'Four.')
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()
  await page.unrouteAll({ behavior: 'wait' })
  await become('fresh', 'options', 'Five.')
  await linesUp(page, 'Blocks', 'Options')
  expect((await cli(svc, 'delete', 'fresh', '--session', SESSION)).code).toBe(0)
  await expect(main(page).getByText('This page was deleted, or never existed.')).toBeVisible()
  await becomeToggle('fresh', 'Six.')
  await shows(page, 'Six.')
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()
})

test('pick_in_the_full_size_view_keeps_the_type_line', async ({ page }) => {
  const asset = await addAsset(svc, pngBytes(60, 40, [200, 30, 30, 255]))
  const images = [{ asset, alt: 'A red panel' }]
  const become = (id: string, type: FormType, summary: string) =>
    publish(svc, id, type, 'Changing', {
      ...(dataOf(type, summary) as object),
      questions: [{ ...QUESTION, options: HOST.map((o) => ({ ...o, images })) }],
    })
  const view = page.locator('dialog.mockup-view[open]')
  const enlarge = () => main(page).locator('.option', { has: radio(page, 'GCP') }).locator('.mockup-thumb').first().click()
  /** Picks GCP in the view, which is open, and closes it: the line is there to be read, and the pick is kept. */
  const pickAndClose = async (from: string, to: string) => {
    await view.getByRole('button', { name: 'Pick This', exact: true }).click()
    await expect(view.getByRole('button', { name: 'Pick This', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await view.getByRole('button', { name: 'Close', exact: true }).click()
    await expect(view).toHaveCount(0)
    await linesUp(page, from, to)
    await isHeld(page)
    await expect(radio(page, 'GCP')).toBeChecked()
  }
  await pair(page, svc)
  for (const [from, to] of [['plan', 'options'], ['draft', 'options'], ['options', 'plan'], ['options', 'draft']] as const) {
    const id = `${from}-${to}`
    const names = [from, to].map((t) => `${t[0]!.toUpperCase()}${t.slice(1)}`) as [string, string]
    await become(id, from, 'One.')
    await page.goto(`${svc.origin}/pages/${id}`)
    await enlarge()
    await expect(view).toBeVisible()
    await become(id, to, 'Two.')
    await expect(main(page).getByText('Two.', { exact: true })).toHaveCount(1)
    await pickAndClose(...names)
    await gotIt(page).click()
    await noLine(page)
    await expect(radio(page, 'GCP')).toBeChecked()
    await expect(submitButton(page)).toBeEnabled()
  }

  // Opened after the change, it is the same: only a pick on the page itself ends the line.
  await become('after', 'plan', 'One.')
  await page.goto(`${svc.origin}/pages/after`)
  await shows(page, 'One.')
  await become('after', 'options', 'Two.')
  await linesUp(page, 'Plan', 'Options')
  await enlarge()
  await pickAndClose('Plan', 'Options')
  await radio(page, 'AWS').check()
  await noLine(page)
  await expect(submitButton(page)).toBeEnabled()
})

/** What the rows of the answers say was sent. */
const sentLines = (page: Page) => main(page).locator('.answer-row .answer-text')

test('answer_row_from_another_type_says_what_was_sent', async ({ page }) => {
  const reads: string[] = []
  page.on('request', (r) => {
    const version = /\/versions\/(\d+)$/.exec(new URL(r.url()).pathname)?.[1]
    if (version) reads.push(version)
  })
  await become('row', 'options', 'One.')
  await pair(page, svc, '/pages/row')
  await pickOn(page, 'options')
  await note(page).fill('Slowly')
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  const named = 'Host: GCP\nNote: Slowly'
  await expect(sentLines(page)).toHaveText([named], { useInnerText: true })
  await become('row', 'decisions', 'Two.')
  await shows(page, 'Two.')
  await expect(sentLines(page)).toHaveText([named], { useInnerText: true })
  // The tab had that version in hand.
  expect(reads).toEqual([])

  // An answer on this type is named from the version shown, as ever, and costs nothing.
  await pickOn(page, 'decisions')
  await submitButton(page).click()
  await expect(saved(page)).toBeVisible()
  await expect(sentLines(page)).toHaveText([named, 'Host: Reject'], { useInnerText: true })
  await page.reload()
  await expect(sentLines(page)).toHaveText([named, 'Host: Reject'], { useInnerText: true })
  // Read once, whatever else changes on the page.
  await patchState(svc, 'row', { status: 'Reading on.' })
  await expect(main(page).getByText('Reading on.')).toBeVisible()
  expect(reads).toEqual(['1'])

  // The service keeps the last 10 versions. An open tab has the names still; a new load has the ids.
  for (let n = 3; n <= 12; n++) await become('row', 'decisions', `Now ${n}.`)
  await shows(page, 'Now 12.')
  await expect(sentLines(page)).toHaveText([named, 'Host: Reject'], { useInnerText: true })
  await page.reload()
  await shows(page, 'Now 12.')
  await expect(sentLines(page)).toHaveText(['host: gcp\nNote: Slowly', 'Host: Reject'], { useInnerText: true })
})
