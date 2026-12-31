import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Page, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  cli,
  fixture,
  pair,
  patchState,
  publish,
  publishFixture,
  startService,
  stopService,
  watchForScript,
} from './harness'

// Block pages drawn, answered, kept and carried (add-block-pages group 7).
// Every test fails on a dialog, a console error, a page error or a CSP
// violation.

let svc: Service
let problems: () => Promise<string[]>

test.beforeEach(async ({ page }) => {
  svc = await startService()
  problems = await watchForScript(page)
})

test.afterEach(async () => {
  expect(await problems()).toEqual([])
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
const body = (page: Page) => main(page).locator('.blocks-page')
const saved = (page: Page) => main(page).getByRole('status').filter({ hasText: 'Your answer was saved.' })
const submit = (page: Page) => page.getByRole('button', { name: 'Submit Decisions' })
const staged = (page: Page, id: string) => page.evaluate((key) => localStorage.getItem(key), `ao:staged:${id}`)
/** The block (input or content) holding `text`. */
const blockWith = (page: Page, text: string) => body(page).locator('.block', { hasText: text }).last()
const answerRows = (page: Page) =>
  page.getByRole('region', { name: 'Answers and Messages' }).getByRole('listitem').filter({ hasText: 'Answer' })

/** One input of each type, each with help; `rows` has a note box. */
const EVERY_INPUT = {
  summary: 'One of each.',
  blocks: [
    {
      type: 'choice',
      id: 'pick',
      label: 'Pick one',
      help: 'Choose a run.',
      options: [
        { id: 'a', name: 'Alpha' },
        { id: 'b', name: 'Beta', recommended: true, why: 'It is quicker.' },
      ],
    },
    {
      type: 'multi',
      id: 'tags',
      label: 'Tags',
      help: 'Two at most.',
      max: 2,
      options: [
        { id: 'x', name: 'Ex' },
        { id: 'y', name: 'Why' },
        { id: 'z', name: 'Zed' },
      ],
    },
    { type: 'field', id: 'name', label: 'Name', help: 'Any name.' },
    { type: 'field', id: 'blank', label: 'Left blank', optional: true },
    { type: 'number', id: 'count', label: 'Count', help: 'Up to ten.', min: 0, max: 10, step: 1, unit: 'items' },
    { type: 'date', id: 'when', label: 'When', help: 'In December.', min: '2026-12-01', max: '2026-12-31' },
    { type: 'toggle', id: 'ok', label: 'Go ahead?', help: 'Yes or no.' },
    {
      type: 'rows',
      id: 'rows',
      label: 'Checkpoints',
      help: 'One pick per row.',
      columns: ['Step', 'Loss'],
      rows: [
        { id: 'r1', cells: [1000, 1.31] },
        { id: 'r2', cells: [2000, 1.1] },
      ],
      choices: ['Keep', 'Drop'],
      note: true,
    },
  ],
}

/** Answers every input of `EVERY_INPUT` but the optional field. */
async function answerAll(page: Page): Promise<void> {
  await page.getByRole('radio', { name: 'Beta' }).check()
  await page.getByRole('checkbox', { name: 'Zed' }).check()
  await page.getByRole('checkbox', { name: 'Ex' }).check()
  await page.getByRole('textbox', { name: 'Name', exact: true }).fill('Hello')
  await page.getByRole('spinbutton', { name: 'Count' }).fill('7')
  await page.getByLabel('When', { exact: true }).fill('2026-12-15')
  await page.getByRole('checkbox', { name: 'Go ahead?' }).check()
  await page.getByRole('radiogroup', { name: 'Checkpoints: 1,000 · 1.31' }).getByRole('radio', { name: 'Keep' }).check()
  await page.getByRole('textbox', { name: 'Note on Checkpoints: 1,000 · 1.31' }).fill('Because')
  await page.getByRole('radiogroup', { name: 'Checkpoints: 2,000 · 1.1' }).getByRole('radio', { name: 'Drop' }).check()
}

const ALL_VALUES = {
  pick: 'b',
  // In the listed order, not the order picked.
  tags: ['x', 'z'],
  name: 'Hello',
  count: 7,
  when: '2026-12-15',
  ok: true,
  rows: { r1: { choice: 'Keep', note: 'Because' }, r2: { choice: 'Drop' } },
}

test('block_page_draws_every_block_type', async ({ page }) => {
  await publishFixture(svc, 'fx-blocks', fixture('blocks'))
  await pair(page, svc, '/pages/fx-blocks')
  await expect(page.getByRole('heading', { level: 1, name: 'Which Training Run Do We Keep?' })).toBeVisible()
  await expect(main(page).getByText('Two runs finished. Pick what to keep and how to continue.')).toBeVisible()

  // Text, a callout, a table with numbers right-aligned.
  await expect(body(page).locator('strong', { hasText: 'same' })).toBeVisible()
  const callout = body(page).locator('.callout')
  await expect(callout).toHaveClass(/callout-warning/)
  await expect(callout.locator('.callout-word')).toHaveText('Warning')
  await expect(callout).toContainText('Run B stopped early after a disk alert.')
  const table = body(page).locator('.block[data-type="table"] table')
  await expect(table.locator('caption')).toHaveText('Final numbers')
  await expect(table.locator('th')).toHaveText(['Run', 'Loss', 'Hours'])
  await expect(table.locator('tbody tr').first().locator('td')).toHaveText(['a', '1.1', '3.5'])
  await expect(table.locator('tbody tr').nth(1).locator('td')).toHaveText(['b', '1.42', ''])
  expect(await table.locator('td.num').first().evaluate((el) => getComputedStyle(el).textAlign)).toBe('right')

  // The choice: option cards, Recommended, none picked, Other; its help under the label.
  const keep = page.getByRole('radiogroup', { name: 'Which run do we keep?' })
  await expect(keep).toHaveAccessibleDescription('The other one is deleted.')
  for (const name of ['Run A', 'Run B', 'Other']) await expect(keep.getByRole('radio', { name })).not.toBeChecked()
  await expect(blockWith(page, 'Which run do we keep?').getByText('Recommended', { exact: true })).toHaveCount(1)
  await expect(blockWith(page, 'Which run do we keep?').getByText('Lower loss.')).toBeVisible()
  // The multi: checkboxes, "Optional", how many.
  const tags = page.getByRole('group', { name: 'Tags for the kept run' })
  await expect(tags.getByRole('checkbox')).toHaveCount(3)
  await expect(blockWith(page, 'Tags for the kept run').locator('.block-optional')).toHaveText('Optional')
  await expect(blockWith(page, 'Tags for the kept run').getByText('Pick up to 2.')).toBeVisible()
  // The toggle starts at its default, No; the group it opens is hidden.
  const more = page.getByRole('checkbox', { name: 'Train it further?' })
  await expect(more).not.toBeChecked()
  await expect(blockWith(page, 'Train it further?').locator('.toggle-word')).toHaveText('No')
  await expect(page.getByRole('slider', { name: 'Extra epochs' })).toHaveCount(0)
  await expect(page.getByRole('textbox', { name: 'Anything else?' })).toHaveCount(0)
  await expect(page.getByRole('group', { name: 'Checkpoints' })).toHaveCount(0)

  // Shown as their conditions hold.
  await more.check()
  await expect(blockWith(page, 'Train it further?').locator('.toggle-word')).toHaveText('Yes')
  const slider = page.getByRole('slider', { name: 'Extra epochs' })
  await expect(slider).toHaveValue('10')
  const sliderBox = blockWith(page, 'Extra epochs')
  await expect(sliderBox.locator('.slider-value')).toHaveText('10 epochs')
  await expect(sliderBox.locator('.slider-end')).toHaveText(['1', '50'])
  await expect(page.getByLabel('Start on', { exact: true })).toHaveValue('2026-12-08')
  await expect(body(page).getByRole('heading', { name: 'Further training' })).toBeVisible()
  // The folded group starts closed.
  const details = page.getByRole('button', { name: 'Details', exact: true })
  await expect(details).toHaveAttribute('aria-expanded', 'false')
  await keep.getByRole('radio', { name: 'Run A' }).check()
  await expect(page.getByRole('textbox', { name: 'Anything else?' })).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Why train further?' })).toBeHidden()
  await details.click()
  await expect(details).toHaveAttribute('aria-expanded', 'true')
  await expect(page.getByRole('textbox', { name: 'Why train further?' })).toHaveAttribute('placeholder', 'A sentence or two')
  await tags.getByRole('checkbox', { name: 'GPU' }).check()
  const rows = page.getByRole('group', { name: 'Checkpoints' })
  await expect(rows.locator('td.num')).toHaveText(['1,000', '1.31', '2,000', '1.1'])
  await expect(rows.getByRole('radiogroup')).toHaveCount(2)
  await expect(page.getByRole('radiogroup', { name: 'Checkpoints: 1,000 · 1.31' }).getByRole('radio')).toHaveCount(2)
  await expect(page.getByRole('textbox', { name: 'Note on Checkpoints: 2,000 · 1.1' })).toBeVisible()

  // In order, and no style attribute anywhere in the page body.
  const order = await body(page).locator('.block').evaluateAll((els) => els.map((e) => e.getAttribute('data-type')))
  expect(order).toEqual(['text', 'callout', 'table', 'choice', 'multi', 'toggle', 'group', 'number', 'date', 'diff', 'group', 'field', 'rows', 'field', 'code'])
  expect(await body(page).locator('[style]').count()).toBe(0)
  await expect(page.getByRole('button', { name: 'Send choices' })).toBeVisible()

  // The skill's worked example draws every block it holds, its group shown
  // once its toggle is on.
  const example = JSON.parse(
    readFileSync(fileURLToPath(new URL('../../plugin/skills/agent-office/examples/blocks.data.json', import.meta.url)), 'utf8'),
  ) as { blocks: ExampleBlock[] }
  await publish(svc, 'ex-blocks', 'blocks', 'Benchmark Run', example)
  await pair(page, svc, '/pages/ex-blocks')
  await expect(page.getByRole('heading', { level: 1, name: 'Benchmark Run' })).toBeVisible()
  await expect(page.getByRole('slider', { name: 'Samples per second' })).toHaveCount(0)
  await page.getByRole('checkbox', { name: 'Record a CPU profile?' }).check()
  await expect(page.getByRole('slider', { name: 'Samples per second' })).toHaveValue('500')
  const drawn = await body(page).locator('.block').evaluateAll((els) => els.map((e) => e.getAttribute('data-type')))
  expect(drawn).toEqual(readingOrder(example.blocks))
  expect(new Set(drawn)).toEqual(
    new Set(['text', 'callout', 'table', 'code', 'diff', 'group', 'choice', 'multi', 'field', 'number', 'date', 'toggle', 'rows']),
  )
  expect(await body(page).locator('[style]').count()).toBe(0)
})

interface ExampleBlock {
  type: string
  blocks?: ExampleBlock[]
}

/** Block types in reading order, groups before what they hold. */
function readingOrder(blocks: ExampleBlock[]): string[] {
  return blocks.flatMap((b) => [b.type, ...readingOrder(b.blocks ?? [])])
}

const HOSTILE = '<img src=x onerror=alert(1)>'

test('block_text_is_never_markup', async ({ page }) => {
  await publish(svc, 'hostile', 'blocks', 'Hostile Blocks', {
    blocks: [
      { type: 'callout', tone: 'risk', body: HOSTILE },
      { type: 'table', columns: ['Cell'], rows: [[HOSTILE]] },
      { type: 'field', id: 'f', label: HOSTILE, help: HOSTILE },
      { type: 'rows', id: 'r', label: 'Rows', columns: ['Cell'], rows: [{ id: 'one', cells: [HOSTILE] }], choices: ['Keep'] },
    ],
  })
  await pair(page, svc, '/pages/hostile')
  await expect(body(page).locator('.callout')).toContainText(HOSTILE)
  await expect(body(page).locator('.block[data-type="table"] td')).toHaveText(HOSTILE)
  await expect(page.getByRole('textbox', { name: HOSTILE })).toBeVisible()
  await expect(body(page).locator('.block-label').first()).toHaveText(HOSTILE)
  await expect(page.getByRole('group', { name: 'Rows' }).locator('td').first()).toHaveText(HOSTILE)
  await expect(body(page).locator('img, script, iframe, object, embed')).toHaveCount(0)
})

test('show_if_reveals_and_hides_inputs', async ({ page }) => {
  await publish(svc, 'reveal', 'blocks', 'Reveal', {
    blocks: [
      { type: 'toggle', id: 'more', label: 'Train it further?', default: false },
      { type: 'number', id: 'epochs', label: 'Extra epochs', control: 'slider', min: 1, max: 50, step: 1, default: 10, showIf: { input: 'more', equals: true } },
    ],
  })
  await pair(page, svc, '/pages/reveal')
  const more = page.getByRole('checkbox', { name: 'Train it further?' })
  const slider = page.getByRole('slider', { name: 'Extra epochs' })
  await expect(slider).toHaveCount(0)
  await more.check()
  await expect(slider).toHaveValue('10')
  await slider.fill('25')
  await expect(slider).toHaveValue('25')
  await more.uncheck()
  await expect(slider).toHaveCount(0)
  // Hidden, its value stays staged and comes back with it.
  await more.check()
  await expect(slider).toHaveValue('25')
  await more.uncheck()
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.data).toEqual({ values: { more: false } })

  // A new round: the slider shows again with the toggle, from its default (the answer has no value for it).
  await page.getByRole('button', { name: 'Change Answer' }).click()
  await more.check()
  await expect(slider).toHaveValue('10')
  await more.uncheck()
  await expect(slider).toHaveCount(0)
})

test('clearing_an_optional_choice_reveals_answered_false', async ({ page }) => {
  await publish(svc, 'clear', 'blocks', 'Clear', {
    blocks: [
      { type: 'choice', id: 'plan', label: 'Which plan?', optional: true, options: [{ id: 'a', name: 'Alpha' }, { id: 'b', name: 'Beta' }] },
      { type: 'field', id: 'why', label: 'Why none?', optional: true, showIf: { input: 'plan', answered: false } },
    ],
  })
  await pair(page, svc, '/pages/clear')
  const why = page.getByRole('textbox', { name: 'Why none?' })
  const clear = page.getByRole('button', { name: 'Clear Which plan?' })
  await expect(why).toBeVisible()
  await expect(clear).toHaveCount(0)
  await page.getByRole('radio', { name: /Alpha/ }).check()
  await expect(why).toHaveCount(0)
  await clear.click()
  // Blank again: the field shows, Clear goes, and focus is on the first option.
  await expect(why).toBeVisible()
  await expect(clear).toHaveCount(0)
  await expect(page.getByRole('radio', { name: /Alpha/ })).not.toBeChecked()
  await expect(page.getByRole('radio', { name: /Alpha/ })).toBeFocused()
  // Nothing is staged any more (an empty record may not be kept at all).
  const kept = JSON.parse((await staged(page, 'clear')) ?? 'null') as { inputs?: unknown } | null
  expect(kept?.inputs ?? {}).toEqual({})
  await why.fill('Neither fits')
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  expect((await take())[0]?.data).toEqual({ values: { why: 'Neither fits' } })
})

test('answers_block_page_end_to_end', async ({ page }) => {
  await publish(svc, 'every', 'blocks', 'Every Input', EVERY_INPUT)
  await pair(page, svc, '/pages/every')
  await answerAll(page)
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]).toMatchObject({ page: 'every', version: 1, kind: 'answer', by_person: true })
  expect(taken[0]?.data).toEqual({ values: ALL_VALUES })
})

test('block_submit_names_first_problem', async ({ page }) => {
  const long = Array.from({ length: 60 }, (_, i) => [`row ${i}`, i])
  await publish(svc, 'bad', 'blocks', 'Bad Values', {
    blocks: [
      { type: 'table', columns: ['Name', 'Value'], rows: long },
      { type: 'number', id: 'count', label: 'Count', max: 10 },
      { type: 'table', columns: ['Name', 'Value'], rows: long },
      { type: 'group', id: 'later', title: 'Later', folded: true, blocks: [{ type: 'field', id: 'why', label: 'Why' }] },
    ],
  })
  const posts: string[] = []
  page.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/answers')) posts.push(r.url())
  })
  await pair(page, svc, '/pages/bad')
  const count = page.getByRole('spinbutton', { name: 'Count' })
  await count.fill('50')
  // Out of bounds shows at once; the folded group says what it still needs.
  await expect(blockWith(page, 'Count').locator('.block-message')).toHaveText('Use a number of 10 or less.')
  await expect(body(page).locator('.block-group-head')).toContainText('1 unanswered')
  await submit(page).scrollIntoViewIfNeeded()
  await expect(count).not.toBeInViewport()
  await submit(page).click()
  await expect(page.getByRole('alert')).toHaveText('“Count”: Use a number of 10 or less.')
  await expect(count).toBeInViewport()
  await expect(count).toBeFocused()
  await expect(count).toHaveAttribute('aria-invalid', 'true')
  await expect(count).toHaveAccessibleDescription('Use a number of 10 or less.')
  await expect(page.getByRole('button', { name: 'Later', exact: true })).toHaveAttribute('aria-expanded', 'false')
  expect(posts).toEqual([])

  // Fixed, the next problem is the field in the folded group: it opens to show it.
  await count.fill('5')
  await expect(blockWith(page, 'Count').locator('.block-message')).toHaveCount(0)
  await expect(count).toHaveAttribute('aria-invalid', 'false')
  await submit(page).click()
  await expect(page.getByRole('alert')).toHaveText('“Why”: Fill this in.')
  const why = page.getByRole('textbox', { name: 'Why' })
  await expect(page.getByRole('button', { name: 'Later', exact: true })).toHaveAttribute('aria-expanded', 'true')
  await expect(why).toBeInViewport()
  await expect(why).toHaveAttribute('aria-invalid', 'true')
  await expect(blockWith(page, 'Why').locator('.block-message')).toHaveText('Fill this in.')
  expect(posts).toEqual([])
  await why.fill('Because')
  await expect(blockWith(page, 'Why').locator('.block-message')).toHaveCount(0)
  await expect(body(page).locator('.group-count')).toHaveCount(0)
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  expect((await take())[0]?.data).toEqual({ values: { count: 5, why: 'Because' } })
})

test('lock_hides_what_a_block_page_still_needs', async ({ page }) => {
  await publish(svc, 'needs', 'blocks', 'Needs', {
    summary: 'S.',
    blocks: [
      { type: 'field', id: 'why', label: 'Why' },
      { type: 'table', columns: ['Filler'], rows: Array.from({ length: 60 }, (_, i) => [`row ${i}`]) },
      { type: 'field', id: 'who', label: 'Who' },
    ],
  })
  // No smooth scroll from Submit may still be running at the lock.
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await pair(page, svc, '/pages/needs')
  const alert = main(page).getByRole('alert')
  const needs = body(page).locator('.block-message')
  const why = page.getByRole('textbox', { name: 'Why' })
  await submit(page).click()
  await expect(alert).toHaveText('“Why”: Fill this in.')
  await expect(needs).toHaveText(['Fill this in.', 'Fill this in.'])
  await expect(why).toBeFocused()

  // You are at the message box when the lock comes, and when it goes.
  const message = page.getByRole('textbox', { name: 'Message' })
  await message.click()
  await patchState(svc, 'needs', { rewriting: true })
  await expect(main(page).getByText('The agent is rewriting this page.')).toBeVisible()
  await expect(alert).toHaveCount(0)
  await expect(needs).toHaveCount(0)
  await expect(body(page).locator('.block-input.invalid')).toHaveCount(0)
  await patchState(svc, 'needs', { rewriting: null })
  await expect(needs).toHaveText(['Fill this in.', 'Fill this in.'])
  await expect(alert).toHaveText('“Why”: Fill this in.')
  // Brought back, with nothing scrolled into view and focus where it was.
  await page.waitForTimeout(300)
  await expect(message).toBeFocused()
  await expect(message).toBeInViewport()
  await expect(why).not.toBeInViewport()

  // The next press brings the first one into view, as ever.
  await submit(page).click()
  await expect(why).toBeFocused()
  await expect(why).toBeInViewport()
})

test('reload_keeps_block_values', async ({ page }) => {
  await publish(svc, 'kept', 'blocks', 'Kept', EVERY_INPUT)
  await pair(page, svc, '/pages/kept')
  await page.getByRole('checkbox', { name: 'Zed' }).check()
  await page.getByRole('checkbox', { name: 'Ex' }).check()
  await page.getByRole('spinbutton', { name: 'Count' }).fill('7')
  await page.getByRole('checkbox', { name: 'Go ahead?' }).check()
  await page.getByRole('radiogroup', { name: 'Checkpoints: 1,000 · 1.31' }).getByRole('radio', { name: 'Keep' }).check()
  await page.getByRole('textbox', { name: 'Note on Checkpoints: 1,000 · 1.31' }).fill('Because')
  await expect.poll(async () => JSON.parse((await staged(page, 'kept')) ?? '{}').inputs).toEqual({
    'i:tags': ['x', 'z'],
    'i:count': 7,
    'i:ok': true,
    'i:rows': { r1: { choice: 'Keep', note: 'Because' } },
  })

  await page.reload()
  await expect(page.getByRole('checkbox', { name: 'Ex' })).toBeChecked()
  await expect(page.getByRole('checkbox', { name: 'Why' })).not.toBeChecked()
  await expect(page.getByRole('checkbox', { name: 'Zed' })).toBeChecked()
  await expect(page.getByRole('spinbutton', { name: 'Count' })).toHaveValue('7')
  await expect(page.getByRole('checkbox', { name: 'Go ahead?' })).toBeChecked()
  await expect(page.getByRole('radiogroup', { name: 'Checkpoints: 1,000 · 1.31' }).getByRole('radio', { name: 'Keep' })).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Note on Checkpoints: 1,000 · 1.31' })).toHaveValue('Because')
  // Typed as staged: a number, a boolean, an array and row picks.
  const inputs = JSON.parse((await staged(page, 'kept')) ?? '{}').inputs
  expect(inputs).toEqual({ 'i:tags': ['x', 'z'], 'i:count': 7, 'i:ok': true, 'i:rows': { r1: { choice: 'Keep', note: 'Because' } } })
})

/** Two groups: an input before a table and one after it, and one in another group. */
const grouped = (cells: string[]) => ({
  blocks: [
    {
      type: 'group',
      id: 'first',
      title: 'First',
      blocks: [
        { type: 'field', id: 'before', label: 'Before' },
        { type: 'table', id: 'facts', columns: ['Fact'], rows: cells.map((c) => [c]) },
        { type: 'number', id: 'after', label: 'After', default: 5 },
      ],
    },
    { type: 'group', id: 'second', title: 'Second', blocks: [{ type: 'field', id: 'other', label: 'Elsewhere' }] },
  ],
})

test('changed_content_clears_following_inputs', async ({ page }) => {
  await publish(svc, 'context', 'blocks', 'Context', grouped(['one']))
  await pair(page, svc, '/pages/context')
  const after = page.getByRole('spinbutton', { name: 'After' })
  await expect(after).toHaveValue('5')
  await page.getByRole('textbox', { name: 'Before' }).fill('kept')
  await after.fill('8')
  await page.getByRole('textbox', { name: 'Elsewhere' }).fill('also kept')
  await expect.poll(() => staged(page, 'context')).toContain('also kept')

  await publish(svc, 'context', 'blocks', 'Context', grouped(['one', 'two']))
  await expect(body(page).locator('.block[data-type="table"] td')).toHaveText(['one', 'two'])
  await expect(page.getByRole('textbox', { name: 'Before' })).toHaveValue('kept')
  await expect(page.getByRole('textbox', { name: 'Elsewhere' })).toHaveValue('also kept')
  await expect(after).toHaveValue('5')
  await expect(body(page).locator('.block[data-type="table"]').getByText('Changed', { exact: true })).toBeVisible()
  await expect(body(page).locator('.tag.mark')).toHaveCount(1)
})

const RUST = 'fn main() {\n    println!("hi"); // greet\n}\n'
const TWO_FILES = [
  'diff --git a/web/a.ts b/web/a.ts',
  '--- a/web/a.ts',
  '+++ b/web/a.ts',
  '@@ -1 +1 @@',
  '-export const a = 1',
  '+export const a = 2',
  'diff --git a/lib/b.rs b/lib/b.rs',
  '--- a/lib/b.rs',
  '+++ b/lib/b.rs',
  '@@ -1 +1 @@',
  '-fn b() {}',
  '+fn b() -> u8 { 2 }',
  '',
].join('\n')

/** A group holding a code block and a diff block, then an input after them; `source` is the code's. */
const withCode = (source: string) => ({
  blocks: [
    {
      type: 'group',
      id: 'g',
      title: 'The Change',
      blocks: [
        { type: 'field', id: 'before', label: 'Before' },
        { type: 'code', id: 'main', language: 'rust', title: 'src/main.rs', source },
        { type: 'diff', id: 'patch', title: 'The patch', patch: TWO_FILES },
        { type: 'field', id: 'after', label: 'Ship it as is?' },
      ],
    },
  ],
})

test('block_page_draws_code_and_diff_blocks', async ({ page }) => {
  await publish(svc, 'code-b', 'blocks', 'Code Blocks', withCode(RUST))
  await pair(page, svc, '/pages/code-b')
  const code = body(page).locator('.block[data-type="code"] .code-view')
  await expect(code).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await expect(code.locator('.code-title')).toHaveText('src/main.rs')
  await expect(code).toHaveClass(/code-view-numbered/)
  expect(await code.locator('.code-row').first().evaluate((el) => getComputedStyle(el, '::before').content)).not.toMatch(/^(none|normal)$/)
  expect(await code.locator('.code-token').count()).toBeGreaterThan(0)
  await expect(code.locator('pre code')).toHaveText(RUST)
  const diff = body(page).locator('.block[data-type="diff"] .diff-view')
  await expect(diff).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await expect(diff.locator('.diff-title')).toHaveText('The patch')
  await expect(diff.locator('.diff-path')).toHaveText(['web/a.ts', 'lib/b.rs'])
  expect(await diff.locator('.code-token').count()).toBeGreaterThan(0)
  // The input after them answers as usual.
  await page.getByRole('textbox', { name: 'Ship it as is?' }).fill('Yes')
  await expect.poll(() => staged(page, 'code-b')).toContain('Yes')
  expect(await body(page).locator('[style]').count()).toBe(0)
})

test('changed_code_block_clears_following_inputs', async ({ page }) => {
  await publish(svc, 'code-c', 'blocks', 'Code Blocks', withCode(RUST))
  await pair(page, svc, '/pages/code-c')
  const after = page.getByRole('textbox', { name: 'Ship it as is?' })
  await page.getByRole('textbox', { name: 'Before' }).fill('kept')
  await after.fill('Yes')
  await expect.poll(() => staged(page, 'code-c')).toContain('Yes')

  await publish(svc, 'code-c', 'blocks', 'Code Blocks', withCode(RUST.replace('hi', 'hello')))
  const code = body(page).locator('.block[data-type="code"]')
  await expect(code.locator('pre code')).toContainText('hello')
  await expect(page.getByRole('textbox', { name: 'Before' })).toHaveValue('kept')
  await expect(after).toHaveValue('')
  await expect(code.getByText('Changed', { exact: true })).toBeVisible()
  await expect(body(page).locator('.tag.mark')).toHaveCount(1)
})

test('block_answer_stays_on_the_form', async ({ page }) => {
  await publish(svc, 'back', 'blocks', 'Read Back', EVERY_INPUT)
  await pair(page, svc, '/pages/back')
  await answerAll(page)
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  await page.reload()

  await expect(page.getByRole('radio', { name: 'Beta' })).toBeChecked()
  await expect(page.getByRole('checkbox', { name: 'Ex' })).toBeChecked()
  await expect(page.getByRole('checkbox', { name: 'Zed' })).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('Hello')
  await expect(page.getByRole('spinbutton', { name: 'Count' })).toHaveValue('7')
  await expect(page.getByLabel('When', { exact: true })).toHaveValue('2026-12-15')
  await expect(page.getByRole('checkbox', { name: 'Go ahead?' })).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Note on Checkpoints: 1,000 · 1.31' })).toHaveValue('Because')
  // A Submitted mark on each value: the choice, two multi picks, field, number, date, toggle, two row picks.
  await expect(body(page).locator('.tag.submitted')).toHaveCount(9)
  await expect(blockWith(page, 'Left blank').locator('.tag.submitted')).toHaveCount(0)
  await expect(page.getByRole('radio', { name: 'Beta' })).toHaveAccessibleDescription('Recommended Submitted')
  await expect(page.getByRole('spinbutton', { name: 'Count' })).toHaveAccessibleDescription('Up to ten. items Submitted')
  // Read-only until the agent replies.
  await expect(main(page).getByText('Read Only', { exact: true })).toBeVisible()
  for (const control of await body(page).locator('input, textarea').all()) await expect(control).toBeDisabled()
  await expect(submit(page)).toBeDisabled()
  // The answer row lists each value by its label.
  await expect(answerRows(page).locator('.answer-text')).toHaveText(
    [
      'Pick one: Beta',
      'Tags: Ex, Zed',
      'Name: Hello',
      'Count: 7 items',
      'When: 2026-12-15',
      'Go ahead?: Yes',
      'Checkpoints, r1: Keep · Because',
      'Checkpoints, r2: Drop',
    ].join('\n'),
  )
})

test('block_page_pre_fills_from_last_answer', async ({ page }) => {
  await publish(svc, 'pre', 'blocks', 'Pre', EVERY_INPUT)
  await pair(page, svc, '/pages/pre')
  await answerAll(page)
  await submit(page).click()
  await expect(saved(page)).toBeVisible()
  await expect(answerRows(page)).toHaveCount(1)

  // Version 2 changes the number's bounds.
  const v2 = structuredClone(EVERY_INPUT)
  ;(v2.blocks[4] as { max: number }).max = 20
  v2.summary = 'Second version.'
  await publish(svc, 'pre', 'blocks', 'Pre', v2)
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expect(main(page).locator('.prefill-line')).toHaveText(
    'Picked from your answer to version 1. Check each item before you submit.',
  )
  await expect(page.getByRole('radio', { name: 'Beta' })).toBeChecked()
  await expect(page.getByRole('checkbox', { name: 'Zed' })).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('Hello')
  await expect(page.getByLabel('When', { exact: true })).toHaveValue('2026-12-15')
  await expect(page.getByRole('checkbox', { name: 'Go ahead?' })).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Note on Checkpoints: 1,000 · 1.31' })).toHaveValue('Because')
  // The changed input is back at its default (none: blank), and marked.
  await expect(page.getByRole('spinbutton', { name: 'Count' })).toHaveValue('')
  await expect(blockWith(page, 'Count').getByText('Changed', { exact: true })).toBeVisible()
  await expect(body(page).locator('.tag.mark')).toHaveCount(1)
  await expect(submit(page)).toBeEnabled()
})
