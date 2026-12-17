import { type Locator, type Page, expect, test } from '@playwright/test'
import { type Service, fixture, pair, publish, publishFixture, reply, selectInReport, startService, stopService } from './harness'

// The page column on large windows (widen-page-column, fix-question-page-width;
// browser-ui: Page Column Widens on Large Windows, Text Keeps Its Width in a
// Wide Column, Boxes Span the Column). Widths are CSS pixels at a 16 px root.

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
  // The report's comment bar and form, once some of its text is selected.
  await open(page, 'rep')
  await selectInReport(page, 'Findings')
  await expect(page.locator('.comment-bar')).toBeVisible()
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    const { width: w, box } = await inItsBox(page.locator('.comment-bar'))
    expect(Math.abs(w - box), `comment bar at ${width} fills its box`).toBeLessThanOrEqual(1)
    expect(w, `comment bar at ${width} is wider than text`).toBeGreaterThan(TEXT_MAX)
  }
  await page.getByRole('button', { name: 'Comment', exact: true }).click()
  const form = page.locator('.comment-form')
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    for (const [name, loc] of [['comment form', form], ['comment text box', form.locator('textarea')]] as const) {
      const { width: w, box } = await inItsBox(loc)
      expect(Math.abs(w - box), `${name} at ${width} fills its box`).toBeLessThanOrEqual(1)
      expect(w, `${name} at ${width} is wider than text`).toBeGreaterThan(TEXT_MAX)
    }
    expect(await textWidthOf(form.locator('textarea')), `comment text at ${width}`).toBeLessThanOrEqual(TEXT_MAX)
  }
  // The comment outbox, while a comment is on its way (its request is held).
  await page.route('**/api/pages/rep/answers', () => {})
  await form.locator('textarea').fill(LONG)
  await form.getByRole('button', { name: 'Send Comment' }).click()
  const outbox = page.locator('.comment-outbox')
  await expect(outbox).toBeVisible()
  for (const width of WIDTHS.slice(1)) {
    await at(page, width)
    const { width: w, box } = await inItsBox(outbox)
    expect(Math.abs(w - box), `comment outbox at ${width} fills its box`).toBeLessThanOrEqual(1)
    expect(w, `comment outbox at ${width} is wider than text`).toBeGreaterThan(TEXT_MAX)
    expect(await widthOf(outbox.locator('.answer-text')), `outbox text at ${width}`).toBeLessThanOrEqual(TEXT_MAX)
    expect(await textWidthOf(outbox.locator('.answer-quote')), `outbox quote at ${width}`).toBeLessThanOrEqual(TEXT_MAX)
  }
  await page.unrouteAll({ behavior: 'ignoreErrors' })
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
