import { type Locator, type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, commentControl, finishSelection, pair, publish, startService, stopService, watchForScript } from './harness'

// A Markdown file in a diff shown Rendered (add-rendered-diff): the marked
// document in place of the file's rows, and comments in both.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** A `git diff` of one file whose only hunk is `body`. */
function patchOf(path: string, body: string[]): string {
  const old = body.filter((line) => line[0] !== '+').length
  const now = body.filter((line) => line[0] !== '-').length
  return [`diff --git a/${path} b/${path}`, `--- a/${path}`, `+++ b/${path}`, `@@ -1,${old} +1,${now} @@`, ...body, ''].join('\n')
}

const GUIDE = patchOf('docs/guide.md', [
  ' # Sign In',
  ' ',
  '-Your session lasts **30 days**, then it ends.',
  '+Your session lasts **14 days**, then it ends.',
  ' ',
  ' - Pair a browser.',
  '+- Remove a browser.',
  ' ',
  ' | Limit | Value |',
  ' |---|---|',
  '-| Browsers | 5 |',
  '+| Browsers | 10 |',
  ' ',
  ' ```sh',
  '-npm test',
  '+pnpm test',
  ' cd web',
  ' ```',
])
const CODE = patchOf('web/app.ts', ['-const a = 1', '+const a = 2'])

/** A page with a diff in a block. */
const publishDiff = (id: string, patch: string, before = 'Before the diff.') =>
  publish(svc, id, 'blocks', 'A Diff', { blocks: [{ type: 'text', body: before }, { type: 'diff', id: 'diff', patch }] })

const files = (page: Page) => page.locator('.diff-view .diff-file')
const rendered = (page: Page) => page.locator('.diff-view .diff-rendered')
const button = (page: Page, name: string) => files(page).first().getByRole('button', { name, exact: true })
const rows = (page: Page) => page.locator('.comment-index [data-comment-thread]')
const card = (page: Page) => page.getByRole('dialog', { name: /^Thread: / })

/** The ranges of a highlight, as text, each with whether it is in Rendered. */
const highlighted = (page: Page, name = 'ao-comment'): Promise<[string, 'rendered' | 'rows'][]> =>
  page.evaluate(
    (n) =>
      [...(CSS.highlights.get(n) ?? [])].map((r) => [
        r.toString(),
        r.startContainer.parentElement?.closest('[data-ao-rendered]') ? 'rendered' : 'rows',
      ]),
    name,
  )

/** Drags the mouse from the start of `from` to the end of `to`, both where they are first drawn in `scope`. */
async function select(page: Page, scope: Locator, from: string, to = from): Promise<void> {
  const at = await scope.first().evaluate(
    (el, [first, last]) => {
      el.scrollIntoView({ block: 'center' })
      const box = (wanted: string) => {
        const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          const i = (node.nodeValue ?? '').indexOf(wanted)
          if (i < 0 || node.parentElement?.closest('[inert]')) continue
          const range = document.createRange()
          range.setStart(node, i)
          range.setEnd(node, i + wanted.length)
          return range.getBoundingClientRect()
        }
        throw new Error(`text not found: ${wanted}`)
      }
      const [a, b] = [box(first!), box(last!)]
      return { x1: a.left + 1, y1: (a.top + a.bottom) / 2, x2: b.right - 1, y2: (b.top + b.bottom) / 2 }
    },
    [from, to],
  )
  await page.mouse.move(at.x1, at.y1)
  await page.mouse.down()
  await page.mouse.move(at.x2, at.y2, { steps: 8 })
  await page.mouse.up()
}

const comment = (page: Page) => commentControl(page).getByRole('button', { name: 'Comment', exact: true })

/** Comments on what is selected. Returns the quote the compose box shows. */
async function send(page: Page, text: string): Promise<string> {
  await comment(page).click()
  const box = page.getByRole('form', { name: /^Comment on / })
  const quote = await box.locator('.comment-box-quote').innerText()
  await box.getByRole('textbox', { name: 'Comment' }).fill(text)
  await box.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(box).toHaveCount(0)
  await expect(rows(page).filter({ hasText: text })).toHaveCount(1)
  return quote
}

/** The anchors of the comments the agent takes. */
async function anchors(): Promise<{ start: number; end: number; quote: string; code?: unknown }[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((line) => line.trim() !== '')
    .map((line) => (JSON.parse(line) as { anchor: { start: number; end: number; quote: string; code?: unknown } }).anchor)
}

/** Closes whatever is open and puts the pointer where nothing is. */
async function rest(page: Page): Promise<void> {
  await page.keyboard.press('Escape')
  await expect(card(page)).toHaveCount(0)
  await page.mouse.move(2, 300)
}

const frames = (page: Page) => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))

test('rendered_toggle_shows_the_marked_document', async ({ page }) => {
  const problems = await watchForScript(page)
  await publishDiff('one', GUIDE + CODE)
  await pair(page, svc, '/pages/one')
  await expect(files(page)).toHaveCount(2)
  // Only the Markdown file has it.
  await expect(page.getByRole('button', { name: 'Rendered', exact: true })).toHaveCount(1)
  await expect(button(page, 'Rendered')).toHaveAttribute('aria-pressed', 'false')
  await button(page, 'Rendered').click()
  await expect(button(page, 'Rendered')).toHaveAttribute('aria-pressed', 'true')
  const doc = rendered(page)
  await expect(doc.getByRole('heading', { name: 'Sign In' })).toBeVisible()
  await expect(doc.locator('p del')).toHaveText('30')
  await expect(doc.locator('p ins')).toHaveText('14')
  await expect(doc.locator('p strong')).toHaveCount(1)
  await expect(doc.locator('li.rendered-new')).toHaveText('Remove a browser.')
  await expect(doc.locator('td del')).toHaveText('5')
  await expect(files(page).first().locator('.diff-row').first()).toBeHidden()
  await expect(files(page).nth(1).locator('.diff-row').first()).toBeVisible()
  await button(page, 'Rendered').click()
  await expect(doc).toHaveCount(0)
  await expect(files(page).first().locator('.diff-row').first()).toBeVisible()
  expect(await problems()).toEqual([])
})

test('rendered_split_shows_both_documents', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await publishDiff('two', GUIDE)
  await pair(page, svc, '/pages/two')
  await button(page, 'Rendered').click()
  await button(page, 'Split').click()
  const [old, now] = [rendered(page).locator('.rendered-cell-old'), rendered(page).locator('.rendered-cell-new')]
  const [was, is] = [old.filter({ hasText: 'Your session' }), now.filter({ hasText: 'Your session' })]
  await expect(was).toHaveText('Your session lasts 30 days, then it ends.')
  await expect(is).toHaveText('Your session lasts 14 days, then it ends.')
  const [left, right] = [await was.boundingBox(), await is.boundingBox()]
  expect(left!.x + left!.width).toBeLessThanOrEqual(right!.x)
  expect(Math.abs(left!.y - right!.y)).toBeLessThan(1)
  // Each side's edge has its own colour, and so has a changed block's in one column.
  const edge = (of: Locator) => of.locator('.rendered-edited').first().evaluate((el) => /^\S+\([^)]*\)/.exec(getComputedStyle(el).boxShadow)?.[0])
  const edges = [await edge(was), await edge(is)]
  await button(page, 'Split').click()
  edges.push(await edge(rendered(page)))
  expect(new Set(edges).size, edges.join()).toBe(3)
  await button(page, 'Split').click()
  // An unchanged block is on both sides, and read once.
  const headings = rendered(page).getByRole('heading', { name: 'Sign In' })
  expect(await headings.evaluateAll((all) => all.map((el) => el.closest('[inert]') !== null))).toEqual([true, false])
})

test('rendered_split_keeps_unchanged_parts_level', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  const body = [' - First words here.', ' ', '   One kept.', ' ', '   Two kept.', ' ', '-  Old last words.', '+  New last words.']
  await publishDiff('level', ['--- a/a.md', '+++ b/a.md', '@@ -1,7 +1,7 @@', ...body, ''].join('\n'))
  await pair(page, svc, '/pages/level')
  await button(page, 'Rendered').click()
  await button(page, 'Split').click()
  const top = async (text: string) => (await rendered(page).locator('p').filter({ hasText: text }).boundingBox())!.y
  expect(Math.abs((await top('Old last')) - (await top('New last')))).toBeLessThan(1)
})

for (const split of [false, true]) {
  test(`comment_in_rendered_lands_on_the_patch${split ? '_split' : ''}`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 900 })
    await publishDiff('land', GUIDE)
    await pair(page, svc, '/pages/land')
    await button(page, 'Rendered').click()
    if (split) await button(page, 'Split').click()
    const doc = rendered(page)
    const at = (quote: string, line: string) => {
      const start = GUIDE.indexOf(line) + line.indexOf(quote)
      return { start, end: start + quote.length, quote }
    }
    const file = 'docs/guide.md'
    const wanted = []
    // Words, across the bold.
    await select(page, split ? doc.locator('.rendered-cell-new').filter({ hasText: 'Your' }) : doc.locator('p').filter({ hasText: 'Your' }), 'lasts', 'days')
    expect(await send(page, 'On words')).toBe('lasts **14 days')
    wanted.push({ ...at('lasts **14 days', '+Your session lasts **14 days'), code: { file, side: 'new', line: 3 } })
    await rest(page)
    // A removed word.
    await select(page, doc, '30')
    expect(await send(page, 'On a removed word')).toBe('30')
    wanted.push({ ...at('30', '-Your session lasts **30'), code: { file, side: 'old', line: 3 } })
    await rest(page)
    // A table's cell.
    await select(page, doc, '10')
    expect(await send(page, 'On a cell')).toBe('10')
    wanted.push({ ...at('10', '+| Browsers | 10'), code: { file, side: 'new', line: 10 } })
    await rest(page)
    // A line of code.
    await select(page, doc, 'pnpm test')
    expect(await send(page, 'On code')).toBe('pnpm test')
    wanted.push({ ...at('pnpm test', '+pnpm test'), code: { file, side: 'new', line: 13 } })
    await rest(page)
    expect(await anchors()).toMatchObject(wanted)
    // Each is drawn where it was selected, without the other version's word.
    const words = split ? ['lasts 14 days'] : ['lasts ', '14 days']
    const shown = (await highlighted(page)).map(([text, where]) => `${where} ${text}`).sort()
    expect(shown).toEqual([...words, '30', '10', 'pnpm test'].map((text) => `rendered ${text}`).sort())
  })
}

test('cancel_in_rendered_keeps_the_selection', async ({ page }) => {
  await publishDiff('cancel', GUIDE)
  await pair(page, svc, '/pages/cancel')
  await button(page, 'Rendered').click()
  await select(page, rendered(page).locator('p').filter({ hasText: 'Your' }), 'days', 'then')
  const placed = await commentControl(page).boundingBox()
  // Pressed from the keyboard, which is when Cancel goes back to it.
  await comment(page).press('Enter')
  await expect(page.getByRole('form', { name: /^Comment on / }).getByRole('textbox', { name: 'Comment' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(comment(page)).toBeFocused()
  expect(await page.evaluate(() => document.getSelection()?.toString())).toBe('days, then')
  expect(await commentControl(page).boundingBox()).toEqual(placed)
  await expect(rendered(page)).toBeVisible()
})

test('cancel_keeps_a_selection_from_another_block', async ({ page }) => {
  await publishDiff('across', GUIDE)
  await pair(page, svc, '/pages/across')
  await button(page, 'Rendered').click()
  // Its quote takes in the whole removed line, whose last words weren't selected.
  await select(page, rendered(page), 'Sign In', 'session')
  const picked = await page.evaluate(() => document.getSelection()!.toString())
  const end = (await rendered(page).locator('p').filter({ hasText: 'Your' }).boundingBox())!.x + 120
  const placed = (await commentControl(page).boundingBox())!
  expect(Math.abs(placed.x - end)).toBeLessThan(60)
  await comment(page).press('Enter')
  await expect(page.getByRole('form', { name: /^Comment on / }).getByRole('textbox', { name: 'Comment' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(comment(page)).toBeFocused()
  expect(await page.evaluate(() => document.getSelection()!.toString())).toBe(picked)
  expect(await commentControl(page).boundingBox()).toEqual(placed)
})

test('rendered_fits_a_narrow_window', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 })
  const names = Array.from({ length: 7 }, (_, i) => `Heading ${i}`)
  await publishDiff('narrow', patchOf('a.md', [` | ${names.join(' | ')} |`, ` |${'---|'.repeat(7)}`, `-| ${names.join(' | ')} |`, `+| ${names.join(' words | ')} |`, ' ', '----', ' ', '+***', ' ', ' End.']))
  await pair(page, svc, '/pages/narrow')
  await button(page, 'Rendered').click()
  await button(page, 'Split').click()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
  // Every table stays in its column, and the mark beside a rule is level with it.
  const fits = await rendered(page).locator('.rendered-cell').evaluateAll((all) => all.every((el) => [...el.children].every((c) => c.getBoundingClientRect().right <= el.getBoundingClientRect().right + 1)))
  expect(fits).toBe(true)
  const heights = await rendered(page).locator(':is(.rendered-new, .rendered-old):has(> hr)').evaluateAll((all) => all.map((el) => el.getBoundingClientRect().height))
  expect(heights).toHaveLength(2)
  for (const height of heights) expect(height).toBeGreaterThan(18)
})

test('comment_shows_in_both_views', async ({ page }) => {
  await publishDiff('both', GUIDE)
  await pair(page, svc, '/pages/both')
  // Late colouring would replace the text under the drag.
  await expect(page.locator('.diff-view')).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  // Made on the diff's rows …
  await select(page, files(page).first().locator('.diff-row.diff-added').first(), 'session', 'lasts')
  await send(page, 'From the diff')
  await rest(page)
  await expect.poll(() => highlighted(page)).toEqual([['session lasts', 'rows']])
  // … it is on the same words in Rendered, with its marker,
  await button(page, 'Rendered').click()
  await expect.poll(() => highlighted(page)).toEqual([['session lasts', 'rendered']])
  const marker = page.locator('.comment-layer .comment-marker')
  const words = (await rendered(page).locator('p').filter({ hasText: 'Your' }).boundingBox())!
  await expect.poll(async () => Math.abs((await marker.boundingBox())!.y - words.y)).toBeLessThan(24)
  // … opens from them,
  await rendered(page).locator('p').filter({ hasText: 'Your' }).getByText('session lasts').click({ position: { x: 60, y: 8 } })
  await expect(card(page)).toHaveAccessibleName('Thread: session lasts')
  await rest(page)
  // … and opening it from the list keeps Rendered.
  await rows(page).getByRole('button', { name: /^Show/ }).click()
  await expect(card(page)).toHaveAccessibleName('Thread: session lasts')
  expect(await highlighted(page, 'ao-comment-pinned')).toEqual([['session lasts', 'rendered']])
  await expect(rendered(page)).toBeVisible()
  // Back in the diff, from the keyboard since a click would close it, the open thread is on the rows again.
  await button(page, 'Rendered').press('Enter')
  await expect.poll(() => highlighted(page, 'ao-comment-pinned')).toEqual([['session lasts', 'rows']])
})

test('opening_a_comment_without_words_returns_to_the_diff', async ({ page }) => {
  await publishDiff('bare', GUIDE)
  await pair(page, svc, '/pages/bare')
  await expect(page.locator('.diff-view')).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await select(page, files(page).first().locator('.diff-row').filter({ hasText: '|---|---|' }), '|---|---|')
  await send(page, 'On the rule')
  await rest(page)
  await button(page, 'Rendered').click()
  await expect.poll(() => highlighted(page)).toEqual([])
  await expect(rows(page)).toHaveCount(1)
  await rows(page).getByRole('button', { name: /^Show/ }).click()
  await expect(card(page)).toHaveAccessibleName('Thread: |---|---|')
  await expect(rendered(page)).toHaveCount(0)
  await expect(button(page, 'Rendered')).toHaveAttribute('aria-pressed', 'false')
  await expect.poll(() => highlighted(page)).toEqual([['|---|---|', 'rows']])
})

/** A long file: its rows fold after 20 lines, and Rendered shows them all. */
const LONG = patchOf('docs/long.md', Array.from({ length: 30 }, (_, i) => [`+Paragraph ${i + 1} of many.`, '+']).flat())

test('leaving_rendered_opens_the_fold_of_a_comment', async ({ page }) => {
  await publishDiff('fold', LONG)
  await pair(page, svc, '/pages/fold')
  const row = files(page).first().locator('.diff-row').filter({ hasText: 'Paragraph 28 of' })
  await button(page, 'Rendered').click()
  await select(page, rendered(page).locator('p').filter({ hasText: 'Paragraph 28' }), 'Paragraph 28')
  await send(page, 'Past the fold')
  await rest(page)
  await button(page, 'Rendered').click()
  await expect(row).toBeVisible()
  await expect.poll(() => highlighted(page)).toEqual([['Paragraph 28', 'rows']])
  // Folded by hand, it stays so …
  const fold = files(page).first().getByRole('button', { name: /^Show first/ })
  await fold.click()
  await expect(row).toBeHidden()
  await frames(page)
  await expect(row).toBeHidden()
  // … until the comment was seen in Rendered again.
  await button(page, 'Rendered').click()
  await expect.poll(() => highlighted(page)).toEqual([['Paragraph 28', 'rendered']])
  await button(page, 'Rendered').click()
  await expect(row).toBeVisible()
})

test('switching_views_opens_the_fold_of_a_comment_on_code', async ({ page }) => {
  await publishDiff('code-fold', patchOf('docs/code.md', ['+```js', ...Array.from({ length: 40 }, (_, i) => `+const v${i} = ${i}`), '+```', ' ', '-Old end.', '+New end.']))
  await pair(page, svc, '/pages/code-fold')
  await button(page, 'Rendered').click()
  const row = rendered(page).locator('.code-row').filter({ hasText: 'const v30' })
  await rendered(page).getByRole('button', { name: /^Show all/i }).click()
  await expect(rendered(page).locator('.code-token').first()).toBeAttached({ timeout: 15_000 })
  await select(page, row, 'v30')
  await send(page, 'Past the fold')
  await rest(page)
  const marker = page.locator('.comment-layer .comment-marker')
  // Each switch draws the code anew, folded.
  for (const press of ['Split', 'Split', 'Rendered', 'Rendered']) {
    await button(page, press).click()
    if (press === 'Rendered' && (await button(page, 'Rendered').getAttribute('aria-pressed')) === 'false') continue
    await expect(row, press).toBeVisible()
    await expect(marker, press).toHaveCount(1)
  }
  // Folded by hand, it stays so.
  await rendered(page).getByRole('button', { name: /^Show first/ }).click()
  await frames(page)
  await expect(row).toBeHidden()
})

test('switching_views_closes_the_comment_control', async ({ page }) => {
  await publishDiff('control', GUIDE)
  await pair(page, svc, '/pages/control')
  const words = () => rendered(page).locator('p').filter({ hasText: 'then it ends' }).last()
  for (const press of ['Split', 'Rendered']) {
    if ((await button(page, 'Rendered').getAttribute('aria-pressed')) === 'false') await button(page, 'Rendered').click()
    await select(page, words(), 'ends')
    await expect(commentControl(page)).toBeVisible()
    await button(page, press).click()
    await expect(commentControl(page), press).toHaveCount(0)
  }
  // Nor does it stay for a line that Rendered has no words for.
  await expect(page.locator('.diff-view')).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await select(page, files(page).first().locator('.diff-row').filter({ hasText: '|---|---|' }), '|---|---|')
  await expect(commentControl(page)).toBeVisible()
  await button(page, 'Rendered').click()
  await expect(commentControl(page)).toHaveCount(0)
})

test('new_version_keeps_rendered_on', async ({ page }) => {
  await publishDiff('next', GUIDE)
  await pair(page, svc, '/pages/next')
  await expect(page.locator('.diff-view')).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  // A comment that Rendered can't show, and one that it can.
  await select(page, files(page).first().locator('.diff-row').filter({ hasText: '|---|---|' }), '|---|---|')
  await send(page, 'On the rule')
  await rest(page)
  await button(page, 'Rendered').click()
  await select(page, rendered(page), '14')
  await send(page, 'Why 14')
  await rest(page)
  await publishDiff('next', GUIDE, 'Written again.')
  await expect(page.getByText('Written again.')).toBeVisible()
  await expect.poll(() => highlighted(page)).toEqual([['14', 'rendered']])
  await frames(page)
  await expect(button(page, 'Rendered')).toHaveAttribute('aria-pressed', 'true')
  await expect(rendered(page)).toBeVisible()
})

test('rendered_works_in_a_report', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'rep', 'report', 'A Report', { format: 'markdown', body: `Intro words.\n\n\`\`\`\`diff\n${GUIDE}\`\`\`\`\n\nLast words.\n` })
  await pair(page, svc, '/pages/rep')
  await expect(page.locator('.report-host .diff-view')).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await button(page, 'Rendered').click()
  // The heading looks like one: the styles reach the report's shadow root.
  const heading = rendered(page).getByRole('heading', { name: 'Sign In' })
  expect(Number.parseFloat(await heading.evaluate((el) => getComputedStyle(el).fontSize))).toBeGreaterThan(16)
  await select(page, rendered(page), 'Browsers')
  expect(await send(page, 'On a report')).toBe('Browsers')
  await rest(page)
  const [anchor] = await anchors()
  expect(anchor!.quote).toBe('Browsers')
  await expect.poll(() => highlighted(page)).toEqual([['Browsers', 'rendered']])
  await button(page, 'Rendered').click()
  await expect.poll(() => highlighted(page)).toEqual([['Browsers', 'rows']])
  await page.reload()
  await expect.poll(() => highlighted(page), { timeout: 15_000 }).toEqual([['Browsers', 'rows']])
  expect(await problems()).toEqual([])
})

test('selecting_from_outside_into_rendered', async ({ page }) => {
  await publishDiff('across', GUIDE)
  await pair(page, svc, '/pages/across')
  await button(page, 'Rendered').click()
  // From the paragraph above: cut to the text it starts in, as any selection over two texts is.
  await page.evaluate(() => {
    const intro = [...document.querySelectorAll('.md p')].find((p) => p.textContent === 'Before the diff.')?.firstChild
    const end = document.querySelector('.diff-rendered p ins')?.querySelector('span')?.firstChild
    if (!intro || !end) throw new Error('no text')
    document.getSelection()?.setBaseAndExtent(intro, 7, end, 2)
  })
  await finishSelection(page)
  expect(await send(page, 'Across')).toBe('the diff.')
  // A triple-click on a paragraph takes its line of the patch.
  await rest(page)
  await rendered(page).locator('p').filter({ hasText: 'Your' }).click({ clickCount: 3, position: { x: 20, y: 10 } })
  expect(await send(page, 'Whole')).toBe('Your session lasts **14 days**, then it ends.')
})
