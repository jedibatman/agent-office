import { type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, pair, publish, startService, stopService } from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** Records dialogs, console errors, page errors and CSP violations from now on. */
async function watchForScript(page: Page): Promise<() => Promise<string[]>> {
  await page.addInitScript(() => {
    const seen: string[] = []
    ;(window as unknown as { __aoViolations: string[] }).__aoViolations = seen
    document.addEventListener('securitypolicyviolation', (e) => seen.push(`${e.violatedDirective} ${e.blockedURI}`))
  })
  const problems: string[] = []
  page.on('dialog', (d) => {
    problems.push(`dialog: ${d.message()}`)
    void d.dismiss()
  })
  page.on('console', (m) => {
    if (m.type() === 'error') problems.push(`console: ${m.text()}`)
  })
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`))
  return async () => {
    const violations = await page.evaluate(() => (window as unknown as { __aoViolations: string[] }).__aoViolations)
    return [...problems, ...violations.map((v) => `csp: ${v}`)]
  }
}

/** The report's host element; CSS locators reach into its open shadow root. */
const report = (page: Page) => page.locator('.report-host')

/** The text of the report's shadow root, as its text nodes hold it. */
function shadowText(page: Page): Promise<string> {
  return page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    let text = ''
    for (let node = walker.nextNode(); node; node = walker.nextNode()) text += node.nodeValue ?? ''
    return text
  })
}

interface Taken {
  page: string
  version: number
  kind: string
  data: { text?: string }
  anchor: { start: number; end: number; quote: string } | null
  by_person: boolean
}

async function take(): Promise<Taken[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((l) => l.trim() !== '')
    .map((l) => JSON.parse(l) as Taken)
}

const HOSTILE = [
  '<p id="first">Hostile report body.</p>',
  '<script>window.__pwned = "script"</script>',
  '<img src="x" onerror="window.__pwned = \'img\'; alert(1)" alt="chart">',
  '<a href="javascript:window.__pwned=\'link\';alert(2)">js link</a>',
  '<svg onload="window.__pwned = \'svg\'"><circle r="5"></circle></svg>',
  '<math><mi>x</mi></math>',
  '<form action="/api/pair" method="post"><input name="code"><button>Pair</button></form>',
  '<iframe src="https://example.com/"></iframe>',
  '<iframe srcdoc="<script>parent.__pwned = \'srcdoc\'</script>"></iframe>',
  '<style>body { display: none }</style>',
  '<link rel="stylesheet" href="https://example.com/x.css">',
  '<meta http-equiv="refresh" content="0;url=https://example.com/">',
  '<base href="https://example.com/">',
  '<object data="https://example.com/x"></object><embed src="https://example.com/x">',
  '<details open ontoggle="window.__pwned = \'toggle\'"><summary>More</summary>Hidden</details>',
  '<p style="color: red" class="tag" onclick="window.__pwned = \'click\'">Click me</p>',
  '<a href="/api/pair">relative link</a>',
  '<a href="https://example.com/ok">external link</a>',
].join('\n')

/** Chrome's console line for the report's <base>, blocked by `base-uri 'none'` inside DOMPurify's inert parse document. */
const BLOCKED_BASE =
  /^console: Setting the document's base URI to '[^']*' violates the following Content Security Policy directive: "base-uri 'none'"\. The action has been blocked\.$/
/** The page's `securitypolicyviolation` event for that same block (recorded as `csp: <directive> <blocked URI>`). */
const BASE_VIOLATION = /^csp: base-uri( |$)/

/**
 * DOMPurify's inert parse document inherits the page's CSP, so a report's
 * <base> is blocked there by `base-uri 'none'`: Chrome logs it and fires a
 * base-uri violation on the page (at most twice each: set, then removed).
 * Those alone are allowed; any other problem fails.
 */
function onlyBlockedBase(found: string[]): void {
  expect(found.filter((p) => BLOCKED_BASE.test(p)).length).toBeLessThanOrEqual(2)
  expect(found.filter((p) => BASE_VIOLATION.test(p)).length).toBeLessThanOrEqual(2)
  expect(found.filter((p) => !BLOCKED_BASE.test(p) && !BASE_VIOLATION.test(p))).toEqual([])
}

const BANNED = 'script, img, svg, math, form, input, button, iframe, style, link, meta, base, object, embed'

test('report_with_script_onerror_and_javascript_link_runs_nothing', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'hostile', 'report', 'Hostile Report', { format: 'html', body: HOSTILE })
  await publish(svc, 'hostile-md', 'report', 'Hostile Markdown', {
    format: 'markdown',
    body: `# Heading\n\n<script>window.__pwned = "md"</script>\n\n<img src=x onerror="window.__pwned='md-img'" alt="md chart">\n\n[js](javascript:window.__pwned='md-link') and [rel](/api/pair)\n`,
  })
  await pair(page, svc, '/pages/hostile')

  await expect(report(page).getByText('Hostile report body.')).toBeVisible()
  // The image is its alt text; the handlers and the banned elements are gone.
  await expect(report(page)).toContainText('chart')
  expect(await report(page).locator(BANNED).count()).toBe(0)
  expect(await report(page).locator('[onclick], [onerror], [onload], [ontoggle], [style], [class], [id], [open]').count()).toBe(0)
  // Only the external link keeps its href, opening apart from this tab.
  const linked = report(page).locator('a[href]')
  await expect(linked).toHaveCount(1)
  await expect(linked).toHaveAttribute('href', 'https://example.com/ok')
  await expect(linked).toHaveAttribute('target', '_blank')
  await expect(linked).toHaveAttribute('rel', 'noopener noreferrer')
  await expect(report(page).locator('a', { hasText: 'relative link' })).not.toHaveAttribute('href')
  await expect(report(page).locator('a', { hasText: 'js link' })).not.toHaveAttribute('href')

  // Clicking what used to carry script does nothing.
  await report(page).getByText('js link').click()
  await report(page).getByText('Click me').click()
  await report(page).getByText('More').click()
  await expect(page).toHaveURL(`${svc.origin}/pages/hostile`)
  expect(await page.evaluate(() => document.baseURI)).toBe(`${svc.origin}/pages/hostile`)
  // The report is in a shadow root: none of it is in the page's own tree.
  expect(await page.evaluate(() => document.getElementById('first'))).toBeNull()
  expect(await page.evaluate(() => document.querySelector('.report-host')?.shadowRoot?.mode)).toBe('open')

  // On the hostile page itself (violation events are per document): no canary,
  // an unchanged base URL, and nothing but the blocked <base>.
  expect(await page.evaluate(() => (window as unknown as { __pwned?: unknown }).__pwned)).toBeUndefined()
  onlyBlockedBase(await problems())

  // The same through Markdown with raw HTML.
  await page.goto(`${svc.origin}/pages/hostile-md`)
  await expect(report(page).getByRole('heading', { name: 'Heading' })).toBeVisible()
  await expect(report(page)).toContainText('md chart')
  expect(await report(page).locator(BANNED).count()).toBe(0)
  await expect(report(page).locator('a[href]')).toHaveCount(0)

  expect(await page.evaluate(() => (window as unknown as { __pwned?: unknown }).__pwned)).toBeUndefined()
  // Nothing changed this document's base URL either.
  expect(await page.evaluate(() => document.baseURI)).toBe(`${svc.origin}/pages/hostile-md`)
  onlyBlockedBase(await problems())
})

test('markdown_report_renders_table_in_shadow_root', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'table', 'report', 'Table Report', {
    format: 'markdown',
    summary: 'What the run found.',
    body: [
      '## Results',
      '',
      '| Check | Outcome |',
      '|:------|--------:|',
      '| Build | ~~fail~~ pass |',
      '| Tests | pass |',
      '',
      '- [x] done',
      '- plain item',
    ].join('\n'),
  }, { status: 'Waiting for comments.' })
  await pair(page, svc, '/pages/table')

  // The header shows the report's summary and status; the body is in the shadow root.
  await expect(page.getByRole('heading', { level: 1, name: 'Table Report' })).toBeVisible()
  await expect(page.locator('main').getByText('What the run found.')).toBeVisible()
  await expect(page.locator('main').getByText('Waiting for comments.')).toBeVisible()
  const table = report(page).locator('table')
  await expect(table).toBeVisible()
  await expect(table.locator('th')).toHaveText(['Check', 'Outcome'])
  await expect(table.locator('tbody tr')).toHaveCount(2)
  await expect(table.locator('td del')).toHaveText('fail')
  await expect(report(page).getByRole('heading', { level: 2, name: 'Results' })).toBeVisible()
  // Task lists are off: the box is text.
  await expect(report(page).locator('li').first()).toHaveText('[x] done')
  // Inside the shadow root, and not in the page's own tree.
  expect(await page.evaluate(() => document.querySelector('.report-host')?.shadowRoot?.querySelectorAll('table td').length)).toBe(4)
  expect(await page.evaluate(() => document.querySelectorAll('table').length)).toBe(0)
  // Alignment is not a style attribute.
  expect(await report(page).locator('[style], [align]').count()).toBe(0)

  // A new version redraws the report.
  await publish(svc, 'table', 'report', 'Table Report', { format: 'markdown', body: '## Second Version\n\nNew text.' })
  await expect(report(page).getByRole('heading', { name: 'Second Version' })).toBeVisible()
  await expect(report(page).locator('table')).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('report_styles_do_not_leak_to_site', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'styled', 'report', 'Styled Report', {
    format: 'markdown',
    item: { name: 'Site link', url: 'https://example.com/item' },
    body: '## Inside Heading\n\nA [link](https://example.com/) inside.\n\n| A | B |\n|---|---|\n| 1 | 2 |\n',
  })
  await pair(page, svc, '/pages/styled')
  await expect(report(page).locator('table')).toBeVisible()

  const style = (selector: string, property: string) =>
    page.evaluate(
      ([sel, prop]) => {
        const root = document.querySelector('.report-host')?.shadowRoot
        const inside = root?.querySelector(sel)
        const outside = document.querySelector(`main ${sel}`)
        const read = (e: Element | null | undefined) => (e ? getComputedStyle(e).getPropertyValue(prop) : null)
        return { inside: read(inside), outside: read(outside) }
      },
      [selector, property] as const,
    )

  // The report's own stylesheet applies inside: table cells have borders, headings a rule.
  const cell = await style('td', 'border-top-style')
  expect(cell.inside).toBe('solid')
  const h2 = await style('h2', 'border-bottom-style')
  expect(h2.inside).toBe('solid')
  // ...and stops there: the site's own h2 ("Message the Agent") has no rule.
  expect(h2.outside).toBe('none')
  // The site's stylesheet doesn't reach in: site links are not underlined, report links are.
  const link = await style('a', 'text-decoration-line')
  expect(link.outside).toBe('none')
  expect(link.inside).toBe('underline')
  // No stylesheet element was added to the page for the report.
  expect(await page.evaluate(() => document.querySelectorAll('style').length)).toBe(0)
  expect(await problems()).toEqual([])
})

/** Drags the mouse over `text` in the report, from its first character to its last. */
async function selectInReport(page: Page, text: string): Promise<void> {
  const box = await page.evaluate((wanted) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const at = (node.nodeValue ?? '').indexOf(wanted)
      if (at < 0) continue
      const range = document.createRange()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      const rects = [...range.getClientRects()]
      const first = rects[0]
      const last = rects[rects.length - 1]
      if (!first || !last) break
      return { x1: first.left + 1, y1: first.top + first.height / 2, x2: last.right - 1, y2: last.top + last.height / 2 }
    }
    throw new Error(`text not found: ${wanted}`)
  }, text)
  await page.mouse.move(box.x1, box.y1)
  await page.mouse.down()
  await page.mouse.move(box.x2, box.y2, { steps: 8 })
  await page.mouse.up()
}

test('comment_on_selected_report_text', async ({ page }) => {
  const problems = await watchForScript(page)
  const sentence = 'The collector drops to 10% head sampling on lab-02 only.'
  const long = 'Long paragraph. '.repeat(40).trim()
  await publish(svc, 'review', 'report', 'Review Report', {
    format: 'markdown',
    body: `## Findings\n\nFirst note. ${sentence} Last note.\n\n${long}\n`,
  })
  await pair(page, svc, '/pages/review')
  await expect(report(page).getByText(sentence)).toBeVisible()
  const commentButton = page.getByRole('button', { name: 'Comment', exact: true })
  await expect(commentButton).toHaveCount(0)

  // A selection outside the report offers nothing.
  await page.getByRole('heading', { level: 1, name: 'Review Report' }).click({ clickCount: 3 })
  await expect(commentButton).toHaveCount(0)

  // Over 500 characters: the UI says so and offers no Comment.
  expect(long.length).toBeGreaterThan(500)
  await selectInReport(page, long)
  await expect(page.getByText('Comments can quote at most 500 characters.')).toBeVisible()
  await expect(commentButton).toHaveCount(0)

  // Select the sentence with the mouse, comment on it, send.
  await selectInReport(page, sentence)
  await expect(commentButton).toBeVisible()
  await commentButton.click()
  const form = page.getByRole('form', { name: 'Comment on the Report' })
  await expect(form).toContainText(sentence)
  await form.getByRole('textbox', { name: 'Comment' }).fill('Say which panels.')
  await form.getByRole('button', { name: 'Send Comment' }).click()
  await expect(form).toHaveCount(0)

  // The comment is listed with its quote, as text, and the sentence is highlighted.
  const row = page.getByRole('region', { name: 'Answers and Messages' }).getByRole('listitem').filter({ hasText: 'Comment' })
  await expect(row).toContainText('Say which panels.')
  await expect(row).toContainText(sentence)
  await expect
    .poll(() => page.evaluate(() => [...(CSS.highlights.get('ao-comment') ?? [])].map((r) => r.toString())))
    .toEqual([sentence])

  // The agent gets a person-made comment anchored on the sentence.
  const taken = await take()
  expect(taken).toHaveLength(1)
  const [comment] = taken
  expect(comment?.kind).toBe('comment')
  expect(comment?.by_person).toBe(true)
  expect(comment?.version).toBe(1)
  expect(comment?.data).toEqual({ text: 'Say which panels.' })
  expect(comment?.anchor?.quote).toBe(sentence)
  const expected = await shadowText(page)
  expect(expected.slice(comment?.anchor?.start, comment?.anchor?.end)).toBe(sentence)
  await expect(row).toContainText('Taken')

  expect(await problems()).toEqual([])

  // A refused comment shows its code until dismissed (the browser logs the refused request).
  await page.route('**/api/pages/review/answers', (route) =>
    route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' }),
  )
  await selectInReport(page, 'First note.')
  await commentButton.click()
  await form.getByRole('textbox', { name: 'Comment' }).fill('Refused one')
  await form.getByRole('button', { name: 'Send Comment' }).click()
  const outbox = page.locator('.comment-outbox li')
  await expect(outbox.filter({ hasText: 'Refused one' })).toContainText('Not sent (version_gone)')
  await outbox.getByRole('button', { name: 'Dismiss' }).click()
  await expect(outbox).toHaveCount(0)
  await page.unroute('**/api/pages/review/answers')

  // A comment on an older version is listed as such and not highlighted.
  await publish(svc, 'review', 'report', 'Review Report', { format: 'markdown', body: `## Findings\n\n${sentence}\n` })
  await expect(row).toContainText('on version 1')
  await expect.poll(() => page.evaluate(() => CSS.highlights.get('ao-comment')?.size ?? 0)).toBe(0)
  expect((await problems()).filter((p) => !p.includes('status of 409'))).toEqual([])
})
