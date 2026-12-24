import { type Locator, type Page, type Request, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  addAsset,
  cli,
  hook,
  pair,
  patchState,
  pin,
  pngBytes,
  publish,
  socket,
  startService,
  stopService,
  watchForScript,
} from './harness'

// Page cards in the list and the finder's preview pane (add-visual-identity D7–D9).

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  // The session's first hook records its folder: every row reads `alpha`.
  await hook(svc, SESSION, 'start')
})

test.afterEach(async () => {
  await stopService(svc)
})

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

const main = (page: Page) => page.getByRole('main')
const allSection = (page: Page) => main(page).getByRole('region', { name: 'All Pages' })
const title = (page: Page, name: string) => allSection(page).getByRole('link', { name, exact: true })
const row = (page: Page, name: string) =>
  allSection(page).locator('.row').filter({ has: page.getByRole('link', { name, exact: true }) })
const card = (page: Page, name: string) => page.getByRole('dialog', { name: `${name}: details`, exact: true })
const anyCard = (page: Page) => page.getByRole('dialog', { name: /: details$/ })
const frame = (c: Locator) => c.locator('.preview-frame')
const finder = (page: Page) => page.getByRole('dialog', { name: 'Find a page' })
const pane = (page: Page) => finder(page).getByRole('region', { name: 'Preview' })
/** A point in the top bar, outside every list and card. */
const away = (page: Page) => page.mouse.move(5, 5)

let made = 0

/** An agent-made message on `id`, sent over the socket: Held until taken. */
async function agentMessage(id: string, version: number, text: string): Promise<void> {
  const reply = await socket(svc, 'POST', '/answers', {
    page: id,
    version,
    kind: 'message',
    client_id: `e2e-preview-${Date.now()}-${made++}`,
    data: { text },
  })
  expect(reply.status).toBeLessThan(300)
}

/** Whether two boxes overlap. */
function overlaps(a: { x: number; y: number; width: number; height: number }, b: typeof a): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/** Where `el` is once its own animation, such as a card's opening, is over. */
async function box(el: Locator): Promise<{ x: number; y: number; width: number; height: number }> {
  await el.evaluate((e) => Promise.allSettled(e.getAnimations().map((a) => a.finished)).then(() => undefined))
  const b = await el.boundingBox()
  if (!b) throw new Error(`no box for ${String(el)}`)
  return b
}

/** Every request the page sends from now on. */
function watchRequests(page: Page): Request[] {
  const sent: Request[] = []
  page.on('request', (r) => sent.push(r))
  return sent
}

const previewReads = (sent: Request[]) =>
  sent.filter((r) => r.method() === 'POST' && new URL(r.url()).pathname === '/api/page-previews')
const pageReads = (sent: Request[]) =>
  sent.filter((r) => r.method() === 'GET' && /^\/api\/pages\/[^/]+$/.test(new URL(r.url()).pathname))

test('card_opens_after_rest_on_row_and_closes_on_leave', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await publish(svc, 'other', 'checks', 'Other Page')
  await pair(page, svc)
  await expect(title(page, 'Other Page')).toBeVisible()

  // Resting on a row's Pin or Delete opens nothing.
  await row(page, 'Other Page').locator('.row-pin').hover()
  await page.waitForTimeout(800)
  await row(page, 'Other Page').locator('.row-delete').hover()
  await page.waitForTimeout(800)
  await expect(anyCard(page)).toHaveCount(0)

  // Resting on the row opens its card, after the delay and not before.
  await row(page, 'Pick a Database').locator('.row-age').hover()
  await page.waitForTimeout(250)
  await expect(anyCard(page)).toHaveCount(0)
  const c = card(page, 'Pick a Database')
  await expect(c).toBeVisible()
  expect(await c.evaluate((el) => el.matches(':popover-open'))).toBe(true)
  // It never covers the row it describes.
  expect(overlaps(await box(c), await box(row(page, 'Pick a Database')))).toBe(false)

  // The pointer can move onto the card: it stays.
  const at = await box(c)
  await page.mouse.move(at.x + at.width / 2, at.y + 20, { steps: 4 })
  await page.waitForTimeout(500)
  await expect(c).toBeVisible()

  // Resting on another row moves the card there: one at a time.
  await row(page, 'Other Page').locator('.row-age').hover()
  await expect(card(page, 'Other Page')).toBeVisible()
  await expect(anyCard(page)).toHaveCount(1)

  // Leaving the row and the card closes it, after a short grace.
  await away(page)
  await page.waitForTimeout(80)
  await expect(card(page, 'Other Page')).toBeVisible()
  await expect(anyCard(page)).toHaveCount(0)
})

test('card_opens_on_title_focus_and_escape_returns_focus', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  const link = title(page, 'Pick a Database')
  await expect(link).toBeVisible()
  await away(page)

  await link.focus()
  const c = card(page, 'Pick a Database')
  await expect(c).toBeVisible()
  // The title names its card for assistive technology while it shows.
  const cardId = await c.getAttribute('id')
  expect(cardId).toBeTruthy()
  await expect(link).toHaveAttribute('aria-details', cardId ?? '')
  await page.keyboard.press('Escape')
  await expect(c).toHaveCount(0)
  await expect(link).toBeFocused()
  await expect(link).not.toHaveAttribute('aria-details')

  // The finder putting focus back on the title, as it closes, opens no card.
  await link.blur()
  await link.focus()
  await page.keyboard.press('Control+K')
  await expect(finder(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(finder(page)).toBeHidden()
  await expect(link).toBeFocused()
  await page.waitForTimeout(800)
  await expect(anyCard(page)).toHaveCount(0)

  // From inside a card (its close button), Escape puts focus back on the title, and the card stays shut.
  await row(page, 'Pick a Database').locator('.row-type').click()
  await expect(c).toBeVisible()
  await c.getByRole('button', { name: 'Close' }).focus()
  await page.keyboard.press('Escape')
  await expect(c).toHaveCount(0)
  await expect(link).toBeFocused()
  await page.waitForTimeout(800)
  await expect(anyCard(page)).toHaveCount(0)

  // Focus leaving the row and the card closes it.
  await link.blur()
  await link.focus()
  await expect(c).toBeVisible()
  await page.keyboard.press('Shift+Tab')
  await expect(link).not.toBeFocused()
  await expect(c).toHaveCount(0)
})

test('click_on_type_icon_pins_card_until_closed', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 420 })
  for (let i = 1; i <= 8; i++) await publish(svc, `p${i}`, 'checks', `Page ${i}`)
  await pair(page, svc)
  const name = 'Page 8'
  await expect(title(page, name)).toBeVisible()
  const c = card(page, name)

  // A click on the type icon opens it at once, and it stays after the pointer leaves.
  await row(page, name).locator('.row-type').click()
  await expect(c).toBeVisible({ timeout: 300 })
  await away(page)
  await page.waitForTimeout(700)
  await expect(c).toBeVisible()
  // Its close button closes it.
  await c.getByRole('button', { name: 'Close' }).click()
  await expect(c).toHaveCount(0)

  // The state cell does the same; Escape closes it.
  await row(page, name).locator('.row-state').click()
  await expect(c).toBeVisible({ timeout: 300 })
  await page.keyboard.press('Escape')
  await expect(c).toHaveCount(0)

  // The agent cell too; a click outside closes it.
  await row(page, name).locator('.row-agent').click()
  await expect(c).toBeVisible({ timeout: 300 })
  await main(page).getByRole('heading', { name: 'All Pages' }).click()
  await expect(c).toHaveCount(0)

  // The list scrolling closes it.
  await row(page, name).locator('.row-type').click()
  await expect(c).toBeVisible({ timeout: 300 })
  await page.evaluate(() => window.scrollBy(0, 120))
  await expect(c).toHaveCount(0)
})

test('card_shows_state_owner_agent_and_undelivered', async ({ page }) => {
  const version = await publish(svc, 'ask', 'options', 'Pick a Database', OPTIONS)
  await hook(svc, SESSION, 'prompt')
  await agentMessage('ask', version, 'First')
  await agentMessage('ask', version, 'Second')
  await pair(page, svc)
  await pin(page, 'ask', true)
  await expect(row(page, 'Pick a Database').getByRole('button', { name: 'Pin Pick a Database' })).toHaveAttribute(
    'aria-pressed',
    'true',
  )

  await row(page, 'Pick a Database').locator('.row-age').hover()
  const c = card(page, 'Pick a Database')
  await expect(c).toBeVisible()
  await expect(c.locator('.card-type')).toHaveText('Options')
  await expect(c.locator('.card-title')).toHaveText('Pick a Database')
  await expect(c.locator('.card-facts')).toContainText('Waiting')
  await expect(c.locator('.card-facts')).toContainText('alpha')
  await expect(c.locator('.card-facts')).toContainText('Working · last hook just now')
  await expect(c.locator('.card-facts')).toContainText('2 answers not yet delivered')
  await expect(c.locator('.card-facts')).toContainText('Pinned')
  await expect(c.locator('.card-facts')).toContainText('just now')
})

test('card_preview_draws_the_page_inert_and_hidden', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  await row(page, 'Pick a Database').locator('.row-age').hover()
  const c = card(page, 'Pick a Database')
  await expect(c).toBeVisible()
  const f = frame(c)
  await expect(f).toContainText('Database')
  await expect(f).toContainText('Postgres')
  await expect(f).toHaveAttribute('inert', '')
  await expect(f).toHaveAttribute('aria-hidden', 'true')
  // Drawn at half size by the page's own components, its controls disabled.
  expect(await f.locator('.preview-canvas').evaluate((el) => getComputedStyle(el).transform)).toBe('matrix(0.5, 0, 0, 0.5, 0, 0)')
  await expect(f.locator('.card.question')).toHaveCount(1)
  await expect(f.locator('input[type="radio"]').first()).toBeDisabled()
  // Nothing in it takes focus, by script or by Tab.
  const focusable = await f.evaluate((el) =>
    [...el.querySelectorAll<HTMLElement>('*')].filter((e) => {
      e.focus()
      return document.activeElement === e
    }).length,
  )
  expect(focusable).toBe(0)
  // Tab from the title goes past the card to the row's Pin.
  await title(page, 'Pick a Database').focus()
  await page.keyboard.press('Tab')
  await expect(row(page, 'Pick a Database').getByRole('button', { name: 'Pin Pick a Database' })).toBeFocused()
  await expect(c).toBeVisible()
  // Nothing in it is read out: the card's text carries the meaning.
  await expect(c.getByRole('radio')).toHaveCount(0)
})

test('card_follows_live_change_without_moving_focus', async ({ page }) => {
  const version = await publish(svc, 'live', 'checks', 'Live Page')
  await pair(page, svc)
  const link = title(page, 'Live Page')
  await expect(link).toBeVisible()
  await away(page)
  await link.focus()
  const c = card(page, 'Live Page')
  await expect(c).toBeVisible()
  await expect(frame(c).locator('.preview-canvas')).toBeVisible()
  const before = await box(c)

  await agentMessage('live', version, 'One')
  await expect(c.locator('.card-facts')).toContainText('1 answer not yet delivered')
  await agentMessage('live', version, 'Two')
  await expect(c.locator('.card-facts')).toContainText('2 answers not yet delivered')
  await hook(svc, SESSION, 'prompt')
  await expect(c.locator('.card-facts')).toContainText('Working')

  await expect(link).toBeFocused()
  const after = await box(c)
  expect([after.x, after.y]).toEqual([before.x, before.y])
  await expect(page).toHaveURL(`${svc.origin}/`)
})

test('card_says_deleted_when_page_goes', async ({ page }) => {
  await publish(svc, 'doomed', 'checks', 'Doomed Page')
  await publish(svc, 'other', 'checks', 'Other Page')
  await pair(page, svc)
  const link = title(page, 'Doomed Page')
  await expect(link).toBeVisible()
  await away(page)
  await link.focus()
  const c = card(page, 'Doomed Page')
  await expect(c).toBeVisible()
  await expect(frame(c).locator('.preview-canvas')).toBeVisible()

  expect((await cli(svc, 'delete', 'doomed', '--session', SESSION)).code).toBe(0)
  await expect(c).toContainText('This page was deleted')
  expect(await page.evaluate(() => (document.activeElement as HTMLElement | null)?.textContent)).toBe('Doomed Page')
  await expect(page).toHaveURL(`${svc.origin}/`)

  // Focus leaving closes it.
  await main(page).getByRole('searchbox', { name: 'Search pages' }).focus()
  await expect(anyCard(page)).toHaveCount(0)
})

test('finder_shows_preview_of_highlight', async ({ page }) => {
  for (let i = 1; i <= 12; i++) await publish(svc, `p${i}`, 'checks', `Page ${String(i).padStart(2, '0')}`)
  await pair(page, svc, '/settings')
  await expect(page.locator('nav.nav')).toContainText('Waiting on You (0)')
  const sent = watchRequests(page)

  await page.keyboard.press('Control+K')
  await expect(finder(page)).toBeVisible()
  // As wide as the design says, with the pane beside the results.
  expect(Math.round((await box(finder(page))).width)).toBe(1024)
  await expect(pane(page)).toHaveAttribute('aria-live', 'off')
  await expect(pane(page).locator('.card-title')).toHaveText('Page 12')
  await expect(frame(pane(page)).locator('.preview-canvas')).toBeVisible()
  expect(previewReads(sent)).toHaveLength(1)

  // Held down across ten rows, it reads only where it rests.
  for (let i = 0; i < 10; i++) await page.keyboard.press('ArrowDown')
  await expect(finder(page).getByRole('option', { selected: true }).locator('.finder-title')).toHaveText('Page 02')
  await expect(pane(page).locator('.card-title')).toHaveText('Page 02')
  await expect(frame(pane(page)).locator('.preview-canvas')).toBeVisible()
  await page.waitForTimeout(300)
  expect(previewReads(sent).length).toBeLessThanOrEqual(2)
  // The combobox still points at the highlighted option.
  await expect(finder(page).getByRole('combobox', { name: 'Find a page' })).toBeFocused()

  // On a narrow window the pane is hidden.
  await page.setViewportSize({ width: 800, height: 720 })
  await expect(pane(page)).toBeHidden()
})

test('no_duplicate_ids_with_preview_over_page', async ({ page }) => {
  await publish(svc, 'first', 'options', 'First Question', OPTIONS)
  await publish(svc, 'second', 'options', 'Second Question', OPTIONS)
  await pair(page, svc, '/pages/first')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('First Question')
  await expect(page.locator('#page-note')).toHaveCount(1)

  await page.keyboard.press('Control+K')
  await page.keyboard.type('Second')
  await expect(pane(page).locator('.card-title')).toHaveText('Second Question')
  await expect(frame(pane(page))).toContainText('Postgres')
  const dupes = await page.evaluate(() => {
    const seen = new Map<string, number>()
    for (const el of Array.from(document.querySelectorAll('[id]'))) seen.set(el.id, (seen.get(el.id) ?? 0) + 1)
    return [...seen].filter(([, n]) => n > 1).map(([id]) => id)
  })
  expect(dupes).toEqual([])
  // The page's own note keeps its id, and its label still names it.
  await expect(page.getByRole('main').getByRole('textbox', { name: 'Note' })).toHaveAttribute('id', 'page-note')
})

const HOSTILE = [
  '<p id="first">Hostile report body.</p>',
  '<script>window.__pwned = "script"</script>',
  '<img src="x" onerror="window.__pwned = \'img\'" alt="chart">',
  '<a href="javascript:window.__pwned=\'link\'">js link</a>',
  '<svg onload="window.__pwned = \'svg\'"><circle r="5"></circle></svg>',
  '<form action="/api/pair" method="post"><input name="code"><button>Pair</button></form>',
  '<iframe srcdoc="<script>parent.__pwned = \'srcdoc\'</script>"></iframe>',
  '<style>body { display: none }</style>',
  '<p style="color: red" class="tag" onclick="window.__pwned = \'click\'">Click me</p>',
  '<a href="https://example.com/ok">external link</a>',
].join('\n')

const BANNED = 'script, img, svg, math, form, input, button, iframe, style, link, meta, base, object, embed'

test('report_preview_is_sanitised', async ({ page }) => {
  const problems: string[] = []
  page.on('dialog', (d) => {
    problems.push(`dialog: ${d.message()}`)
    void d.dismiss()
  })
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`))
  await publish(svc, 'hostile', 'report', 'Hostile Report', { format: 'html', body: HOSTILE })
  await pair(page, svc)

  await row(page, 'Hostile Report').locator('.row-type').click()
  const c = card(page, 'Hostile Report')
  await expect(c).toBeVisible()
  const f = frame(c)
  await expect(f.locator('.preview-report')).toContainText('Hostile report body.')
  await expect(f.locator('.preview-report')).toContainText('chart')
  expect(await f.locator('.preview-report').locator(BANNED).count()).toBe(0)
  expect(
    await f.locator('.preview-report').locator('[onclick], [onerror], [onload], [style], [class], [id]').count(),
  ).toBe(0)
  await expect(f.locator('.preview-report a[href]')).toHaveCount(1)
  await expect(f.locator('.preview-report a[href]')).toHaveAttribute('href', 'https://example.com/ok')
  // In its own open shadow root: none of it is in the page's tree, and it has the report, code and colour sheets.
  expect(await page.evaluate(() => document.getElementById('first'))).toBeNull()
  expect(
    await f.locator('.preview-report').evaluate((host) => [host.shadowRoot?.mode, host.shadowRoot?.adoptedStyleSheets.length]),
  ).toEqual(['open', 3])

  // A click on its kept link does nothing: the frame is inert, so no tab opens and the page stays.
  let opened = 0
  page.context().on('page', () => (opened += 1))
  const link = await box(f.locator('.preview-report a[href="https://example.com/ok"]'))
  await page.mouse.click(link.x + 2, link.y + 2)
  await page.waitForTimeout(500)
  expect(opened).toBe(0)
  await expect(page).toHaveURL(`${svc.origin}/`)
  expect(await page.evaluate(() => (window as unknown as { __pwned?: unknown }).__pwned)).toBeUndefined()
  expect(problems).toEqual([])
})

test('report_preview_keeps_open_report_highlights', async ({ page }) => {
  const sentence = 'The collector drops to 10% head sampling.'
  await publish(svc, 'open', 'report', 'Open Report', { format: 'markdown', body: `First note. ${sentence} Last note.\n` })
  await publish(svc, 'other', 'report', 'Other Report', { format: 'markdown', body: 'Other body text.\n' })
  await pair(page, svc, '/pages/open')
  await expect(page.locator('.report-host').getByText(sentence)).toBeVisible()

  // A comment on the sentence, made as the UI makes one.
  const status = await page.evaluate(async (quote) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    let text = ''
    for (let node = walker.nextNode(); node; node = walker.nextNode()) text += node.nodeValue ?? ''
    const start = text.indexOf(quote)
    const res = await fetch('/api/pages/open/answers', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
      body: JSON.stringify({
        kind: 'comment',
        version: 1,
        client_id: '01JD0000000000000000000000',
        data: { text: 'Say which.' },
        anchor: { start, end: start + quote.length, quote },
      }),
    })
    return res.status
  }, sentence)
  expect(status).toBeLessThan(300)
  const highlights = () => page.evaluate(() => [...(CSS.highlights.get('ao-comment') ?? [])].map((r) => r.toString()))
  await expect.poll(highlights).toEqual([sentence])

  await page.keyboard.press('Control+K')
  await page.keyboard.type('Other Report')
  await expect(pane(page).locator('.card-title')).toHaveText('Other Report')
  await expect(frame(pane(page)).locator('.preview-report')).toContainText('Other body text.')
  expect(await highlights()).toEqual([sentence])
  await page.keyboard.press('Escape')
  await expect(finder(page)).toBeHidden()
  expect(await highlights()).toEqual([sentence])
})

test('report_preview_draws_charts_still', async ({ page }) => {
  const problems = await watchForScript(page)
  const spec = { id: 'loss', type: 'line', title: 'Training Loss', x: { label: 'Step' }, y: { label: 'Loss' } }
  await publish(
    svc,
    'charted',
    'report',
    'Charted Report',
    { format: 'markdown', body: `Before the chart.\n\n\`\`\`chart\n${JSON.stringify(spec)}\n\`\`\`\n\nAfter the chart.\n` },
    { charts: { loss: { series: [{ name: 'train', y: [3, 2, 1.5, 1.25] }] } } },
  )
  await pair(page, svc)

  await row(page, 'Charted Report').locator('.row-type').click()
  const c = card(page, 'Charted Report')
  await expect(c).toBeVisible()
  const body = frame(c).locator('.preview-report')
  await expect(body).toContainText('After the chart.')
  // The chart's plot, drawn from the preview's state.
  const plot = body.locator('figure.ao-chart svg.ao-chart-plot')
  await expect(plot).toHaveCount(1)
  await expect(plot).toHaveAttribute('aria-label', /^Line chart, Training Loss: 1 series, 4 points/)
  await expect(body.locator('.ao-chart-message')).toHaveCount(0)
  // Measured once, in place: as wide as its host in the shadow root, not the 640 px it falls back to unmeasured.
  const widths = await body.evaluate((el) => {
    const host = el.shadowRoot?.querySelector('[data-ao-chart]')
    const svg = host?.querySelector('svg.ao-chart-plot')
    return { host: host?.clientWidth, svg: Number(svg?.getAttribute('width')) }
  })
  expect(widths.host).toBeGreaterThan(0)
  expect(widths.host).not.toBe(640)
  expect(widths.svg).toBe(widths.host)
  // Still: no table toggle, no table and no read-out.
  await expect(body.locator('button, .ao-chart-toggle, .ao-chart-table-box, .ao-chart-readout')).toHaveCount(0)
  // Moving the pointer over it shows nothing.
  const at = await box(plot)
  await page.mouse.move(at.x + at.width * 0.3, at.y + at.height / 2)
  await page.mouse.move(at.x + at.width * 0.6, at.y + at.height / 2, { steps: 4 })
  await page.waitForTimeout(200)
  await expect(body.locator('.ao-chart-readout, line.ao-chart-guide, circle.ao-chart-hover-ring')).toHaveCount(0)
  await expect(frame(c)).toHaveAttribute('inert', '')
  await expect(frame(c)).toHaveAttribute('aria-hidden', 'true')
  expect(await problems()).toEqual([])
})

test('previews_read_only_through_the_batch_route', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await publish(svc, 'other', 'checks', 'Other Page')
  await pair(page, svc)
  await expect(title(page, 'Other Page')).toBeVisible()
  const sent = watchRequests(page)

  await row(page, 'Pick a Database').locator('.row-age').hover()
  await expect(frame(card(page, 'Pick a Database'))).toContainText('Postgres')
  await away(page)
  await expect(anyCard(page)).toHaveCount(0)

  await page.keyboard.press('Control+K')
  await page.keyboard.type('Other')
  await expect(pane(page).locator('.card-title')).toHaveText('Other Page')
  await expect(frame(pane(page)).locator('.preview-canvas')).toBeVisible()

  expect(previewReads(sent).length).toBeGreaterThanOrEqual(1)
  expect(pageReads(sent).map((r) => r.url())).toEqual([])
})

test('pinned_card_holds_list_and_survives_agent_change', async ({ page }) => {
  await publish(svc, 'mover', 'checks', 'Mover Page')
  await publish(svc, 'b', 'checks', 'Page B')
  await publish(svc, 'c', 'checks', 'Page C')
  await pair(page, svc)
  const titles = allSection(page).locator('.row-title')
  await expect(titles).toHaveText(['Page C', 'Page B', 'Mover Page'])

  // Pinned by a click (focus goes nowhere), then the pointer leaves the list.
  await row(page, 'Mover Page').locator('.row-type').click()
  const c = card(page, 'Mover Page')
  await expect(c).toBeVisible()
  await away(page)

  // The agent changes that page: the list holds, the card stays and still answers.
  await patchState(svc, 'mover', { status: 'Changed by the agent.' })
  await expect(main(page).getByText('1 change waiting')).toBeVisible()
  await page.waitForTimeout(300)
  await expect(c).toBeVisible()
  expect(await c.evaluate((el) => el.matches(':popover-open'))).toBe(true)
  await expect(titles).toHaveText(['Page C', 'Page B', 'Mover Page'])

  // Once it closes, the list applies the change.
  await page.keyboard.press('Escape')
  await expect(c).toHaveCount(0)
  await expect(titles).toHaveText(['Mover Page', 'Page C', 'Page B'])
  // And the row's card opens again.
  await row(page, 'Mover Page').locator('.row-type').click()
  await expect(c).toBeVisible()
})

test('rows_arriving_under_a_still_pointer_open_no_card', async ({ page }) => {
  await publish(svc, 'first', 'checks', 'First Page')
  await pair(page, svc)
  await expect(title(page, 'First Page')).toBeVisible()
  // The pointer rests on empty space below the only row, where new rows will arrive.
  const first = await box(row(page, 'First Page'))
  const x = first.x + first.width / 2
  const y = first.y + first.height * 2.5
  await page.mouse.move(x, y, { steps: 2 })
  const under = (selector: string) =>
    page.evaluate(({ px, py, sel }) => !!document.elementFromPoint(px, py)?.closest(sel), { px: x, py: y, sel: selector })
  expect(await under('.held-list')).toBe(false)
  const sent = watchRequests(page)

  // An agent publishes pages: rows grow under the still pointer.
  for (let i = 1; i <= 4; i++) await publish(svc, `new-${i}`, 'checks', `New Page ${i}`)
  await expect.poll(() => under('.row')).toBe(true)
  await page.waitForTimeout(1200)
  await expect(anyCard(page)).toHaveCount(0)
  expect(previewReads(sent)).toEqual([])

  // A real move then rests as usual.
  await page.mouse.move(x + 20, y, { steps: 2 })
  await expect(anyCard(page)).toHaveCount(1)
})

test('kept_card_of_a_deleted_page_still_answers', async ({ page }) => {
  await publish(svc, 'doomed', 'checks', 'Doomed Page')
  await publish(svc, 'other', 'checks', 'Other Page')
  await pair(page, svc)
  await expect(title(page, 'Doomed Page')).toBeVisible()
  // Kept open by a click on the type cell: focus is not in the row.
  await row(page, 'Doomed Page').locator('.row-type').click()
  const c = card(page, 'Doomed Page')
  await expect(c).toBeVisible()
  await away(page)
  expect(await row(page, 'Doomed Page').evaluate((el) => el.contains(document.activeElement))).toBe(false)

  expect((await cli(svc, 'delete', 'doomed', '--session', SESSION)).code).toBe(0)
  await expect(page.locator('.page-card')).toContainText('This page was deleted')
  // Not inert, so still read out and still answering: its Close (not a click
  // falling through to what lies beneath) closes it.
  await expect(c).toBeVisible()
  await expect(c).toContainText('This page was deleted')
  expect(await c.evaluate((el) => !!el.closest('[inert]'))).toBe(false)
  await c.getByRole('button', { name: 'Close' }).click({ timeout: 2_000 })
  await expect(page.locator('.page-card')).toHaveCount(0)
  await expect(page).toHaveURL(`${svc.origin}/`)
})

test('kept_card_follows_its_row_when_the_row_moves', async ({ page }) => {
  await publish(svc, 'a', 'checks', 'Page A')
  await publish(svc, 'b', 'checks', 'Page B')
  await publish(svc, 'c', 'checks', 'Page C')
  await pair(page, svc)
  const titles = allSection(page).locator('.row-title')
  await expect(titles).toHaveText(['Page C', 'Page B', 'Page A'])
  await row(page, 'Page B').locator('.row-type').click()
  const c = card(page, 'Page B')
  await expect(c).toBeVisible()
  await away(page)
  /** The card's place relative to its row, once its opening animation is over. */
  const offset = async () => {
    await c.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
    const [cb, rb] = [await box(c), await box(row(page, 'Page B'))]
    return [Math.round(cb.x - rb.x), Math.round(cb.y - rb.y)]
  }
  const before = await offset()

  // Page A is pinned from its row by keyboard: it moves first and Page B moves down.
  await row(page, 'Page A').getByRole('button', { name: 'Pin Page A' }).focus()
  await page.keyboard.press('Enter')
  await expect(titles).toHaveText(['Page A', 'Page C', 'Page B'])
  await expect(c).toBeVisible()
  await expect.poll(offset).toEqual(before)
  expect(overlaps(await box(c), await box(row(page, 'Page B')))).toBe(false)

  // A window resize places it again too.
  await page.setViewportSize({ width: 1100, height: 700 })
  await expect.poll(offset).toEqual(before)
  expect(overlaps(await box(c), await box(row(page, 'Page B')))).toBe(false)
})

test('one_escape_closes_the_finder_not_the_card_behind_it', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  // Kept open by a click, so the finder opening over it doesn't close it.
  await row(page, 'Pick a Database').locator('.row-type').click()
  const c = card(page, 'Pick a Database')
  await expect(c).toBeVisible()

  await page.keyboard.press('Control+K')
  await expect(finder(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(finder(page)).toBeHidden()
  await page.waitForTimeout(200)
  await expect(page.locator('.page-card')).toHaveCount(1)
  await page.keyboard.press('Escape')
  await expect(page.locator('.page-card')).toHaveCount(0)
})

/** A blocks page with a table and two inputs. */
const BLOCKS = (label: string) => ({
  blocks: [
    { type: 'table', caption: `${label} table`, columns: ['Run', 'Loss'], rows: [['a', 1.1]] },
    { type: 'field', id: 'name', label: `${label} name` },
    { type: 'toggle', id: 'on', label: `${label} on?`, default: true },
  ],
})

test('block_preview_draws_code_still', async ({ page }) => {
  const problems = await watchForScript(page)
  const patch = ['diff --git a/a.ts b/a.ts', '--- a/a.ts', '+++ b/a.ts', '@@ -1 +1 @@', '-const a = 1', '+const a = 2', ''].join('\n')
  const data = (label: string) => ({
    blocks: [
      { type: 'code', language: 'rust', title: `${label} code`, source: 'fn main() {}\n' },
      { type: 'diff', title: `${label} diff`, patch },
      { type: 'field', id: 'name', label: `${label} name` },
    ],
  })
  await publish(svc, 'first', 'blocks', 'First Blocks', data('First'))
  await publish(svc, 'second', 'blocks', 'Second Blocks', data('Second'))
  await pair(page, svc, '/pages/first')
  await expect(page.getByRole('main').locator('.diff-view')).toHaveCount(1)

  await page.keyboard.press('Control+K')
  await page.keyboard.type('Second')
  await expect(pane(page).locator('.card-title')).toHaveText('Second Blocks')
  const f = frame(pane(page))
  await expect(f.locator('.code-view .code-title')).toHaveText('Second code')
  await expect(f.locator('.diff-view .diff-path')).toHaveText('a.ts')
  await expect(f.locator('.code-view')).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  await expect(f.locator('.diff-view')).toHaveAttribute('data-ao-colour', 'done', { timeout: 15_000 })
  // Nothing in them takes focus, and their buttons are disabled.
  const focusable = await f.evaluate((el) =>
    [...el.querySelectorAll<HTMLElement>('*')].filter((e) => {
      e.focus()
      return document.activeElement === e
    }).length,
  )
  expect(focusable).toBe(0)
  for (const button of await f.locator('.code-view button, .diff-view button').all()) await expect(button).toBeDisabled()
  const dupes = await page.evaluate(() => {
    const seen = new Map<string, number>()
    for (const el of Array.from(document.querySelectorAll('[id]'))) seen.set(el.id, (seen.get(el.id) ?? 0) + 1)
    return [...seen].filter(([, n]) => n > 1).map(([id]) => id)
  })
  expect(dupes).toEqual([])
  expect(await problems()).toEqual([])
})

test('block_preview_draws_inert', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'first', 'blocks', 'First Blocks', BLOCKS('First'))
  await publish(svc, 'second', 'blocks', 'Second Blocks', BLOCKS('Second'))
  await pair(page, svc, '/pages/first')
  const name = page.getByRole('main').getByRole('textbox', { name: 'First name' })
  await name.fill('Staged here')
  await page.getByRole('main').getByRole('checkbox', { name: 'First on?' }).uncheck()

  await page.keyboard.press('Control+K')
  await page.keyboard.type('Second')
  await expect(pane(page).locator('.card-title')).toHaveText('Second Blocks')
  const f = frame(pane(page))
  await expect(f).toContainText('Second name')
  await expect(f).toContainText('Second table')
  await expect(f.locator('table.block-table td')).toHaveText(['a', '1.1'])
  await expect(f).toHaveAttribute('inert', '')
  // Its controls are disabled and take no focus; defaults show.
  await expect(f.locator('input[type="text"]')).toBeDisabled()
  await expect(f.locator('input[type="checkbox"]')).toBeChecked()
  const focusable = await f.evaluate((el) =>
    [...el.querySelectorAll<HTMLElement>('*')].filter((e) => {
      e.focus()
      return document.activeElement === e
    }).length,
  )
  expect(focusable).toBe(0)
  const dupes = await page.evaluate(() => {
    const seen = new Map<string, number>()
    for (const el of Array.from(document.querySelectorAll('[id]'))) seen.set(el.id, (seen.get(el.id) ?? 0) + 1)
    return [...seen].filter(([, n]) => n > 1).map(([id]) => id)
  })
  expect(dupes).toEqual([])

  // The page behind keeps its staged values.
  await page.keyboard.press('Escape')
  await expect(finder(page)).toHaveCount(0)
  await expect(name).toHaveValue('Staged here')
  await expect(page.getByRole('main').getByRole('checkbox', { name: 'First on?' })).not.toBeChecked()
  const kept = await page.evaluate(() => JSON.parse(localStorage.getItem('ao:staged:first') ?? '{}').inputs)
  expect(kept).toEqual({ 'i:name': 'Staged here', 'i:on': false })
  expect(await problems()).toEqual([])
})

test('previews_never_load_mockups', async ({ page }) => {
  const asset = await addAsset(svc, pngBytes(60, 40, [200, 30, 30, 255]))
  const images = [{ asset, alt: 'A red panel' }]
  await publish(svc, 'shots', 'options', 'Pick a Layout', {
    questions: [{ id: 'q', title: 'Layout', options: [{ id: 'a', name: 'Wide', images }, { id: 'b', name: 'Narrow', images }] }],
  })
  const frames = [{ asset, alt: 'A red panel', label: 'Before' }, { asset, alt: 'The same', label: 'After' }]
  await publish(svc, 'figures', 'blocks', 'See a Figure', { blocks: [{ type: 'image', caption: 'The figure', images: frames }] })
  const sent = watchRequests(page)
  const imageReads = () => sent.filter((r) => /^\/api\/pages\/[^/]+\/assets\//.test(new URL(r.url()).pathname))
  await pair(page, svc)

  /** The icon and the word stand where each picture would, with nothing to press. */
  const still = async (within: Locator, count: number) => {
    const boxes = within.locator('.mockup-still')
    await expect(boxes).toHaveText(Array.from({ length: count }, () => 'Mock-up'))
    await expect(boxes.first().locator('svg.icon')).toHaveCount(1)
    await expect(within.locator('canvas, .mockup-thumb button, .mockup-frames')).toHaveCount(0)
    return boxes.first().evaluate((el) => [(el as HTMLElement).offsetWidth, (el as HTMLElement).offsetHeight, (el.parentElement as HTMLElement).clientWidth])
  }
  /** A thumbnail's box. */
  const thumbs = async (within: Locator) => expect((await still(within, 2)).slice(0, 2)).toEqual([320, 192])
  /** An image block's: the column's width, with its caption. */
  const figure = async (within: Locator) => {
    const [width, height, column] = await still(within, 1)
    expect([width, height]).toEqual([column, 192])
    await expect(within.getByText('The figure', { exact: true })).toBeVisible()
  }
  const pages = [
    ['Pick a Layout', thumbs],
    ['See a Figure', figure],
  ] as const

  for (const [name, drawnStill] of pages) {
    await row(page, name).locator('.row-age').hover()
    await drawnStill(frame(card(page, name)))
    await away(page)
    await expect(anyCard(page)).toHaveCount(0)

    await page.keyboard.press('Control+K')
    await page.keyboard.type(name)
    await expect(pane(page).locator('.card-title')).toHaveText(name)
    await drawnStill(frame(pane(page)))
    await page.keyboard.press('Escape')
    await expect(finder(page)).toHaveCount(0)
  }

  await main(page).getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name: 'Cards', exact: true }).click()
  for (const [name, drawnStill] of pages) {
    await drawnStill(allSection(page).locator('.page-tile').filter({ has: page.getByRole('link', { name, exact: true }) }))
  }
  expect(imageReads()).toEqual([])

  // The watch does see image reads: opening a page makes one.
  await title(page, 'Pick a Layout').click()
  await expect(main(page).locator('canvas[data-ao-mockup="drawn"]')).toHaveCount(2)
  expect(imageReads()).toHaveLength(1)
  await page.goto(`${svc.origin}/pages/figures`)
  await expect(main(page).locator('canvas[data-ao-mockup="drawn"]')).toHaveCount(1)
  expect(imageReads()).toHaveLength(2)
})
