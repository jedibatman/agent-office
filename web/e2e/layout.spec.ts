import { type Locator, type Page, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  commentControl,
  failOpening,
  fixture,
  hook,
  pair,
  patchState,
  publish,
  publishFixture,
  reply,
  selectInReport,
  startService,
  stopService,
} from './harness'

// The page column on large windows (widen-page-column, fix-question-page-width;
// browser-ui: Page Column Widens on Large Windows, Text Keeps Its Width in a
// Wide Column, Boxes Span the Column), and the top bar, page header and page
// list in narrow ones (fix-narrow-nav; browser-ui: The Top Bar Fits Narrow
// Windows, A Narrow Top Bar Keeps the Status, The Page Header Stacks in Narrow
// Windows, The Page List Fits Narrow Windows, Cards Fit Narrow Windows).
// Widths are CSS pixels at a 16 px root.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** The window widths checked, and the main column's content width at each (D1). */
const COLUMN: Record<number, number> = { 1280: 1024, 1440: 1280, 1600: 1280, 1920: 1600 }
const WIDTHS = Object.keys(COLUMN).map(Number)
/** `text-max` and `content-max`: 64 rem (D2, D3). */
const TEXT_MAX = 1024
const CHART_MAX = 1024

const report = (page: Page) => page.locator('.report-host')

/** The main column's content width, inside its side padding. */
const columnWidth = (page: Page) => page.getByRole('main').evaluate((el) => parseFloat(getComputedStyle(el).width))

const widthOf = (loc: Locator) => loc.evaluate((el) => el.getBoundingClientRect().width)

/** The width an element's content can take: its box less padding and edges (an input's `clientWidth` already leaves out its padding). */
const textWidthOf = (loc: Locator) =>
  loc.evaluate((el) => {
    const cs = getComputedStyle(el)
    const edges = ['borderLeftWidth', 'borderRightWidth', 'paddingLeft', 'paddingRight'] as const
    return edges.reduce((w, side) => w - parseFloat(cs[side]), el.getBoundingClientRect().width)
  })

/** An element's width and the content width of the box it sits in (a shadow root's host for report content). */
const inItsBox = (loc: Locator) =>
  loc.evaluate((el) => {
    const box = el.parentElement ?? (el.getRootNode() as ShadowRoot).host
    const cs = getComputedStyle(box)
    return {
      width: el.getBoundingClientRect().width,
      box: box.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight),
    }
  })

async function at(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: 900 })
  await expect.poll(() => columnWidth(page)).toBe(COLUMN[width])
}

/** A line of prose long enough to fill any column. */
const LONG = `A line long enough to fill the widest column, ${'and then some more words '.repeat(16)}to the end.`
/** A Markdown table wider than the text measure. */
const WIDE_TABLE = [
  `| ${['First', 'Second', 'Third', 'Fourth', 'Fifth', 'Sixth'].map((h) => `${h} column heading`).join(' | ')} |`,
  `|${' --- |'.repeat(6)}`,
  `| ${Array.from({ length: 6 }, (_, i) => `cell ${i + 1} holds a fair amount of text`).join(' | ')} |`,
].join('\n')
const CODE = '```\nfn main() { println!("a line of code"); }\n```'

const CHART = {
  id: 'loss',
  type: 'line',
  title: 'Training Loss',
  x: { label: 'Step' },
  y: { label: 'Loss' },
  series: [{ name: 'train', x: [0, 10, 20], y: [2.5, 1.5, 1.25] }],
}

const REPORT_BODY = [
  '## Findings',
  '',
  LONG,
  '',
  `- ${LONG}`,
  '',
  `> ${LONG}`,
  '',
  WIDE_TABLE,
  '',
  CODE,
  '',
  '<details><summary>Build log</summary>',
  '',
  CODE,
  '',
  '</details>',
  '',
  `\`\`\`chart\n${JSON.stringify(CHART)}\n\`\`\``,
].join('\n')

async function publishAll(): Promise<void> {
  const options = fixture('options')
  await publish(svc, 'opts', 'options', options.title, { ...options.data, summary: LONG, allowNote: true })
  const plan = fixture('plan')
  const sections = [
    ...(plan.data.sections as unknown[]),
    { heading: '4. Wide Content', body: `${LONG}\n\n${WIDE_TABLE}\n\n${CODE}` },
  ]
  await publish(svc, 'plan', 'plan', plan.title, { ...plan.data, sections })
  await publish(svc, 'rep', 'report', 'Report', { summary: LONG, format: 'markdown', body: REPORT_BODY })
  // The fixture's blocks, each shown at once: no show-if and no group.
  const blocks = fixture('blocks')
  const shown = (blocks.data.blocks as Record<string, unknown>[])
    .filter((b) => b.type !== 'group')
    .map(({ showIf: _, ...b }) => b)
  await publish(svc, 'blk', 'blocks', blocks.title, { ...blocks.data, blocks: shown, allowNote: true })
  await publishFixture(svc, 'work', fixture('work'))
  await publishFixture(svc, 'dec', fixture('decisions'))
  // The PR draft carries a wide table and code; the Slack draft is edited in its box.
  const draft = fixture('draft')
  const [pr, slack] = draft.data.drafts as Record<string, unknown>[]
  const drafts = [
    { ...pr, text: `${LONG}\n\n${WIDE_TABLE}\n\n${CODE}`, limit: undefined, editable: false },
    { ...slack, text: LONG, editable: true },
  ]
  await publish(svc, 'drf', 'draft', draft.title, { ...draft.data, drafts })
  const rows = [
    { name: 'Approach', outcome: 'Applied', note: LONG },
    { name: 'Docs', outcome: 'Deferred', note: 'Later' },
  ]
  await publish(svc, 'done', 'options', 'Outcome', { questions: [] }, { closed: true, result: { heading: 'Done', text: LONG, rows } })
}

async function open(page: Page, id: string): Promise<void> {
  await page.goto(`${svc.origin}/pages/${id}`)
  await expect(page.locator('.page-head h1')).toBeVisible()
  // The Slack draft opens as text.
  if (id === 'drf') await page.getByRole('button', { name: 'Edit Text' }).click()
}

/** How a text item is measured: its box, or the content width of a box you type in. */
type Measure = 'box' | 'text'

/** The text on each page that keeps the laptop measure (widen-page-column D2; fix-question-page-width D1). */
const TEXT: Record<string, [string, (page: Page) => Locator, Measure?][]> = {
  opts: [
    ['summary', (p) => p.locator('.page-head .summary')],
    ['question title', (p) => p.locator('.question .card-head h3').first()],
    ['option name', (p) => p.locator('.option .option-name').first()],
    ['option summary', (p) => p.locator('.option .md > p').first()],
    ['note box text', (p) => p.locator('.note textarea'), 'text'],
    ['message box text', (p) => p.locator('.message-box textarea'), 'text'],
    ['answer text', (p) => p.locator('.answers .answer-text').first(), 'text'],
  ],
  plan: [
    ['plan paragraph', (p) => p.locator('.plan-section .md > p').last()],
    ['plan heading', (p) => p.locator('.plan-section .card-head h2').first()],
  ],
  rep: [
    ['report paragraph', (p) => report(p).locator('p').first()],
    ['report list', (p) => report(p).locator('ul').first()],
    ['report blockquote', (p) => report(p).locator('blockquote')],
    ['report heading', (p) => report(p).locator('h2')],
  ],
  blk: [
    ['text block', (p) => p.locator('.block-text > p')],
    ['callout text', (p) => p.locator('.callout-body > p')],
    ['block field text', (p) => p.locator('.block-field').first(), 'text'],
    ['block option name', (p) => p.locator('.block-input .option-name').first()],
    ['block option summary', (p) => p.locator('.block-input .option .md > p').first()],
    ['block note text', (p) => p.locator('.note textarea'), 'text'],
    ['rows note text', (p) => p.locator('.rows-note input').first(), 'text'],
  ],
  dec: [
    ['decision text', (p) => p.locator('.ask .field .md > p').first()],
    ['decision heading', (p) => p.locator('.ask .card-head h3').first()],
    ['decision note box text', (p) => p.locator('.ask textarea').first(), 'text'],
  ],
  drf: [
    ['draft heading', (p) => p.locator('.draft h3').first()],
    ['draft paragraph', (p) => p.locator('.draft .draft-text > p').first()],
    ['draft editor text', (p) => p.locator('.draft-editor'), 'text'],
  ],
}

const measure = (loc: Locator, how: Measure = 'box') => (how === 'text' ? textWidthOf(loc) : widthOf(loc))

/** The boxes on each page that span the column, each measured against the box it sits in (fix-question-page-width D1). */
const BOXES: Record<string, [string, (page: Page) => Locator][]> = {
  opts: [
    ['question card', (p) => p.locator('.question').first()],
    ['option card', (p) => p.locator('.option').first()],
    ['note box', (p) => p.locator('.note')],
    ['note text box', (p) => p.locator('.note textarea')],
    ['Answers and Messages', (p) => p.locator('.answers')],
    ['message box', (p) => p.locator('.message-box')],
    ['message text box', (p) => p.locator('.message-box textarea')],
  ],
  plan: [
    ['plan question card', (p) => p.locator('.plan-section .question').first()],
    ['verdict', (p) => p.locator('.verdict')],
    ['verdict note box', (p) => p.locator('.verdict textarea')],
  ],
  blk: [
    ['callout', (p) => p.locator('.callout')],
    ['block input', (p) => p.locator('.block-input').first()],
    ['block input head', (p) => p.locator('.block-input-head').first()],
    ['block option card', (p) => p.locator('.block-input .option').first()],
    ['block control', (p) => p.locator('.block-control:has(.block-field)')],
    ['block field', (p) => p.locator('.block-field')],
    ['block note', (p) => p.locator('.note')],
    ['rows note box', (p) => p.locator('.rows-note input').first()],
  ],
  dec: [
    ['decision ask', (p) => p.locator('.ask').first()],
    ['decision head', (p) => p.locator('.ask .card-head').first()],
    ['decision note box', (p) => p.locator('.ask textarea').first()],
  ],
  drf: [
    ['draft question card', (p) => p.locator('.question').first()],
    ['draft card', (p) => p.locator('.draft').first()],
    ['draft tag row', (p) => p.locator('.draft .card-head').first()],
    ['draft title row', (p) => p.locator('.draft .draft-title').first()],
    ['draft tools', (p) => p.locator('.draft-tools').first()],
    ['draft editor', (p) => p.locator('.draft-editor')],
  ],
}

/** Sends a message, so the options page has its Answers and Messages section. */
async function sendMessage(page: Page): Promise<void> {
  await page.locator('.message-box textarea').fill(LONG)
  await page.locator('.message-box textarea').press('Enter')
  await expect(page.locator('.answers')).toBeVisible()
}

test('column_widens_at_large_windows', async ({ page }) => {
  await publishFixture(svc, 'opts', fixture('options'))
  await pair(page, svc, '/pages/opts')
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 900 })
    await expect.poll(() => columnWidth(page), `page view at ${width}`).toBe(COLUMN[width])
  }
  await page.goto(`${svc.origin}/`)
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 900 })
    await expect.poll(() => columnWidth(page), `page list at ${width}`).toBe(COLUMN[width])
  }
})

test('text_keeps_its_width_in_a_wide_column', async ({ page }) => {
  await publishAll()
  await pair(page, svc, '/pages/opts')
  await sendMessage(page)
  for (const [id, items] of Object.entries(TEXT)) {
    await page.setViewportSize({ width: 1280, height: 900 })
    await open(page, id)
    const today = await Promise.all(items.map(([, loc, how]) => measure(loc(page), how)))
    for (const width of WIDTHS.slice(1)) {
      await at(page, width)
      // The page's actions stay at the column's right edge (D5).
      const edge = await page.getByRole('main').evaluate((el) => el.getBoundingClientRect().right - parseFloat(getComputedStyle(el).paddingRight))
      const del = await page.locator('.head-row .delete').evaluate((el) => el.getBoundingClientRect().right)
      expect(Math.abs(del - edge), `Delete at the column's edge at ${width}`).toBeLessThanOrEqual(1)
      for (const [i, [name, loc, how]] of items.entries()) {
        const w = await measure(loc(page), how)
        expect(w, `${name} at ${width}: at most text-max`).toBeLessThanOrEqual(TEXT_MAX)
        expect(w, `${name} at ${width}: never narrower than at 1280`).toBeGreaterThanOrEqual(today[i]! - 0.5)
      }
    }
  }
})

test('boxes_span_the_column', async ({ page }) => {
  await publishAll()
  await pair(page, svc, '/pages/opts')
  await sendMessage(page)
  for (const [id, items] of Object.entries(BOXES)) {
    await open(page, id)
    for (const width of WIDTHS.slice(1)) {
      await at(page, width)
      for (const [name, loc] of items) {
        const { width: w, box } = await inItsBox(loc(page))
        expect(w, `${name} at ${width} is wider than text`).toBeGreaterThan(TEXT_MAX)
        expect(Math.abs(w - box), `${name} at ${width} fills its box`).toBeLessThanOrEqual(1)
      }
    }
  }
  // An answer's text spans its row, so it wraps below the row's tags, however wide the column.
  await open(page, 'opts')
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    const { text, row } = await page.locator('.answers .answer-text').first().evaluate((el) => ({
      text: el.getBoundingClientRect().left,
      row: el.parentElement!.getBoundingClientRect().left,
    }))
    expect(Math.abs(text - row), `answer text below its tags at ${width}`).toBeLessThanOrEqual(1)
  }
  // The Replying To chip, once the agent has replied to the message.
  const message = await page.evaluate(async () => {
    const res = await fetch('/api/pages/opts', { headers: { 'X-Agent-Office': '1' }, credentials: 'same-origin' })
    return ((await res.json()) as { answers: { id: string }[] }).answers[0]!.id
  })
  await reply(svc, 'opts', message, 'A reply.')
  await page.locator('.thread-actions').getByRole('button').click()
  const chip = page.locator('.reply-chip')
  await expect(chip).toBeVisible()
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    const { width: w, box } = await inItsBox(chip)
    expect(Math.abs(w - box), `reply chip at ${width} fills its box`).toBeLessThanOrEqual(1)
    expect(w, `reply chip at ${width} is wider than text`).toBeGreaterThan(TEXT_MAX)
    expect(await widthOf(chip.locator('.reply-chip-text')), `reply chip text at ${width}`).toBeLessThanOrEqual(TEXT_MAX)
  }
  // The report's compose box floats at its own 26 rem, inside the window, at every width.
  await open(page, 'rep')
  await selectInReport(page, 'Findings')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = page.getByRole('form', { name: 'Comment on the Report' })
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    await form.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
    const box = await form.boundingBox()
    if (!box) throw new Error('no compose box')
    expect(box.x, `compose box at ${width} inside the window`).toBeGreaterThanOrEqual(0)
    expect(box.x + box.width, `compose box at ${width} inside the window`).toBeLessThanOrEqual(width)
    expect(Math.abs(box.width - 26 * 16), `compose box at ${width} is 26 rem`).toBeLessThanOrEqual(1)
  }
  // A page banner: a new version picked from your last answer says so.
  const question = { id: 'q', title: 'Pick One', options: [{ id: 'a', name: 'First' }, { id: 'b', name: 'Second' }] }
  await publish(svc, 'ban', 'options', 'Banner', { questions: [question] })
  await open(page, 'ban')
  await page.getByRole('radio', { name: 'First' }).check()
  await page.getByRole('button', { name: /^Submit/ }).click()
  await expect(page.locator('.answers .answer-row')).toHaveCount(1)
  await publish(svc, 'ban', 'options', 'Banner', { summary: 'Second version.', questions: [question] })
  const banner = page.locator('.banner.prefill-line')
  await expect(banner).toBeVisible()
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    const { width: w, box } = await inItsBox(banner)
    expect(Math.abs(w - box), `banner at ${width} fills its box`).toBeLessThanOrEqual(1)
    expect(w, `banner at ${width} is wider than text`).toBeGreaterThan(TEXT_MAX)
    expect(await textWidthOf(banner), `banner text at ${width}`).toBeLessThanOrEqual(TEXT_MAX)
  }
})

test('edit_text_sits_on_the_title_row', async ({ page }) => {
  const draft = { id: 'md', target: 'PR Description', name: 'Rendered First', text: `${LONG}\n\nSome **bold** words.`, editable: true, markdown: true }
  await publish(svc, 'md-draft', 'draft', 'Markdown Draft', { drafts: [draft] })
  await pair(page, svc, '/pages/md-draft')
  const card = page.locator('.draft')
  const button = card.getByRole('button', { name: 'Edit Text' })
  for (const width of [1280, 1920]) {
    await at(page, width)
    const { title, edit, edge } = await card.evaluate((el) => {
      const cs = getComputedStyle(el)
      const button = [...el.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Edit Text')!
      return {
        title: el.querySelector('h3')!.getBoundingClientRect().toJSON() as DOMRect,
        edit: button.getBoundingClientRect().toJSON() as DOMRect,
        edge: el.getBoundingClientRect().right - parseFloat(cs.borderRightWidth) - parseFloat(cs.paddingRight),
      }
    })
    const middle = edit.top + edit.height / 2
    expect(middle, `Edit Text on the title row at ${width}`).toBeGreaterThanOrEqual(title.top)
    expect(middle, `Edit Text on the title row at ${width}`).toBeLessThanOrEqual(title.bottom)
    expect(Math.abs(edit.right - edge), `Edit Text at the card's edge at ${width}`).toBeLessThanOrEqual(1)
  }
  // It still toggles the editor.
  await button.click()
  await expect(page.getByRole('textbox', { name: 'Text of Rendered First' })).toBeVisible()
  await expect(card.getByRole('button', { name: 'Show Rendered' })).toBeVisible()
})

test('markdown_rule_spans_its_box', async ({ page }) => {
  const draft = { id: 'rule', target: 'PR Description', name: 'With a Rule', text: `${LONG}\n\n---\n\n${LONG}`, editable: false }
  await publish(svc, 'rule-draft', 'draft', 'Rule Draft', { drafts: [draft] })
  await pair(page, svc, '/pages/rule-draft')
  await at(page, 1920)
  const rule = page.locator('.draft .draft-text > hr')
  const { width, box } = await inItsBox(rule)
  expect(width, 'the rule is wider than text').toBeGreaterThan(TEXT_MAX)
  expect(Math.abs(width - box), 'the rule spans its box').toBeLessThanOrEqual(1)
  const left = await rule.evaluate((el) => {
    const box = el.parentElement!
    return el.getBoundingClientRect().left - (box.getBoundingClientRect().left + box.clientLeft + parseFloat(getComputedStyle(box).paddingLeft))
  })
  expect(Math.abs(left), 'the rule starts at its box\'s left edge').toBeLessThanOrEqual(1)
})

test('tables_and_code_use_the_whole_column', async ({ page }) => {
  await publishAll()
  await pair(page, svc, '/pages/rep')
  await at(page, 1920)
  const filling: [string, string, (page: Page) => Locator][] = [
    ['rep', 'report table', (p) => report(p).locator('table').first()],
    ['rep', 'report code', (p) => report(p).locator('[data-ao-code]').first()],
    ['rep', 'report log in details', (p) => report(p).locator('details [data-ao-code]')],
    ['plan', 'plan code', (p) => p.locator('.plan-section .md > .code-view')],
    ['blk', 'block table', (p) => p.locator('.block-table-wrap')],
    ['blk', 'rows table', (p) => p.locator('.block-rows')],
    ['done', 'result rows', (p) => p.locator('.result-rows')],
    ['work', 'Work Status board', (p) => p.locator('.work-rows').first()],
    ['drf', 'draft code', (p) => p.locator('.draft .draft-text > .code-view')],
  ]
  for (const [id, name, loc] of filling) {
    await open(page, id)
    const { width, box } = await inItsBox(loc(page))
    expect(width, `${name} is wider than text`).toBeGreaterThan(TEXT_MAX)
    expect(Math.abs(width - box), `${name} fills its box`).toBeLessThanOrEqual(1)
  }
  // A Markdown table is as wide as its cells, up to its box, never stopped at the text measure.
  await open(page, 'plan')
  expect(await widthOf(page.locator('.plan-section .md > table'))).toBeGreaterThan(TEXT_MAX)
  await open(page, 'drf')
  expect(await widthOf(page.locator('.draft .draft-text > table'))).toBeGreaterThan(TEXT_MAX)
})

test('split_uses_the_whole_column', async ({ page }) => {
  const patch = [
    'diff --git a/web/wide.ts b/web/wide.ts',
    '--- a/web/wide.ts',
    '+++ b/web/wide.ts',
    '@@ -1,3 +1,3 @@',
    ' const keep = 1',
    '-const before = 2',
    '+const after = 3',
    ' const end = 4',
  ].join('\n')
  const plan = fixture('plan')
  const sections = [...(plan.data.sections as unknown[]), { heading: '4. A Diff', body: `${LONG}\n\n\`\`\`diff\n${patch}\n\`\`\`` }]
  await publish(svc, 'plan-d', 'plan', plan.title, { ...plan.data, sections })
  await pair(page, svc, '/pages/plan-d')
  await at(page, 1920)
  const view = page.locator('.plan-section .md > .diff-view')
  await view.getByRole('button', { name: 'Split', exact: true }).click()
  await expect(view.getByRole('button', { name: 'Split', exact: true })).toHaveAttribute('aria-pressed', 'true')
  const { width, box } = await inItsBox(view)
  expect(width, 'the diff view is wider than text').toBeGreaterThan(TEXT_MAX)
  expect(Math.abs(width - box), 'the diff view fills its box').toBeLessThanOrEqual(1)
  // Each side is half the view's width.
  const half = width / 2
  for (const side of ['.diff-old', '.diff-new']) {
    const w = await widthOf(view.locator(side).first())
    expect(Math.abs(w - half), `${side} is half the view`).toBeLessThanOrEqual(1)
  }
  // The file's path starts at the header's left, after its chevron, not centred in the button.
  const toggle = view.locator('.diff-toggle')
  const gap = await toggle.evaluate((el) => {
    const icon = el.querySelector('.icon')!.getBoundingClientRect()
    return icon.left - el.getBoundingClientRect().left
  })
  expect(gap, 'the chevron sits at the left of the header').toBeLessThanOrEqual(12)
})

test('status_lines_keep_their_width', async ({ page }) => {
  const question = { id: 'q', title: 'Pick One', options: [{ id: 'a', name: 'First' }, { id: 'b', name: 'Second' }] }
  await publish(svc, 'lock', 'options', 'Lock', { questions: [question] })
  await publish(svc, 'done', 'options', 'Done', { questions: [] }, { closed: true })
  await pair(page, svc, '/pages/lock')
  // The read-only line under Submit, once an answer waits for the agent.
  await page.getByRole('radio', { name: 'First' }).check()
  const submit = page.getByRole('button', { name: /^Submit/ })
  await submit.click()
  const lockLine = page.locator('.submit-row .lock-line')
  await expect(lockLine).toBeVisible()
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    // It stays on its own line under the buttons, and its text stops at text-max.
    const below = (await lockLine.evaluate((el) => el.getBoundingClientRect().top)) >= (await submit.evaluate((el) => el.getBoundingClientRect().bottom))
    expect(below, `read-only line under Submit at ${width}`).toBe(true)
    expect(await textWidthOf(lockLine), `read-only line text at ${width}`).toBeLessThanOrEqual(TEXT_MAX)
  }
  await at(page, 1920)
  // Clear Closed Pages' result line on the page list.
  await page.goto(`${svc.origin}/`)
  const main = page.getByRole('main')
  await main.getByRole('button', { name: 'Clear Closed Pages' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete Pages' }).click()
  await expect(main.locator('.clear-result')).toBeVisible()
  expect(await widthOf(main.locator('.clear-result')), 'clear result line').toBeLessThanOrEqual(TEXT_MAX)
})

test('page_list_uses_the_whole_column', async ({ page }) => {
  for (let i = 1; i <= 6; i++) await publish(svc, `g${i}`, 'checks', `Page ${i}`)
  await pair(page, svc)
  const all = page.getByRole('main').getByRole('region', { name: 'All Pages' })
  await expect(all.locator('.row')).toHaveCount(6)
  for (const width of WIDTHS) {
    await at(page, width)
    expect(await widthOf(page.locator('.list-table').first()), `table at ${width}`).toBe(COLUMN[width])
  }
  await page.getByRole('main').getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name: 'Cards' }).click()
  const tiles = all.locator('.page-tile')
  await expect(tiles).toHaveCount(6)
  const across: Record<number, number> = { 1280: 3, 1440: 4, 1600: 4, 1920: 5 }
  for (const width of WIDTHS) {
    await at(page, width)
    const xs = await tiles.evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().left)))
    expect(new Set(xs).size, `cards across at ${width}`).toBe(across[width])
    for (const w of await tiles.evaluateAll((els) => els.map((el) => el.getBoundingClientRect().width))) {
      expect(w, `card width at ${width}`).toBeGreaterThanOrEqual(19 * 16)
    }
  }
})

test('charts_stop_at_64rem', async ({ page }) => {
  await publish(svc, 'rep', 'report', 'Report', { format: 'markdown', body: REPORT_BODY })
  await pair(page, svc, '/pages/rep')
  const figure = report(page).locator('figure.ao-chart')
  const plot = figure.locator('svg.ao-chart-plot')
  await expect(plot).toBeVisible()
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    // The plot is redrawn for the width its figure is given (a ResizeObserver).
    await expect.poll(() => widthOf(figure), `figure at ${width}`).toBeLessThanOrEqual(CHART_MAX)
    await expect.poll(async () => Number(await plot.getAttribute('width')), `plot at ${width}`).toBe(Math.floor(await widthOf(figure)))
  }
})

test('laptop_layout_unchanged', async ({ page }) => {
  // Today's widths at a 1,280 px window, measured before this change: the column, its text and its tables.
  await publishAll()
  await pair(page, svc, '/pages/opts')
  await at(page, 1280)
  const today: [string, string, (page: Page) => Locator, number][] = [
    ['opts', 'summary', (p) => p.locator('.page-head .summary'), 1024],
    ['opts', 'question card', (p) => p.locator('.question').first(), 1024],
    ['opts', 'option card', (p) => p.locator('.option').first(), 990],
    ['opts', 'message box', (p) => p.locator('.message-box textarea'), 1024],
    ['plan', 'plan paragraph', (p) => p.locator('.plan-section .md > p').last(), 1024],
    ['plan', 'plan code', (p) => p.locator('.plan-section .md > .code-view'), 1024],
    ['rep', 'report paragraph', (p) => report(p).locator('p').first(), 974],
    ['rep', 'report table', (p) => report(p).locator('table').first(), 974],
    ['rep', 'chart', (p) => report(p).locator('figure.ao-chart'), 974],
    ['blk', 'text block', (p) => p.locator('.block-text > p'), 990],
    ['blk', 'block table', (p) => p.locator('.block-table-wrap'), 990],
    ['work', 'Work Status board', (p) => p.locator('.work-rows').first(), 1024],
    ['dec', 'decision card', (p) => p.locator('.ask').first(), 1024],
    ['dec', 'decision note box', (p) => p.locator('.ask textarea').first(), 990],
    ['drf', 'draft card', (p) => p.locator('.draft').first(), 1024],
    ['drf', 'draft paragraph', (p) => p.locator('.draft .draft-text > p').first(), 966],
    ['drf', 'draft code', (p) => p.locator('.draft .draft-text > .code-view'), 966],
    ['drf', 'draft editor', (p) => p.locator('.draft-editor'), 990],
    ['blk', 'block note', (p) => p.locator('.note textarea'), 990],
  ]
  for (const [id, name, loc, width] of today) {
    await open(page, id)
    expect(await widthOf(loc(page)), name).toBe(width)
  }
  await page.goto(`${svc.origin}/`)
  expect(await widthOf(page.locator('.list-table').first())).toBe(1024)
})

const bar = (page: Page) => page.getByRole('banner')
const navLinks = (page: Page) => bar(page).getByRole('navigation').getByRole('link')
/** The status as screen readers hear it, outside the bar, and its words in the bar (reload-after-update D2). */
const barStatus = (page: Page) => page.locator('.offline-said[role="status"]')
const offlineWords = (page: Page) => bar(page).getByText('Reconnecting…', { exact: true })
/** What stands in for the status's words in a narrow window (fix-narrow-nav D6). */
const statusIcon = (page: Page) => bar(page).getByRole('img', { name: 'Reconnecting…' })

/** Keeps the live connection down, so the bar shows its status. For before the first navigation: a stream already open isn't cut. */
const dropConnection = (page: Page) => page.route('**/api/events', (route) => route.abort())

/** Nothing scrolls sideways, and the brand, each nav link and the status icon lie inside the window, so a bar that clips one fails too (D5). */
async function expectBarFits(page: Page, where: string): Promise<void> {
  const root = await page.evaluate(() => {
    const { scrollWidth, clientWidth } = document.documentElement
    return { scrollWidth, clientWidth }
  })
  expect(root.scrollWidth, `page width, ${where}`).toBeLessThanOrEqual(root.clientWidth)
  await expect(statusIcon(page), `status icon, ${where}`).toBeVisible()
  await expect(bar(page).locator('.brand'), `brand, ${where}`).toHaveAccessibleName('Agent Office')
  await expect(navLinks(page), `nav links, ${where}`).toHaveCount(3)
  for (const part of [bar(page).locator('.brand'), ...(await navLinks(page).all()), statusIcon(page)]) {
    await expectInWindow(page, part, where)
  }
}

async function expectInWindow(page: Page, loc: Locator, where: string): Promise<void> {
  const { left, right, clientWidth } = await loc.evaluate((el) => {
    const { left, right } = el.getBoundingClientRect()
    return { left, right, clientWidth: document.documentElement.clientWidth }
  })
  expect(left, `left edge of ${String(loc)}, ${where}`).toBeGreaterThanOrEqual(0)
  expect(right, `right edge of ${String(loc)}, ${where}`).toBeLessThanOrEqual(clientWidth)
}

/** How many lines each of the bar's words takes: 0 for words not drawn, or drawn for screen readers only. */
async function barWords(page: Page): Promise<Record<string, number>> {
  const words: [string, Locator][] = [
    ['brand', bar(page).locator('.brand').getByText('Agent Office')],
    ['All Pages', navLinks(page).getByText('All Pages', { exact: true })],
    ['Waiting on You', navLinks(page).getByText('Waiting on You', { exact: true })],
    ['count', bar(page).locator('.nav-count')],
    ['Settings', navLinks(page).getByText('Settings', { exact: true })],
    ['status', offlineWords(page)],
  ]
  const lines: Record<string, number> = {}
  for (const [name, loc] of words) {
    lines[name] = await loc.evaluate((el) => {
      if (el.getBoundingClientRect().width <= 1) return 0
      const range = document.createRange()
      range.selectNodeContents(el)
      return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size
    })
  }
  return lines
}

const ALL_WORDS = { brand: 1, 'All Pages': 1, 'Waiting on You': 1, count: 1, Settings: 1, status: 1 }

/** A desktop session of the repo `agent-office`: its pages have the Open button. */
const DESK = 'e2e-desk'
const deskReports = () => hook(svc, DESK, 'start', '/u/repos/agent-office', undefined, 'local_e2e-desk')

/** A title of 200 characters: more than two lines of any stacked row or card. */
const LONG_TITLE = 'A page title that runs on past two lines '.repeat(5).slice(0, 199) + '.'

/** Shows the page list or Waiting on You as `layout`. */
async function showAs(page: Page, layout: 'List' | 'Cards'): Promise<void> {
  await page.getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name: layout, exact: true }).click()
  await expect(page.locator('.held-list')).toHaveAttribute('data-layout', layout.toLowerCase())
}

test('top_bar_fits_narrow_windows', async ({ page }) => {
  // The page header at its fullest: the fixture's item, date and summary, with a status and an unattended request.
  const options = fixture('options')
  await deskReports()
  await publish(svc, 'opts', 'options', options.title, options.data, { status: 'Waiting for the database choice' }, DESK, ['--request-unattended'])
  await publish(svc, 'long', 'checks', LONG_TITLE, {}, undefined, DESK)
  await dropConnection(page)
  await pair(page, svc, '/pages/opts')
  const open = page.locator('[data-role="open"]').first()
  const views: [string, Locator, ('List' | 'Cards')?][] = [
    ['/pages/opts', page.locator('.page-head h1')],
    ['/settings', page.getByRole('heading', { name: 'Settings', level: 1 })],
    ['/', open, 'List'],
    ['/waiting', open, 'List'],
    ['/', open, 'Cards'],
    ['/waiting', open, 'Cards'],
  ]
  await expect(page.locator('.page-head')).toContainText('(off in Settings)')
  for (const [path, shown, layout] of views) {
    await page.goto(`${svc.origin}${path}`)
    if (layout) await showAs(page, layout)
    await expect(shown).toBeVisible()
    await expect(barStatus(page)).toHaveText('Reconnecting…')
    for (const width of [320, 375, 414]) {
      await page.setViewportSize({ width, height: 900 })
      await expectBarFits(page, `${path}${layout ? ` as ${layout}` : ''} at ${width}`)
      for (const [i, name] of ['All Pages', 'Waiting on You (1)', 'Settings'].entries()) {
        await expect(navLinks(page).nth(i)).toHaveAccessibleName(name)
      }
    }
  }
})

test('top_bar_keeps_its_labels_when_they_fit', async ({ page }) => {
  await dropConnection(page)
  await pair(page, svc, '/settings')
  await expect(barStatus(page)).toHaveText('Reconnecting…')
  for (const width of [1280, 784]) {
    await page.setViewportSize({ width, height: 900 })
    await expect.poll(() => barWords(page), `words at ${width}`).toEqual(ALL_WORDS)
  }
})

/** The status icon's tooltip. */
const statusTip = (page: Page) => bar(page).locator('.tip', { hasText: 'Reconnecting…' })

/** Presses Tab from the top of the page and names each control it stops on, up to the first one past the bar. */
async function barStops(page: Page): Promise<string[]> {
  const stops: string[] = []
  await page.locator('.brand').focus()
  for (;;) {
    await page.keyboard.press('Tab')
    const name = await page.evaluate(() => {
      const el = document.activeElement
      return el?.closest('header.top') ? (el.getAttribute('aria-label') ?? el.textContent ?? '').trim() : undefined
    })
    if (name === undefined) return stops
    stops.push(name)
  }
}

test('narrow_top_bar_keeps_the_status', async ({ page }) => {
  await dropConnection(page)
  await page.setViewportSize({ width: 320, height: 900 })
  await pair(page, svc, '/settings')
  await expect(barStatus(page)).toHaveText('Reconnecting…')
  await expect(statusIcon(page)).toBeVisible()
  await expect(statusTip(page)).toHaveCount(0)

  const expectTip = async (how: string) => {
    await expect(statusTip(page), how).toBeVisible()
    await expectInWindow(page, statusTip(page), how)
    await expectBarFits(page, how)
  }
  // The icon follows the last nav link.
  await navLinks(page).last().focus()
  await page.keyboard.press('Tab')
  await expect(statusIcon(page)).toBeFocused()
  await expectTip('focus')
  await page.keyboard.press('Shift+Tab')
  await expect(statusTip(page)).toHaveCount(0)
  await statusIcon(page).hover()
  await expectTip('pointer rest')

  await page.setViewportSize({ width: 1280, height: 900 })
  const stops = await barStops(page)
  expect(stops).toContain('Settings')
  expect(stops).not.toContain('Reconnecting…')
})

test('top_bar_gives_way_in_order', async ({ page }) => {
  // The widest bar: a three-digit Waiting count, from a listing of 100 waiting pages.
  await publishFixture(svc, 'opts', fixture('options'))
  await page.route('**/api/pages', async (route) => {
    const response = await route.fetch()
    const listing = (await response.json()) as { pages: object[] }
    const pages = Array.from({ length: 100 }, (_, i) => ({ ...listing.pages[0], id: `opts-${i}` }))
    await route.fulfill({ response, json: { ...listing, pages, waiting: pages.map((p) => p.id) } })
  })
  await dropConnection(page)
  await pair(page, svc, '/settings')
  await expect(barStatus(page)).toHaveText('Reconnecting…')
  await expect(bar(page).locator('.nav-count')).toHaveText('(100)')

  const iconStatus = { ...ALL_WORDS, status: 0 }
  const iconLinks = { ...iconStatus, 'All Pages': 0, 'Waiting on You': 0, Settings: 0 }
  const steps: [number, Record<string, number>][] = [
    [784, ALL_WORDS],
    [783, iconStatus],
    [720, iconStatus],
    [719, iconLinks],
    [464, iconLinks],
    [463, { ...iconLinks, brand: 0 }],
    [320, { ...iconLinks, brand: 0 }],
  ]
  for (const [width, words] of steps) {
    await page.setViewportSize({ width, height: 900 })
    await expect.poll(() => barWords(page), `words at ${width}`).toEqual(words)
    if (words.status === 0) {
      await expectBarFits(page, `at ${width}`)
      // The bar's side padding, which the icon sits against: `md` below 29 rem, `xl` above.
      const space = await statusIcon(page).evaluate((el) => document.documentElement.clientWidth - el.getBoundingClientRect().right)
      expect(space, `space after the status icon at ${width}`).toBeCloseTo(width < 464 ? 12 : 24, 1)
    } else {
      await expect(statusIcon(page)).toBeHidden()
      await expectInWindow(page, offlineWords(page), `at ${width}`)
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width)
    }
  }
})

test('icon_only_nav_shows_its_label', async ({ page }) => {
  await pair(page, svc, '/settings')
  const tip = bar(page).getByRole('navigation').locator('.tip')
  for (const width of [375, 1280]) {
    await page.setViewportSize({ width, height: 900 })
    await page.locator('.brand').focus()
    for (const [i, label] of ['All Pages', 'Waiting on You', 'Settings'].entries()) {
      await page.keyboard.press('Tab')
      await expect(navLinks(page).nth(i)).toBeFocused()
      // One tip at a time: drawn when the link is only an icon, never beside its label.
      await expect(tip, `tip at ${width}`).toHaveText([label])
      await expect(tip, `tip at ${width}`).toBeVisible({ visible: width === 375 })
      if (width === 375) await expectInWindow(page, tip, `tip at ${width}`)
    }
    await expect(bar(page).locator('.nav-count'), `count at ${width}`).toBeInViewport({ ratio: 1 })

    // Settings is the view shown and has focus: its link still fills the bar's height, with the underline and the ring inside it.
    const active = await navLinks(page).last().evaluate((el) => {
      const link = el.getBoundingClientRect()
      const header = el.closest('header')
      const line = getComputedStyle(el, '::after')
      const ring = getComputedStyle(el)
      return {
        unfilled: [link.top - (header?.getBoundingClientRect().top ?? 0), (header?.clientHeight ?? 0) - link.height],
        underline: [line.left, line.right, line.bottom, line.height],
        ring: [ring.outlineStyle, ring.outlineWidth, ring.outlineOffset],
      }
    })
    expect(active, `active link at ${width}`).toEqual({
      unfilled: [0, 0],
      underline: ['12px', '12px', '0px', '2px'],
      ring: ['solid', '2px', '-4px'],
    })
  }

  // Pointer rest shows it too, once keyboard focus has gone.
  await page.setViewportSize({ width: 375, height: 900 })
  await navLinks(page).last().blur()
  await expect(tip).toHaveCount(0)
  await navLinks(page).first().hover()
  await expect(tip).toHaveText(['All Pages'])
  await expect(tip).toBeVisible()
})

test('page_header_stacks_in_narrow_windows', async ({ page }) => {
  const id = `session-${'0123456789abcdef'.repeat(4)}`
  await publish(svc, 'short', 'checks', 'Comment Popover Check')
  await publish(svc, 'long', 'checks', id)
  await pair(page, svc, '/pages/short')
  const title = page.locator('.page-head h1')

  /** Where the title, the buttons and what follows them sit, against the column, and which words are split across lines. */
  const layout = () =>
    page.locator('.page-head').evaluate((head) => {
      const box = (selector: string) => {
        const { left, right, top, bottom } = head.querySelector(selector)!.getBoundingClientRect()
        return { left, right, top, bottom }
      }
      const text = head.querySelector('h1')!.firstChild!
      const split = [...text.textContent!.matchAll(/\S+/g)].filter((word) => {
        const range = document.createRange()
        range.setStart(text, word.index)
        range.setEnd(text, word.index + word[0].length)
        return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size > 1
      })
      const { scrollWidth, clientWidth } = document.documentElement
      return {
        column: head.getBoundingClientRect(),
        title: box('h1'),
        message: box('.message'),
        remove: box('.delete'),
        madeBy: box('.made-by'),
        split: split.map((word) => word[0]),
        overflow: scrollWidth - clientWidth,
      }
    })
  const expectStacked = async (where: string) => {
    const at = await layout()
    expect(at.title.left, `title's left edge, ${where}`).toBeCloseTo(at.column.left, 0)
    expect(at.title.right, `title's right edge, ${where}`).toBeCloseTo(at.column.right, 0)
    expect(at.message.top, `Message under the title, ${where}`).toBeGreaterThanOrEqual(at.title.bottom)
    expect(at.remove.top, `one row of buttons, ${where}`).toBe(at.message.top)
    expect(at.message.right, `Message before Delete, ${where}`).toBeLessThan(at.remove.left)
    expect(at.remove.right, `Delete at the column's edge, ${where}`).toBeCloseTo(at.column.right, 0)
    expect(at.madeBy.top - at.remove.bottom, `space under the buttons, ${where}`).toBeCloseTo(8, 0)
    expect(at.overflow, `sideways scroll, ${where}`).toBeLessThanOrEqual(0)
    return at
  }

  for (const width of [375, 639]) {
    await page.setViewportSize({ width, height: 900 })
    await expect(title).toHaveText('Comment Popover Check')
    expect((await expectStacked(`at ${width}`)).split, `split words at ${width}`).toEqual([])
  }
  for (const width of [640, 1280]) {
    await page.setViewportSize({ width, height: 900 })
    const at = await layout()
    expect(at.message.top, `Message on the title's row at ${width}`).toBeLessThan(at.title.bottom)
    expect(at.message.left, `Message beside the title at ${width}`).toBeGreaterThanOrEqual(at.title.right)
    expect(at.remove.right, `Delete at the column's edge at ${width}`).toBeCloseTo(at.column.right, 0)
  }

  // A word longer than the column still breaks inside, rather than overflow.
  await page.setViewportSize({ width: 375, height: 900 })
  await open(page, 'long')
  expect((await expectStacked('long id at 375')).split).toEqual([id])
})

const QUESTION = { questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }] }] }

/** What the list says of every page's agent: its session's state, how many answers each page has undelivered, and the name an open page's mark then has. */
interface AgentState {
  owner: { run_open: boolean; not_listening_since_ms: number | null; last_hook_ms: number | null }
  held: number
  name: string
  /** What the mark draws: the dot, the icon, or the icon and its warning. */
  dots: number
  icons: number
}
const RUNNING: AgentState = {
  owner: { run_open: true, not_listening_since_ms: null, last_hook_ms: null },
  held: 0,
  name: 'Running unattended',
  dots: 1,
  icons: 0,
}
const LONG_UNHEARD = { run_open: false, not_listening_since_ms: 0, last_hook_ms: 0 }
const NOT_LISTENING: AgentState = { owner: LONG_UNHEARD, held: 0, name: 'Agent idle, not listening', dots: 0, icons: 1 }
/** The widest agent tooltip. */
const UNDELIVERED: AgentState = { owner: LONG_UNHEARD, held: 1, name: 'Agent not listening, answer not delivered', dots: 0, icons: 2 }

/**
 * A closed page, one with neither state and a waiting one with a long title,
 * newest last, all with the Open button and their agent as `agent` says.
 * Returns a function that loads the page again with another agent state.
 */
async function listEachState(page: Page, agent: AgentState): Promise<(next: AgentState) => Promise<void>> {
  await deskReports()
  await publish(svc, 'shut', 'options', 'Closed Question', QUESTION, undefined, DESK)
  await patchState(svc, 'shut', { closed: true })
  await publish(svc, 'plain', 'checks', 'Release Checks', {}, undefined, DESK)
  await publish(svc, 'ask', 'decisions', LONG_TITLE, fixture('decisions').data, undefined, DESK)
  await page.route('**/api/pages', async (route) => {
    const response = await route.fetch()
    const listing = (await response.json()) as { sessions: Record<string, object>; pages: object[] }
    const sessions = Object.fromEntries(Object.entries(listing.sessions).map(([id, owner]) => [id, { ...owner, ...agent.owner }]))
    const pages = listing.pages.map((p) => ({ ...p, held: agent.held }))
    await route.fulfill({ response, json: { ...listing, sessions, pages } })
  })
  return async (next) => {
    agent = next
    await page.reload()
  }
}

/** The agent's mark in an open page's row or card draws what `agent` says, so the checks of its parts find them. */
async function expectMarkDrawn(item: Locator, agent: AgentState): Promise<void> {
  await expect(item.locator('.agent-dot .dot')).toHaveCount(agent.dots)
  await expect(item.locator('.agent-dot .icon')).toHaveCount(agent.icons)
}

/** Rests on each of the row's or card's controls and icons in turn: its tooltip says `text` and lies inside the window. */
async function expectTipsFit(page: Page, item: Locator, kind: 'row' | 'tile', type: string, agent: string, where: string): Promise<void> {
  const tips: [string, string][] = [
    ['type', type],
    ['agent', agent],
    ['open', 'Open in Claude'],
    ['pin', 'Pin'],
    ['delete', 'Delete'],
  ]
  for (const [part, text] of tips) {
    await item.locator(`.${kind}-${part}`).hover()
    await expect(item.locator('.tip'), `${part} tooltip, ${where}`).toHaveText([text])
    await expectInWindow(page, item.locator('.tip'), `${part} tooltip, ${where}`)
    // A stacked row's type tooltip hangs over the agent under it, and stays while the pointer is on it.
    await page.mouse.move(5, 5)
    await expect(page.locator('.tip')).toHaveCount(0)
  }
}

/** How many lines the agent's tooltip takes in a row or card. */
async function agentTipLines(page: Page, item: Locator, kind: 'row' | 'tile'): Promise<number> {
  await item.locator(`.${kind}-agent`).hover()
  const lines = await item.locator('.tip').evaluate((el) => {
    const cs = getComputedStyle(el)
    return (el.getBoundingClientRect().height - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom)) / parseFloat(cs.lineHeight)
  })
  await page.mouse.move(5, 5)
  await expect(page.locator('.tip')).toHaveCount(0)
  return lines
}

/** The pairs among `selectors`' boxes in `item` that overlap, but for the agent's icon and the warning that lies over it. */
const overlaps = (item: Locator, selectors: string[]) =>
  item.evaluate((el, wanted) => {
    const boxes = wanted.flatMap((s) =>
      [...el.querySelectorAll(s)].map((e) => ({ s, mark: e.closest('.agent-dot'), r: e.getBoundingClientRect() })),
    )
    return boxes.flatMap((a, i) =>
      boxes
        .slice(i + 1)
        .filter((b) => a.mark === null || a.mark !== b.mark)
        .filter((b) => a.r.left < b.r.right && b.r.left < a.r.right && a.r.top < b.r.bottom && b.r.top < a.r.bottom)
        .map((b) => `${a.s} and ${b.s}`),
    )
  }, selectors)

const noSidewaysScroll = async (page: Page, where: string) =>
  expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), `sideways scroll, ${where}`).toBeLessThanOrEqual(0)

/** Whether an element's text shows whole, with nothing cut off. */
const showsWhole = (loc: Locator) => loc.evaluate((el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight)

/** An agent mark's dot, or its icon and the warning over it. */
const MARK_PARTS = ['.dot', '.icon:first-child', '.icon + .icon']
const ROW_FIELDS = [
  ...['.row-type .icon', '.row-title', '.row-problem', '.row-age', '.row-state .tag', ...MARK_PARTS.map((part) => `.row-agent ${part}`), '.row-owner'],
  ...['open', 'pin', 'delete'].map((role) => `[data-role="${role}"]`),
]

test('list_rows_stack_in_narrow_windows', async ({ page }) => {
  const showAgent = await listEachState(page, RUNNING)
  await pair(page, svc)
  const all = page.getByRole('region', { name: 'All Pages' })
  const rows = all.locator('.row')
  await expect(rows).toHaveCount(3)
  const [long, plain, closed] = [rows.nth(0), rows.nth(1), rows.nth(2)]
  const boxOf = (loc: Locator) =>
    loc.evaluate((el) => {
      const { left, right, top, bottom, width, height } = el.getBoundingClientRect()
      return { left, right, top, bottom, width, height }
    })
  /** The shape of one loading row or listed row: its height, where its title, repo and age sit, and how far down its type, title and age are. */
  const shape = async (row: Locator, [type, title, repo, age]: [string, string, string, string]) => {
    const outer = await boxOf(row)
    const down = async (part: string) => {
      const { top, height } = await boxOf(row.locator(part))
      return top + height / 2 - outer.top
    }
    const across = [(await boxOf(row.locator(title))).left, (await boxOf(row.locator(repo))).left, (await boxOf(row.locator(age))).right]
    return [outer.height, ...across, await down(type), await down(title), await down(age)].map(Math.round)
  }
  /** How far the type icon's middle and the title's first line's middle are from the age's. */
  const offTheAge = (row: Locator) =>
    row.evaluate((el) => {
      const middle = ({ top, height }: DOMRect) => top + height / 2
      const line = document.createRange()
      line.selectNodeContents(el.querySelector('.row-title')!)
      const age = middle(el.querySelector('.row-age')!.getBoundingClientRect())
      return Math.max(
        Math.abs(middle(el.querySelector('.row-type .icon')!.getBoundingClientRect()) - age),
        Math.abs(middle(line.getClientRects()[0]!) - age),
      )
    })
  const listed: Record<number, number[]> = {}

  const stacked = [320, 375, 767]
  for (const width of stacked) {
    const where = `at ${width}`
    await page.setViewportSize({ width, height: 900 })
    await noSidewaysScroll(page, where)
    // The heading row is out of sight, but still names the columns.
    expect(await widthOf(all.locator('.list-head')), `heading row, ${where}`).toBeLessThanOrEqual(1)
    for (const name of ['Page', 'Repo', 'State', 'Agent', 'Age']) {
      await expect(all.getByRole('columnheader', { name, exact: true })).toHaveCount(1)
    }

    for (const row of await rows.all()) {
      const cell = await boxOf(row.locator('.row-page'))
      expect(cell.width, `title cell, ${where}`).toBeGreaterThanOrEqual(8 * 16)
      expect((await boxOf(row.locator('.row-owner'))).top, `repo under the title, ${where}`).toBeGreaterThanOrEqual(cell.bottom)
      expect(await showsWhole(row.locator('.row-owner')), `repo shows whole, ${where}`).toBe(true)
      expect(await overlaps(row, ROW_FIELDS), `overlaps, ${where}`).toEqual([])
      const state = row.locator('.row-state .tag')
      if (await state.count()) {
        expect((await boxOf(state)).right, `state ends where the age does, ${where}`).toBeCloseTo((await boxOf(row.locator('.row-age'))).right, 0)
      }
    }
    // The type and the title start at the row's top, level with the age, beside a state and over two lines.
    await expect(closed.locator('.row-state')).toHaveText('Closed')
    expect(await offTheAge(closed), `one-line title with a state, ${where}`).toBeLessThanOrEqual(2)
    expect(await offTheAge(long), `two-line title, ${where}`).toBeLessThanOrEqual(2)

    expect(await showsWhole(plain.locator('.row-title')), `short title shows whole, ${where}`).toBe(true)
    // A long title takes two lines, the second cut short.
    const title = await long.locator('.row-title').evaluate((el) => ({
      lines: el.clientHeight / parseFloat(getComputedStyle(el).lineHeight),
      cut: el.scrollHeight > el.clientHeight,
      ellipsis: getComputedStyle(el).getPropertyValue('-webkit-line-clamp'),
    }))
    expect(title, `long title, ${where}`).toEqual({ lines: 2, cut: true, ellipsis: '2' })

    // With no heading row above it the first row takes the table's top corners, and an only row all four.
    const radius = (loc: Locator) => loc.evaluate((el) => getComputedStyle(el).borderRadius)
    expect(await radius(long), `first row's corners, ${where}`).toBe('5px 5px 0px 0px')
    expect(await radius(page.getByRole('region', { name: 'Waiting on You' }).locator('.row')), `only row's corners, ${where}`).toBe('5px')

    await expectMarkDrawn(long, RUNNING)
    await expectTipsFit(page, long, 'row', 'Decisions page', RUNNING.name, where)
    listed[width] = await shape(plain, ['.row-type .icon', '.row-title', '.row-owner', '.row-age'])
  }

  // With nothing listening, and with an answer stuck too, the icon and the warning overlap nothing and the longer names fit.
  await page.setViewportSize({ width: 320, height: 900 })
  for (const agent of [NOT_LISTENING, UNDELIVERED]) {
    const where = `${agent.name}, at 320`
    await showAgent(agent)
    await expectMarkDrawn(long, agent)
    await noSidewaysScroll(page, where)
    for (const row of await rows.all()) expect(await overlaps(row, ROW_FIELDS), `overlaps, ${where}`).toEqual([])
    expect(await shape(plain, ['.row-type .icon', '.row-title', '.row-owner', '.row-age']), `row's shape, ${where}`).toEqual(listed[320])
    await expectTipsFit(page, long, 'row', 'Decisions page', agent.name, where)
  }

  // From 48 rem a row is one line, under its heading row.
  for (const width of [768, 1280]) {
    await page.setViewportSize({ width, height: 900 })
    await expect(all.getByRole('columnheader', { name: 'Page', exact: true })).toBeInViewport()
    for (const row of await rows.all()) expect((await boxOf(row)).height, `row height at ${width}`).toBeLessThanOrEqual(41)
  }

  // A failed action says so under the title, which keeps its width.
  failOpening(svc, true)
  await page.setViewportSize({ width: 320, height: 900 })
  const before = await boxOf(plain.locator('.row-title'))
  await plain.locator('[data-role="open"]').click()
  const problem = plain.getByRole('alert')
  await expect(problem).toHaveText('Not opened (open_failed)')
  const [title, said, cell] = [await boxOf(plain.locator('.row-title')), await boxOf(problem), await boxOf(plain.locator('.row-page'))]
  expect(title.width, 'title beside a problem').toBe(before.width)
  expect(said.top, 'problem under the title').toBeGreaterThanOrEqual(title.bottom)
  expect(said.right, 'problem inside its cell').toBeLessThanOrEqual(cell.right)
  expect(await showsWhole(problem), 'problem shows whole').toBe(true)
  expect(await overlaps(plain, ROW_FIELDS)).toEqual([])
  await noSidewaysScroll(page, 'with a problem')

  // Loading rows take the shape of a row with a one-line title and no state.
  await page.route('**/api/pages', () => {
    // Held: never answered.
  })
  await page.goto(`${svc.origin}/`)
  const loading = page.locator('.skeleton-row').first()
  await expect(loading).toBeVisible()
  for (const width of stacked) {
    await page.setViewportSize({ width, height: 900 })
    expect(await shape(loading, ['.skeleton-type', '.skeleton-title', '.skeleton-repo', '.skeleton-age']), `loading row at ${width}`).toEqual(listed[width])
    await noSidewaysScroll(page, `loading at ${width}`)
  }
})

test('narrowest_window_card_footer_fits', async ({ page }) => {
  const showAgent = await listEachState(page, RUNNING)
  await pair(page, svc)
  await showAs(page, 'Cards')
  const tiles = page.getByRole('region', { name: 'All Pages' }).locator('.page-tile')
  await expect(tiles).toHaveCount(3)
  const parts = ['.tile-type .icon', '.tile-state .tag', ...MARK_PARTS.map((part) => `.tile-agent ${part}`), '[data-role="open"]', '[data-role="pin"]', '[data-role="delete"]']
  /** The footer and its tooltips fit with the window `width` wide. */
  const expectFits = async (width: number, agent: AgentState) => {
    const where = `${agent.name}, at ${width}`
    await page.setViewportSize({ width, height: 900 })
    await expectMarkDrawn(tiles.first(), agent)
    await noSidewaysScroll(page, where)
    const places: number[][] = []
    for (const tile of await tiles.all()) {
      expect(await widthOf(tile), `card width, ${where}`).toBeCloseTo(await columnWidth(page), 0)
      expect(await overlaps(tile, parts), `overlaps, ${where}`).toEqual([])
      const at = await tile.evaluate((el, wanted) => {
        const card = el.getBoundingClientRect()
        const cs = getComputedStyle(el)
        const rights = wanted.flatMap((s) => [...el.querySelectorAll(s)].map((e) => e.getBoundingClientRect().right))
        const lefts = ['.tile-type', '.tile-state', '.tile-agent', '.tile-open', '.tile-pin', '.tile-delete'].map(
          (s) => el.querySelector(s)!.getBoundingClientRect().left - card.left,
        )
        return { room: card.right - parseFloat(cs.borderRightWidth) - parseFloat(cs.paddingRight) - Math.max(...rights), lefts }
      }, parts)
      expect(at.room, `footer inside the padding, ${where}`).toBeGreaterThanOrEqual(0)
      places.push(at.lefts.map(Math.round))
    }
    expect(places[1], `closed or open, each field in its place, ${where}`).toEqual(places[0])
    expect(places[2], `closed or open, each field in its place, ${where}`).toEqual(places[0])
    await expectTipsFit(page, tiles.first(), 'tile', 'Decisions page', agent.name, where)
  }
  // Either side of the width where the footer tightens, too.
  for (const width of [320, 367, 368]) await expectFits(width, RUNNING)
  expect(await agentTipLines(page, tiles.first(), 'tile'), RUNNING.name).toBe(1)

  // With nothing listening, and with an answer stuck too. Only the longest name wraps.
  await showAgent(NOT_LISTENING)
  await expectFits(320, NOT_LISTENING)
  expect(await agentTipLines(page, tiles.first(), 'tile'), NOT_LISTENING.name).toBe(1)
  await showAgent(UNDELIVERED)
  await expectFits(320, UNDELIVERED)
  expect(await agentTipLines(page, tiles.first(), 'tile'), UNDELIVERED.name).toBe(2)

  // Two columns: the right-hand card's agent sits furthest to the right.
  await page.setViewportSize({ width: 700, height: 900 })
  const [left, right] = [(await tiles.nth(0).boundingBox())!, (await tiles.nth(1).boundingBox())!]
  expect(right.y).toBe(left.y)
  expect(right.x).toBeGreaterThan(left.x)
  await expectTipsFit(page, tiles.nth(1), 'tile', 'Checks page', UNDELIVERED.name, 'on the right-hand card at 700')
})
