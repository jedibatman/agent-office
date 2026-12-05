import { type Locator, type Page, type Request, expect, test } from '@playwright/test'
import { SESSION, type Service, cli, hook, pair, publish, socket, startService, stopService } from './harness'

// The Cards layout: the Layout switch, the card grid, its previews, hold and motion.

let svc: Service

test.use({ viewport: { width: 1280, height: 600 } })

test.beforeEach(async () => {
  svc = await startService()
  await hook(svc, SESSION, 'session_start')
})

test.afterEach(async () => {
  await stopService(svc)
})

const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

const main = (page: Page) => page.getByRole('main')
const heldList = (page: Page) => main(page).locator('.held-list')
const layoutGroup = (page: Page) => main(page).getByRole('group', { name: 'Layout', exact: true })
const layoutButton = (page: Page, name: 'List' | 'Cards') => layoutGroup(page).getByRole('button', { name, exact: true })
const scrollY = (page: Page) => page.evaluate(() => window.scrollY)
const query = (page: Page) => Object.fromEntries(new URL(page.url()).searchParams)
const waitingLink = (page: Page) => page.getByRole('navigation').getByRole('link', { name: /^Waiting on You/ })
const allSection = (page: Page) => main(page).getByRole('region', { name: 'All Pages' })
const allTiles = (page: Page) => allSection(page).locator('.page-tile')
// By class: an inert (greyed) tile is left out of the accessibility tree.
const allTileTitles = (page: Page) => allTiles(page).locator('.tile-title')
const tileOf = (page: Page, title: string) =>
  allTiles(page).filter({ has: page.getByRole('link', { name: title, exact: true }) })
const changesLine = (page: Page) => heldList(page).getByText(/^\d+ changes? waiting$/)
const deleteStep = (page: Page) => page.getByRole('alertdialog', { name: 'Delete this page?' })
const anyCard = (page: Page) => page.getByRole('dialog', { name: /: details$/ })
const viewHeading = (page: Page, name: string) => main(page).getByRole('heading', { level: 1, name, exact: true })
/** A point in the top bar, outside every list. */
const away = (page: Page) => page.mouse.move(5, 5)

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
const idsRead = (r: Request) => (r.postDataJSON() as { ids: string[] }).ids
/** Every id the preview reads in `sent` asked for, each once. */
const allIdsRead = (sent: Request[]) => new Set(previewReads(sent).flatMap(idsRead))

/** Opens every later load of this page in Cards, unless a choice is kept already. */
async function startInCards(page: Page): Promise<void> {
  await page.addInitScript(() => {
    try {
      if (localStorage.getItem('ao-layout') === null) localStorage.setItem('ao-layout', 'cards')
    } catch {
      // about:blank has no storage.
    }
  })
}

/** Presses Tab until the control named `name` has focus. */
async function tabTo(page: Page, name: string): Promise<void> {
  for (let i = 0; i < 40; i += 1) {
    await page.keyboard.press('Tab')
    if ((await page.evaluate(() => document.activeElement?.getAttribute('aria-label'))) === name) return
  }
  throw new Error(`Tab never reached ${name}`)
}

let made = 0

/** An agent-made message on `id`, sent over the socket: Held until taken. */
async function agentMessage(id: string, version: number, text: string): Promise<void> {
  const reply = await socket(svc, 'POST', '/answers', {
    page: id,
    version,
    kind: 'message',
    client_id: `e2e-grid-${Date.now()}-${made++}`,
    data: { text },
  })
  expect(reply.status).toBeLessThan(300)
}

/** Publishes `n` checks pages `p01`.. titled "Page 01".., oldest first. */
async function publishChecks(n: number): Promise<void> {
  for (let i = 1; i <= n; i += 1) {
    const two = String(i).padStart(2, '0')
    await publish(svc, `p${two}`, 'checks', `Page ${two}`)
  }
}

/** Twenty waiting pages: enough that both views scroll. */
async function publishMany(): Promise<void> {
  for (let i = 1; i <= 20; i += 1) {
    await publish(svc, `p${i}`, 'options', `Page ${String(i).padStart(2, '0')}`, OPTIONS)
  }
}

/** The Layout group shows `which` pressed, and the held list is drawn in it: a table, or lists of cards. */
async function expectLayout(page: Page, which: 'list' | 'cards'): Promise<void> {
  await expect(layoutButton(page, 'List')).toHaveAttribute('aria-pressed', which === 'list' ? 'true' : 'false')
  await expect(layoutButton(page, 'Cards')).toHaveAttribute('aria-pressed', which === 'cards' ? 'true' : 'false')
  await expect(heldList(page)).toHaveAttribute('data-layout', which)
  if (which === 'cards') {
    await expect(heldList(page).getByRole('table')).toHaveCount(0)
    const list = heldList(page).getByRole('list').first()
    await expect(list).toBeVisible()
    await expect(list.getByRole('listitem').first()).toBeVisible()
    await expect(list.locator('.page-tile').first()).toBeVisible()
  } else {
    await expect(heldList(page).getByRole('table').first()).toBeVisible()
    await expect(heldList(page).locator('.page-tile')).toHaveCount(0)
  }
}

/** Each layout button shows a tooltip repeating its name. */
async function expectTooltips(page: Page): Promise<void> {
  const tips = layoutGroup(page).locator('.tip')
  for (const name of ['List', 'Cards'] as const) {
    await layoutButton(page, name).hover()
    await expect(tips).toHaveText([name])
  }
  await page.mouse.move(5, 5)
  await expect(tips).toHaveCount(0)
}

/** Scrolls a little, keeping the switch on screen, and returns where the view sits. */
async function scrollALittle(page: Page): Promise<number> {
  await page.evaluate(() => window.scrollTo(0, 40))
  await expect.poll(() => scrollY(page)).toBe(40)
  return scrollY(page)
}

test('layout_switch_shows_cards_and_is_remembered', async ({ page, context }) => {
  await publishMany()
  const kept = { q: 'Page', show: 'open', sort: 'title' }
  await pair(page, svc, '/?q=Page&show=open&sort=title')
  await expectLayout(page, 'list')
  await expectTooltips(page)

  // Pressing Cards: the grid, focus stays on Cards, no scroll, the query kept.
  const y = await scrollALittle(page)
  await layoutButton(page, 'Cards').click()
  await expectLayout(page, 'cards')
  await expect(layoutButton(page, 'Cards')).toBeFocused()
  expect(await scrollY(page)).toBe(y)
  expect(query(page)).toEqual(kept)
  expect(await page.evaluate(() => localStorage.getItem('ao-layout'))).toBe('cards')

  // Pressing the pressed one does nothing.
  await layoutButton(page, 'Cards').click()
  await expectLayout(page, 'cards')
  expect(await scrollY(page)).toBe(y)

  // Remembered across a reload.
  await page.reload()
  await expectLayout(page, 'cards')
  expect(query(page)).toEqual(kept)

  // And in a new tab of the same browser.
  const other = await context.newPage()
  await other.goto(`${svc.origin}/?q=Page&show=open&sort=title`)
  await expectLayout(other, 'cards')
  expect(query(other)).toEqual(kept)
  // Count the layout writes the other tab hears from here on.
  await other.evaluate(() => {
    const w = window as unknown as { __aoLayoutWrites: number }
    w.__aoLayoutWrites = 0
    window.addEventListener('storage', (e) => {
      if (e.key === 'ao-layout') w.__aoLayoutWrites += 1
    })
  })

  // Waiting on You shares the choice and has its own switch.
  await waitingLink(page).click()
  await expect(page).toHaveURL(`${svc.origin}/waiting`)
  await expectLayout(page, 'cards')
  await expectTooltips(page)

  // Switching there, from the keyboard: focus stays, no scroll.
  const wy = await scrollALittle(page)
  await layoutButton(page, 'List').focus()
  await page.keyboard.press('Space')
  await expectLayout(page, 'list')
  await expect(layoutButton(page, 'List')).toBeFocused()
  expect(await scrollY(page)).toBe(wy)
  await layoutButton(page, 'Cards').click()
  await expectLayout(page, 'cards')
  await expect(layoutButton(page, 'Cards')).toBeFocused()
  expect(await scrollY(page)).toBe(wy)
  await layoutButton(page, 'List').click()
  await expectLayout(page, 'list')

  // The other tab picks the change up on its next load, not live: it has
  // heard all three writes (List, Cards, List) and still shows Cards.
  await expect
    .poll(() => other.evaluate(() => (window as unknown as { __aoLayoutWrites: number }).__aoLayoutWrites))
    .toBe(3)
  await expectLayout(other, 'cards')
  await other.reload()
  await expectLayout(other, 'list')
  expect(query(other)).toEqual(kept)
})

test('layout_defaults_to_list_on_first_visit', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc)
  expect(await page.evaluate(() => localStorage.getItem('ao-layout'))).toBeNull()
  await expectLayout(page, 'list')
  await expect(main(page).getByRole('table').first()).toBeVisible()

  await waitingLink(page).click()
  await expectLayout(page, 'list')
  await expect(main(page).getByRole('table')).toBeVisible()
  expect(await page.evaluate(() => localStorage.getItem('ao-layout'))).toBeNull()
})

test('card_shows_row_fields_and_undelivered_line', async ({ page }) => {
  const version = await publish(svc, 'ask', 'options', 'Pick a Database', OPTIONS)
  await agentMessage('ask', version, 'First')
  await agentMessage('ask', version, 'Second')
  await publish(svc, 'plain', 'checks', 'Plain Checks')
  await startInCards(page)
  await page.clock.install()
  await pair(page, svc)

  // Each section is a list, one item per card.
  await expect(allSection(page).getByRole('list')).toHaveCount(1)
  await expect(allSection(page).getByRole('list').getByRole('listitem')).toHaveCount(2)
  const tile = tileOf(page, 'Pick a Database')
  await expect(tile).toBeVisible()
  await expect(tile.locator('.preview-frame .preview-canvas')).toContainText('Postgres')
  await expect(tile.locator('.preview-frame')).toHaveAttribute('inert', '')
  await expect(tile.locator('.preview-frame')).toHaveAttribute('aria-hidden', 'true')
  await expect(tile.getByRole('img', { name: 'Options page', exact: true })).toBeVisible()
  await expect(tile.getByText('alpha', { exact: true })).toBeVisible()
  await expect(tile.locator('.tile-state')).toHaveText('Waiting')
  await expect(tile.getByRole('img', { name: /^(Agent working|Agent idle|Running unattended)$/ })).toBeVisible()
  await expect(tile.getByText('2 answers not yet delivered', { exact: true })).toBeVisible()
  await expect(tile.getByRole('button', { name: 'Pin Pick a Database', exact: true })).toHaveAttribute('aria-pressed', 'false')
  await expect(tile.getByRole('button', { name: 'Delete Pick a Database', exact: true })).toBeVisible()
  await expect(tile).toContainText('just now')

  // A card with nothing undelivered keeps the line's height, so cards in a row stay level.
  const plain = tileOf(page, 'Plain Checks')
  await expect(plain.locator('.tile-state')).toHaveText('')
  await expect(plain).not.toContainText('not yet delivered')
  const heights = await Promise.all(
    [tile, plain].map((t) => t.locator('.tile-undelivered').evaluate((e) => e.getBoundingClientRect().height)),
  )
  expect(heights[0]).toBeGreaterThan(0)
  expect(heights[1]).toBe(heights[0])

  // Ages follow the clock.
  await page.clock.fastForward('05:00')
  await expect(tile).toContainText('5 min ago')
})

test('card_grid_is_three_across_with_aligned_fields', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  const long = `A long title that runs on ${'and on '.repeat(12)}to the end`
  await publish(svc, 'g1', 'checks', 'Short')
  await publish(svc, 'g2', 'options', 'Asks a Question', OPTIONS)
  await publish(svc, 'g3', 'checks', long)
  await publish(svc, 'g4', 'checks', 'Four')
  await publish(svc, 'g5', 'checks', 'Five')
  await publish(svc, 'g6', 'checks', 'Six')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTiles(page)).toHaveCount(6)

  const boxes = await allTiles(page).evaluateAll((els) =>
    els.map((el) => {
      const r = el.getBoundingClientRect()
      const off = (sel: string) => (el.querySelector(sel)?.getBoundingClientRect().left ?? NaN) - r.left
      const owner = el.querySelector<HTMLElement>('.tile-owner')
      return {
        x: Math.round(r.left),
        y: Math.round(r.top),
        state: off('.tile-state'),
        agent: off('.tile-agent'),
        pin: off('[data-role="pin"]'),
        del: off('[data-role="delete"]'),
        ownerWhole: !!owner && owner.textContent === 'alpha' && owner.scrollWidth <= owner.clientWidth,
      }
    }),
  )
  // Three to a row: three columns, two rows.
  expect(new Set(boxes.map((b) => b.x)).size).toBe(3)
  expect(new Set(boxes.map((b) => b.y)).size).toBe(2)
  for (const y of new Set(boxes.map((b) => b.y))) expect(boxes.filter((b) => b.y === y)).toHaveLength(3)
  for (const b of boxes) {
    expect(b.ownerWhole).toBe(true)
    for (const key of ['state', 'agent', 'pin', 'del'] as const) {
      expect(b[key]).not.toBeNaN()
      expect(Math.abs(b[key] - boxes[0]![key])).toBeLessThanOrEqual(0.5)
    }
  }
  // The long title ends after two lines, whole in its name.
  const title = tileOf(page, long).locator('.tile-title')
  expect(await title.evaluate((a) => a.scrollHeight > a.clientHeight)).toBe(true)
})

test('card_pin_and_delete_work_like_rows', async ({ page }) => {
  await publish(svc, 'pa', 'checks', 'Pin A')
  await publish(svc, 'pb', 'checks', 'Pin B')
  await publish(svc, 'pc', 'checks', 'Pin C')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Pin C', 'Pin B', 'Pin A'])

  // Pin: pressed, and the page moves first.
  const pinA = tileOf(page, 'Pin A').getByRole('button', { name: 'Pin Pin A', exact: true })
  await pinA.click()
  await expect(pinA).toHaveAttribute('aria-pressed', 'true')
  await expect(allTileTitles(page)).toHaveText(['Pin A', 'Pin C', 'Pin B'])
  // The release puts focus back on the same control of the same card.
  await expect(pinA).toBeFocused()

  // Delete: the same modal confirm, focus on Cancel; after it the card is gone and the heading has focus.
  await tileOf(page, 'Pin B').getByRole('button', { name: 'Delete Pin B', exact: true }).click()
  await expect(deleteStep(page)).toBeVisible()
  expect(await deleteStep(page).evaluate((el) => el instanceof HTMLDialogElement && el.matches(':modal'))).toBe(true)
  await expect(deleteStep(page).getByRole('button', { name: 'Cancel', exact: true })).toBeFocused()
  await deleteStep(page).getByRole('button', { name: 'Delete', exact: true }).click()
  await expect(deleteStep(page)).toHaveCount(0)
  await expect(allTileTitles(page)).toHaveText(['Pin A', 'Pin C'])
  await expect(viewHeading(page, 'Pages')).toBeFocused()
  expect((await socket(svc, 'GET', '/pages/pb')).status).toBe(404)
})

test('card_click_on_preview_opens_page', async ({ page }) => {
  await publish(svc, 'open', 'options', 'Open Me', OPTIONS)
  await publish(svc, 'other', 'checks', 'Other Page')
  await startInCards(page)
  await pair(page, svc)
  const frame = tileOf(page, 'Open Me').locator('.preview-frame')
  await expect(frame.locator('.preview-canvas')).toContainText('Postgres')

  // The frame takes no pointer events itself: the title link's area over it does.
  await frame.scrollIntoViewIfNeeded()
  const b = await frame.boundingBox()
  expect(b).not.toBeNull()
  await page.mouse.click(b!.x + b!.width / 2, b!.y + b!.height / 2)
  await expect(page).toHaveURL(`${svc.origin}/pages/open`)

  // Near the frame's left edge too: the link's area spans the whole frame.
  await page.goBack()
  await expect(frame.locator('.preview-canvas')).toContainText('Postgres')
  await frame.scrollIntoViewIfNeeded()
  const edge = await frame.boundingBox()
  expect(edge).not.toBeNull()
  await page.mouse.click(edge!.x + 4, edge!.y + edge!.height / 2)
  await expect(page).toHaveURL(`${svc.origin}/pages/open`)
})

test('no_page_card_opens_in_the_grid', async ({ page }) => {
  await publish(svc, 'quiet', 'options', 'Quiet Page', OPTIONS)
  await startInCards(page)
  await pair(page, svc)
  const tile = tileOf(page, 'Quiet Page')
  await expect(tile).toBeVisible()

  // The pointer rests on the card.
  await tile.locator('.tile-meta').hover()
  await page.waitForTimeout(1000)
  await expect(anyCard(page)).toHaveCount(0)
  // Its title keeps focus.
  await away(page)
  await tile.getByRole('link', { name: 'Quiet Page', exact: true }).focus()
  await page.waitForTimeout(1000)
  await expect(anyCard(page)).toHaveCount(0)
  // A click on its type icon.
  await tile.locator('.tile-type').click()
  await page.waitForTimeout(700)
  await expect(anyCard(page)).toHaveCount(0)
  await expect(page.locator('.page-card')).toHaveCount(0)
  expect(page.url()).toBe(`${svc.origin}/`)
})

test('card_grid_shows_skeleton_until_first_listing', async ({ page }) => {
  await publish(svc, 'late', 'options', 'Late Page', OPTIONS)
  let open!: () => void
  let gate = new Promise<void>((resolve) => (open = resolve))
  let held = 0
  await page.route(`${svc.origin}/api/pages`, async (route) => {
    if (route.request().method() === 'GET') {
      held += 1
      await gate
    }
    await route.continue()
  })
  const loading = main(page).getByRole('status').filter({ hasText: 'Loading pages' })

  // Waiting on You shows its switch while loading: pressing Cards there turns the skeleton into cards.
  await pair(page, svc, '/waiting')
  await expect.poll(() => held).toBeGreaterThan(0)
  await expect(main(page).locator('.list-skeleton .skeleton-row')).toHaveCount(6)
  await layoutButton(page, 'Cards').click()
  await expect(main(page).locator('.tile-skeleton .skeleton-tile')).toHaveCount(6)
  await expect(main(page).locator('.list-skeleton')).toHaveCount(0)
  await expect(loading).toHaveCount(1)
  open()
  await expect(main(page).locator('.page-tile .tile-title')).toHaveText(['Late Page'])
  await expect(main(page).locator('.tile-skeleton')).toHaveCount(0)
  await expect(loading).toHaveCount(0)

  // The page list, loading in Cards.
  gate = new Promise<void>((resolve) => (open = resolve))
  held = 0
  await page.goto(`${svc.origin}/`)
  await expect.poll(() => held).toBeGreaterThan(0)
  const skeleton = main(page).locator('.tile-skeleton')
  await expect(skeleton.locator('.skeleton-tile')).toHaveCount(6)
  await expect(main(page).locator('.list-skeleton')).toHaveCount(0)
  await expect(loading).toHaveCount(1)
  await expect(main(page).getByText('Loading…')).toHaveCount(0)
  await expect(allTiles(page)).toHaveCount(0)
  open()
  await expect(allTileTitles(page)).toHaveText(['Late Page'])
  await expect(skeleton).toHaveCount(0)
  await expect(loading).toHaveCount(0)
})

test('grid_reads_every_listed_preview_in_batches', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await publishChecks(60)
  await pair(page, svc)
  await expect(allSection(page).locator('.row')).toHaveCount(60)
  const sent = watchRequests(page)

  await layoutButton(page, 'Cards').click()
  await expect(allTiles(page)).toHaveCount(60)
  await expect.poll(() => allIdsRead(sent).size).toBe(60)
  await expect(allTiles(page).first().locator('.preview-canvas')).toBeVisible()
  await page.waitForTimeout(300)
  expect(previewReads(sent).length).toBeLessThanOrEqual(2)
  expect(pageReads(sent).map((r) => r.url())).toEqual([])
})

/** Each tile's top (viewport) and whether it draws its preview. */
const drawn = (page: Page) =>
  allTiles(page).evaluateAll((els) =>
    els.map((el) => ({
      top: el.getBoundingClientRect().top,
      bottom: el.getBoundingClientRect().bottom,
      canvas: !!el.querySelector('.preview-canvas'),
      placeholder: !!el.querySelector('.preview-skeleton'),
    })),
  )

test('grid_draws_previews_only_near_the_screen', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await publishChecks(60)
  const sent = watchRequests(page)
  await startInCards(page)
  await pair(page, svc)
  await expect(allTiles(page)).toHaveCount(60)
  await expect.poll(() => allIdsRead(sent).size).toBe(60)
  await expect(allTiles(page).first().locator('.preview-canvas')).toBeVisible()
  expect(await page.evaluate(() => window.scrollY)).toBe(0)
  await page.waitForTimeout(300)

  // At the top: cards on screen draw, cards more than one screen below show the placeholder.
  const top = await drawn(page)
  const far = top.filter((t) => t.top > 2 * 800 + 50)
  const near = top.filter((t) => t.bottom < 800)
  expect(far.length).toBeGreaterThan(10)
  expect(near.length).toBeGreaterThan(0)
  for (const t of far) expect(t).toMatchObject({ canvas: false, placeholder: true })
  for (const t of near) expect(t.canvas).toBe(true)

  // Scrolling to the last card draws it from the data already read.
  await page.waitForTimeout(300)
  const reads = previewReads(sent).length
  const last = allTiles(page).last()
  await last.scrollIntoViewIfNeeded()
  await expect(last.locator('.preview-canvas')).toContainText('Page 01')
  // The first card is now far above the window: it lets its preview go.
  await expect(allTiles(page).first().locator('.preview-canvas')).toHaveCount(0)
  await page.waitForTimeout(300)
  expect(previewReads(sent).length).toBe(reads)
  expect(pageReads(sent)).toEqual([])
})

test('offscreen_preview_data_stays_live', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await publishChecks(30)
  const sent = watchRequests(page)
  await startInCards(page)
  await pair(page, svc, '/?sort=newest')
  await expect(allTiles(page)).toHaveCount(30)
  await expect.poll(() => allIdsRead(sent).size).toBe(30)
  const target = allTiles(page).last()
  await expect(target.locator('.tile-title')).toHaveText('Page 01')
  await expect(target.locator('.preview-skeleton')).toBeVisible()
  await expect(target.locator('.preview-canvas')).toHaveCount(0)
  await away(page)
  await page.waitForTimeout(300)

  // An agent changes the far page: it is read once, though not drawn.
  const from = previewReads(sent).length
  const reread = page.waitForResponse(
    (r) => r.request().method() === 'POST' && r.url().endsWith('/api/page-previews') && idsRead(r.request()).includes('p01'),
  )
  await publish(svc, 'p01', 'checks', 'Page 01 Changed')
  await reread
  await expect(target.locator('.tile-title')).toHaveText('Page 01 Changed')
  await expect(target.locator('.preview-canvas')).toHaveCount(0)
  await page.waitForTimeout(300)
  const after = previewReads(sent).slice(from)
  expect(after.filter((r) => idsRead(r).includes('p01'))).toHaveLength(1)

  // Scrolled to, it shows the change at once, with no new read.
  const reads = previewReads(sent).length
  await target.scrollIntoViewIfNeeded()
  await expect(target.locator('.preview-canvas')).toContainText('Page 01 Changed')
  await page.waitForTimeout(300)
  expect(previewReads(sent).length).toBe(reads)
})

test('switching_to_list_releases_every_preview_watch', async ({ page }) => {
  await publishChecks(3)
  await startInCards(page)
  await pair(page, svc)
  await expect(allTiles(page)).toHaveCount(3)
  await expect(allTiles(page).first().locator('.preview-canvas')).toBeVisible()

  await layoutButton(page, 'List').click()
  await expectLayout(page, 'list')
  await away(page)
  const sent = watchRequests(page)
  await publish(svc, 'p02', 'checks', 'Page 02 Changed')
  await expect(allSection(page).getByRole('link', { name: 'Page 02 Changed', exact: true })).toBeVisible()
  await page.waitForTimeout(300)
  expect(previewReads(sent)).toEqual([])
})

test('card_gone_page_greys_and_keeps_focus', async ({ page }) => {
  await publish(svc, 'ka', 'checks', 'Key A')
  await publish(svc, 'kb', 'checks', 'Key B')
  await publish(svc, 'kc', 'checks', 'Key C')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])
  await away(page)
  const pins: Request[] = []
  page.on('request', (r) => {
    if (r.method() === 'PUT') pins.push(r)
  })

  // Keyboard only: Tab from the Layout switch to the second card's Pin, the pointer outside.
  await layoutButton(page, 'Cards').focus()
  await tabTo(page, 'Pin Key B')
  expect((await cli(svc, 'delete', 'kb', '--session', SESSION)).code).toBe(0)
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  const gone: Locator = allTiles(page).nth(1)
  await expect(gone).toHaveClass(/\bgone\b/)
  for (const role of ['link', 'pin', 'delete']) {
    await expect(gone.locator(`[data-role="${role}"]`)).toHaveAttribute('aria-disabled', 'true')
    await expect(allTiles(page).nth(0).locator(`[data-role="${role}"]`)).not.toHaveAttribute('aria-disabled')
  }
  // Focus stays on its Pin, and the card stays in place.
  await page.waitForTimeout(300)
  expect(await page.evaluate(() => document.activeElement?.getAttribute('aria-label'))).toBe('Pin Key B')
  await expect(allTileTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])

  // Its buttons do nothing.
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(pins).toHaveLength(0)
  expect(page.url()).toBe(`${svc.origin}/`)

  // Moving on past its Delete makes it inert; the grid still holds.
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await expect(gone).toHaveAttribute('inert', '')
  await expect(allTileTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])
  await expect(changesLine(page)).toBeVisible()
})
