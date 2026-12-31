import { type Locator, type Page, type Request, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  cli,
  failOpening,
  hook,
  listen,
  opened,
  pair,
  patchState,
  pin,
  publish,
  socket,
  startService,
  stopService,
} from './harness'

// The Cards layout: the Layout switch, the card grid, its previews, hold and motion.

let svc: Service

test.use({ viewport: { width: 1280, height: 600 } })

test.beforeEach(async () => {
  svc = await startService()
  await hook(svc, SESSION, 'start')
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
/** Waits out the click guard a release armed on the cards it moved (the move, then 300 ms). */
const settle = (page: Page) => page.waitForTimeout(600)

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

/** Scrolls a little, keeping the switch on screen below the top bar, and returns where the view sits. */
async function scrollALittle(page: Page): Promise<number> {
  await page.evaluate(() => window.scrollTo(0, 8))
  await expect.poll(() => scrollY(page)).toBe(8)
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
  await listen(svc)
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
  // Pin B just moved: it takes clicks once the guard runs out.
  await settle(page)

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
  await hook(svc, SESSION, 'start', undefined, undefined, 'local_e2e-gone')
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
  for (const role of ['link', 'open', 'pin', 'delete']) {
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
  await page.keyboard.press('Shift+Tab')
  await expect(gone.locator('[data-role="open"]')).toBeFocused()
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(opened(svc)).toEqual([])
  await page.keyboard.press('Tab')
  expect(page.url()).toBe(`${svc.origin}/`)

  // Moving on past its Delete makes it inert; the grid still holds.
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await expect(gone).toHaveAttribute('inert', '')
  await expect(allTileTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])
  await expect(changesLine(page)).toBeVisible()
})

// Hold and motion (add-card-layout D4, D5): the grid follows changes under a
// still pointer and from a mouse click's focus, holds only for keyboard focus
// or an open confirm, and shows its changes as short slides.

const CLOSED = { closed: true }
const showNow = (page: Page) => heldList(page).getByRole('button', { name: 'Show Now', exact: true })
const waitingSection = (page: Page) => main(page).getByRole('region', { name: 'Waiting on You' })
const focusedName = (page: Page) => page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? '')
const bodyHasFocus = (page: Page) =>
  page.evaluate(() => document.activeElement === null || document.activeElement === document.body)

/** Counts the UI's own scroll calls on every later load: `window.__aoScrolls`. */
async function countScrollCalls(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const w = window as unknown as { __aoScrolls: number }
    w.__aoScrolls = 0
    const count = (target: object, name: string) => {
      const real = (target as Record<string, unknown>)[name] as (...args: unknown[]) => unknown
      ;(target as Record<string, unknown>)[name] = function (this: unknown, ...args: unknown[]) {
        w.__aoScrolls += 1
        return real.apply(this, args)
      }
    }
    count(window, 'scrollTo')
    count(window, 'scrollBy')
    count(Element.prototype, 'scrollIntoView')
    count(Element.prototype, 'scrollTo')
    const top = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop')
    if (top?.set) {
      const set = top.set
      Object.defineProperty(Element.prototype, 'scrollTop', {
        ...top,
        set(this: Element, v: number) {
          w.__aoScrolls += 1
          set.call(this, v)
        },
      })
    }
  })
}
const scrollCalls = (page: Page) => page.evaluate(() => (window as unknown as { __aoScrolls: number }).__aoScrolls)
const resetScrollCalls = (page: Page) =>
  page.evaluate(() => {
    ;(window as unknown as { __aoScrolls: number }).__aoScrolls = 0
  })

/** One look at a tile (by title) or section (by heading id) while the grid changed. */
interface Seen {
  who: string
  /** Running transitions and animations: `<property or name> <ms>`. */
  anims: string[]
  /** Its computed `transition-duration`. */
  duration: string
}

/**
 * From now on, every change inside the held list records the motion on each
 * tile and section at that moment (`window.__aoMotion`, emptied by each call).
 */
async function recordMotion(page: Page): Promise<void> {
  await page.evaluate(() => {
    const w = window as unknown as { __aoMotion: Seen[]; __aoMotionOn?: boolean }
    w.__aoMotion = []
    if (w.__aoMotionOn) return
    w.__aoMotionOn = true
    const list = document.querySelector('.held-list')!
    const look = () => {
      for (const el of Array.from(list.querySelectorAll<HTMLElement>('section, .page-tile'))) {
        const who =
          el.tagName === 'SECTION' ? (el.getAttribute('aria-labelledby') ?? '') : (el.querySelector('.tile-title')?.textContent ?? '')
        const anims = el.getAnimations().map((a) => {
          const ms = Number(a.effect?.getTiming().duration ?? 0)
          if (a instanceof CSSTransition) return `${a.transitionProperty} ${ms}`
          if (a instanceof CSSAnimation) return `${a.animationName} ${ms}`
          return `other ${ms}`
        })
        w.__aoMotion.push({ who, anims, duration: getComputedStyle(el).transitionDuration })
      }
    }
    new MutationObserver(look).observe(list, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'style'] })
  })
}
const motion = (page: Page) => page.evaluate(() => (window as unknown as { __aoMotion: Seen[] }).__aoMotion)
const motionOf = async (page: Page, who: string) => (await motion(page)).filter((s) => s.who === who)
const ran = async (page: Page, who: string, anim: string) => (await motionOf(page, who)).some((s) => s.anims.includes(anim))

/** Counts, at every frame from now on, a frame where focus is on the page body: `window.__aoBodyFrames`. */
async function watchBodyFocus(page: Page): Promise<void> {
  await page.evaluate(() => {
    const w = window as unknown as { __aoBodyFrames: number }
    w.__aoBodyFrames = 0
    const tick = () => {
      if (document.activeElement === null || document.activeElement === document.body) w.__aoBodyFrames += 1
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
}
const bodyFrames = (page: Page) => page.evaluate(() => (window as unknown as { __aoBodyFrames: number }).__aoBodyFrames)

/** Each tile's place on screen, by title. */
const tilePlaces = (page: Page) =>
  allTiles(page).evaluateAll((els) =>
    els.map((el) => {
      const r = el.getBoundingClientRect()
      return `${el.querySelector('.tile-title')?.textContent ?? ''} ${Math.round(r.left)},${Math.round(r.top)}`
    }),
  )

test('grid_applies_changes_under_a_still_pointer', async ({ page }) => {
  await publish(svc, 'sa', 'checks', 'Still A')
  await publish(svc, 'sb', 'checks', 'Still B')
  await publish(svc, 'sc', 'checks', 'Still C')
  await countScrollCalls(page)
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Still C', 'Still B', 'Still A'])

  // The pointer rests on the second card; focus is outside the grid.
  await allTiles(page).nth(1).locator('.tile-meta').hover()
  expect(await bodyHasFocus(page)).toBe(true)
  await resetScrollCalls(page)
  await publish(svc, 'sd', 'checks', 'Still D')

  // The new card comes first and the others move one place on, at once.
  await expect(allTileTitles(page)).toHaveText(['Still D', 'Still C', 'Still B', 'Still A'])
  await page.waitForTimeout(300)
  await expect(changesLine(page)).toHaveCount(0)
  expect(await bodyHasFocus(page)).toBe(true)
  expect(await scrollCalls(page)).toBe(0)
})

test('grid_click_focus_does_not_hold', async ({ page }) => {
  await publish(svc, 'ca', 'checks', 'Click A')
  await publish(svc, 'cb', 'checks', 'Click B')
  await publish(svc, 'cc', 'checks', 'Click C')
  await startInCards(page)
  await pair(page, svc)
  await pin(page, 'ca', true)
  await expect(allTileTitles(page)).toHaveText(['Click A', 'Click C', 'Click B'])
  await settle(page)

  // A mouse click on a card's Pin (here unpinning it) focuses it, but not from the keyboard.
  const pinA = tileOf(page, 'Click A').getByRole('button', { name: 'Pin Click A', exact: true })
  await pinA.click()
  await expect(pinA).toHaveAttribute('aria-pressed', 'false')
  await expect(allTileTitles(page)).toHaveText(['Click C', 'Click B', 'Click A'])
  await expect(pinA).toBeFocused()

  // The pointer still on that Pin, an agent publishes: the grid takes it at once.
  await publish(svc, 'cd', 'checks', 'Click D')
  await expect(allTileTitles(page)).toHaveText(['Click D', 'Click C', 'Click B', 'Click A'])
  await page.waitForTimeout(300)
  await expect(changesLine(page)).toHaveCount(0)
})

test('click_focus_survives_a_card_moving_or_leaving', async ({ page }) => {
  await publish(svc, 'fa', 'checks', 'Focus A')
  await publish(svc, 'fb', 'checks', 'Focus B')
  await publish(svc, 'fc', 'checks', 'Focus C')
  await startInCards(page)
  await pair(page, svc)
  await pin(page, 'fb', true)
  await expect(allTileTitles(page)).toHaveText(['Focus B', 'Focus C', 'Focus A'])
  await settle(page)
  const pinB = tileOf(page, 'Focus B').getByRole('button', { name: 'Pin Focus B', exact: true })
  await pinB.click()
  await expect(allTileTitles(page)).toHaveText(['Focus C', 'Focus B', 'Focus A'])
  await expect(pinB).toBeFocused()
  await watchBodyFocus(page)

  // Its agent publishes it again: the card itself moves first, and focus stays on its Pin.
  await publish(svc, 'fb', 'checks', 'Focus B')
  await expect(allTileTitles(page)).toHaveText(['Focus B', 'Focus C', 'Focus A'])
  await page.waitForTimeout(300)
  await expect(pinB).toBeFocused()
  await expect(changesLine(page)).toHaveCount(0)

  // Its page is deleted: the card leaves and focus goes to the grid.
  expect((await cli(svc, 'delete', 'fb', '--session', SESSION)).code).toBe(0)
  await expect(allTileTitles(page)).toHaveText(['Focus C', 'Focus A'])
  await expect(heldList(page)).toBeFocused()
  await page.waitForTimeout(300)
  await expect(heldList(page)).toBeFocused()
  expect(await bodyFrames(page)).toBe(0)

  // Focus put back on the grid after a mouse action doesn't hold it: the next change applies at once.
  await publish(svc, 'fe', 'checks', 'Focus E')
  await expect(allTileTitles(page)).toHaveText(['Focus E', 'Focus C', 'Focus A'])
  await page.waitForTimeout(300)
  await expect(changesLine(page)).toHaveCount(0)
})

test('grid_holds_while_focus_inside', async ({ page }) => {
  await publish(svc, 'ha', 'checks', 'Hold A')
  await publish(svc, 'hb', 'checks', 'Hold B')
  await publish(svc, 'hc', 'checks', 'Hold C')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Hold C', 'Hold B', 'Hold A'])
  await away(page)

  // Keyboard focus on a card's Pin, by Tab.
  await layoutButton(page, 'Cards').focus()
  await tabTo(page, 'Pin Hold B')
  const before = await tilePlaces(page)
  await publish(svc, 'hd', 'checks', 'Hold D')
  expect((await cli(svc, 'delete', 'ha', '--session', SESSION)).code).toBe(0)

  // Nothing moves until Show Now; the deleted page's card greys in place.
  await expect(heldList(page).getByText('2 changes waiting', { exact: true })).toBeVisible()
  await expect(allTiles(page).nth(2)).toHaveClass(/\bgone\b/)
  await page.waitForTimeout(300)
  expect(await tilePlaces(page)).toEqual(before)
  expect(await focusedName(page)).toBe('Pin Hold B')

  await showNow(page).click()
  await expect(allTileTitles(page)).toHaveText(['Hold D', 'Hold C', 'Hold B'])
  await expect(changesLine(page)).toHaveCount(0)
  await expect(heldList(page)).toBeFocused()
})

test('leaving_card_never_takes_focus', async ({ page }) => {
  await publish(svc, 'la', 'checks', 'Leave A')
  await publish(svc, 'lb', 'options', 'Leave B', OPTIONS)
  await publish(svc, 'lc', 'checks', 'Leave C')
  await startInCards(page)
  await pair(page, svc, '/?show=open')
  await expect(allTileTitles(page)).toHaveText(['Leave C', 'Leave B', 'Leave A'])
  await expect(waitingSection(page).locator('.tile-title')).toHaveText(['Leave B'])
  await away(page)

  // Keyboard focus on its Pin (the first, in Waiting on You); its agent closes it.
  await layoutButton(page, 'Cards').focus()
  await tabTo(page, 'Pin Leave B')
  await patchState(svc, 'lb', CLOSED)
  await expect(changesLine(page)).toBeVisible()
  expect(await focusedName(page)).toBe('Pin Leave B')

  // Pressing that Pin releases the grid: the card leaves, and focus never lands on it or the body.
  await watchBodyFocus(page)
  await page.evaluate(() => {
    const w = window as unknown as { __aoFocused: string[] }
    w.__aoFocused = []
    document.addEventListener('focusin', (e) => {
      const t = e.target as Element
      w.__aoFocused.push(t.closest('.page-tile')?.querySelector('.tile-title')?.textContent ?? t.className)
    })
  })
  await page.keyboard.press('Enter')
  await expect(main(page).getByRole('link', { name: 'Leave B', exact: true })).toHaveCount(0)
  await expect(main(page).locator('.page-tile').filter({ hasText: 'Leave B' })).toHaveCount(0)
  await expect(heldList(page)).toBeFocused()
  expect(await page.evaluate(() => (window as unknown as { __aoFocused: string[] }).__aoFocused)).not.toContain('Leave B')
  expect(await bodyFrames(page)).toBe(0)
})

test('grid_moves_slide_and_stop_under_reduced_motion', async ({ page }) => {
  await publish(svc, 'ma', 'checks', 'Move A')
  await publish(svc, 'mb', 'checks', 'Move B')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Move B', 'Move A'])
  await away(page)

  // Normal motion: the card that moves runs a 200 ms transform transition.
  await recordMotion(page)
  await publish(svc, 'mc', 'checks', 'Move C')
  await expect(allTileTitles(page)).toHaveText(['Move C', 'Move B', 'Move A'])
  await expect.poll(() => ran(page, 'Move B', 'transform 200')).toBe(true)
  const sliding = (await motionOf(page, 'Move B')).find((s) => s.anims.includes('transform 200'))
  expect(sliding?.duration.split(', ')).toContain('0.2s')

  // Reduced motion: it reaches its new place with neither.
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await recordMotion(page)
  await publish(svc, 'md', 'checks', 'Move D')
  await expect(allTileTitles(page)).toHaveText(['Move D', 'Move C', 'Move B', 'Move A'])
  await page.waitForTimeout(400)
  const seen = await motion(page)
  expect(seen.filter((s) => s.who === 'Move B').length).toBeGreaterThan(0)
  expect(seen.filter((s) => s.anims.length > 0)).toEqual([])
  expect(seen.filter((s) => s.duration.split(', ').some((d) => parseFloat(d) > 0))).toEqual([])
})

test('waiting_section_comes_and_goes_without_a_jump', async ({ page }) => {
  await publish(svc, 'wa', 'checks', 'Plain A')
  await publish(svc, 'wb', 'checks', 'Plain B')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Plain B', 'Plain A'])
  await expect(waitingSection(page)).toHaveCount(0)
  await away(page)

  // The first page starts waiting: Waiting on You fades in, All Pages slides down.
  await recordMotion(page)
  await publish(svc, 'wq', 'options', 'Asks Now', OPTIONS)
  await expect(waitingSection(page).locator('.tile-title')).toHaveText(['Asks Now'])
  await expect.poll(() => ran(page, 'held-all', 'transform 200')).toBe(true)
  await expect.poll(() => ran(page, 'held-waiting', 'opacity 120')).toBe(true)

  // The last waiting page stops waiting: Waiting on You fades out, All Pages slides up.
  await recordMotion(page)
  await patchState(svc, 'wq', CLOSED)
  await expect(waitingSection(page)).toHaveCount(0)
  await expect.poll(() => ran(page, 'held-all', 'transform 200')).toBe(true)
  expect(await ran(page, 'held-waiting', 'opacity 120')).toBe(true)
  await expect(allTileTitles(page)).toHaveText(['Asks Now', 'Plain B', 'Plain A'])
})

/**
 * A card slides under a still pointer over its title; clicks then land 100,
 * 200 and 400 ms after it stopped (the move lasts 200 ms, none under reduced
 * motion). `tag` names this round's pages.
 */
async function clickAfterMove(page: Page, tag: string, moveMs: number, puts: Request[]): Promise<void> {
  const title = (c: string) => `Guard ${tag} ${c}`
  await expect(allTileTitles(page).nth(0)).toHaveText(title('B'))
  await expect(allTileTitles(page).nth(1)).toHaveText(title('A'))
  const box = await allTiles(page).nth(1).locator('.tile-title').boundingBox()
  expect(box).not.toBeNull()
  const at = { x: box!.x + 12, y: box!.y + box!.height / 2 }
  await page.mouse.move(at.x, at.y)
  // From here the page's clock moves only when the test says.
  await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 1000)

  await publish(svc, `${tag}c`, 'checks', title('C'))
  await expect(allTileTitles(page).nth(0)).toHaveText(title('C'))
  const moved = allTiles(page).nth(1)
  await expect(moved.locator('.tile-title')).toHaveText(title('B'))
  // Let the slide itself finish on screen; the page's clock stands still meanwhile.
  await expect.poll(() => moved.evaluate((el) => el.getAnimations().length)).toBe(0)
  const under = () =>
    page.evaluate(([x, y]) => document.elementFromPoint(x!, y!)?.closest('.page-tile')?.querySelector('.tile-title')?.textContent, [
      at.x,
      at.y,
    ])
  expect(await under()).toBe(title('B'))

  // 100 ms after it stopped: a click on its title does nothing.
  await page.clock.runFor(moveMs + 100)
  await page.mouse.click(at.x, at.y)
  await page.waitForTimeout(200)
  expect(page.url()).toBe(`${svc.origin}/`)
  // 200 ms after: nor does its Pin.
  await page.clock.runFor(100)
  const pinBox = await moved.getByRole('button', { name: `Pin ${title('B')}`, exact: true }).boundingBox()
  expect(pinBox).not.toBeNull()
  await page.mouse.click(pinBox!.x + pinBox!.width / 2, pinBox!.y + pinBox!.height / 2)
  await page.waitForTimeout(200)
  expect(puts).toHaveLength(0)
  await expect(moved.getByRole('button', { name: `Pin ${title('B')}`, exact: true })).toHaveAttribute('aria-pressed', 'false')
  expect(page.url()).toBe(`${svc.origin}/`)
  // 400 ms after: its title opens the page.
  await page.clock.runFor(200)
  await page.mouse.click(at.x, at.y)
  await expect(page).toHaveURL(`${svc.origin}/pages/${tag}b`)
  await page.clock.resume()
}

test('click_on_a_card_that_just_moved_does_nothing', async ({ page }) => {
  const puts: Request[] = []
  page.on('request', (r) => {
    if (r.method() === 'PUT') puts.push(r)
  })
  await startInCards(page)
  await page.clock.install()
  await publish(svc, 'na', 'checks', 'Guard n A')
  await publish(svc, 'nb', 'checks', 'Guard n B')
  await pair(page, svc)
  await clickAfterMove(page, 'n', 200, puts)

  // The same with reduced motion: the guard still lasts 300 ms.
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await publish(svc, 'ra', 'checks', 'Guard r A')
  await publish(svc, 'rb', 'checks', 'Guard r B')
  await page.goto(`${svc.origin}/`)
  await clickAfterMove(page, 'r', 0, puts)
})

test('tooltip_never_opens_from_a_card_sliding_under_the_pointer', async ({ page }) => {
  await publish(svc, 'ta', 'checks', 'Tip A')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Tip A'])

  // The pointer rests where the second card's agent dot will be: one card and the gap to the right.
  const first = allTiles(page).first()
  const tile = await first.boundingBox()
  const dot = await first.locator('.tile-agent').boundingBox()
  const gap = await allSection(page).getByRole('list').evaluate((el) => parseFloat(getComputedStyle(el).columnGap))
  expect(tile && dot && gap > 0).toBeTruthy()
  const at = { x: dot!.x + dot!.width / 2 + tile!.width + gap, y: dot!.y + dot!.height / 2 }
  await page.mouse.move(at.x, at.y)
  await page.waitForTimeout(400)
  await expect(page.locator('.tip')).toHaveCount(0)

  // A new card comes first: Tip A's card slides in under the pointer.
  await publish(svc, 'tb', 'checks', 'Tip B')
  await expect(allTileTitles(page)).toHaveText(['Tip B', 'Tip A'])
  await expect.poll(() => page.evaluate(([x, y]) => !!document.elementFromPoint(x!, y!)?.closest('.tile-agent'), [at.x, at.y])).toBe(true)
  await page.waitForTimeout(800)
  await expect(page.locator('.tip')).toHaveCount(0)

  // The pointer moves: now the rest starts, and the tooltip shows.
  await page.mouse.move(at.x + 2, at.y + 1)
  await expect(allTiles(page).nth(1).locator('.tile-agent .tip')).toBeVisible()
})

test('grid_changes_never_open_or_focus', async ({ page, context }) => {
  await publish(svc, 'na', 'checks', 'Never A')
  await publish(svc, 'nb', 'checks', 'Never B')
  await publish(svc, 'nc', 'checks', 'Never C')
  await publish(svc, 'nd', 'checks', 'Never D')
  await countScrollCalls(page)
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Never D', 'Never C', 'Never B', 'Never A'])
  const other = await context.newPage()
  await other.goto(`${svc.origin}/`)
  await expect(allTiles(other)).toHaveCount(4)

  // Focus and caret in the search box, the pointer on the grid.
  const box = main(page).getByRole('searchbox', { name: 'Search pages' })
  await box.focus()
  await box.pressSequentially('Never')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowLeft')
  await allTiles(page).nth(1).locator('.tile-meta').hover()
  await resetScrollCalls(page)

  // An agent publishes a page, another is deleted, and a third is pinned in a second tab.
  await publish(svc, 'ne', 'checks', 'Never E')
  expect((await cli(svc, 'delete', 'nb', '--session', SESSION)).code).toBe(0)
  await pin(other, 'na', true)
  await expect(allTileTitles(page)).toHaveText(['Never A', 'Never E', 'Never D', 'Never C'])
  await page.waitForTimeout(500)

  // The finder is a dialog: open, it would match too.
  await expect(page.locator('dialog[open], .page-card, .tip')).toHaveCount(0)
  await expect(box).toBeFocused()
  expect(
    await box.evaluate((el) => {
      const input = el as HTMLInputElement
      return [input.selectionStart, input.selectionEnd]
    }),
  ).toEqual([3, 3])
  expect(await scrollCalls(page)).toBe(0)
  expect(page.url()).toBe(`${svc.origin}/?q=Never`)
})

test('click_focus_repair_never_scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 500 })
  await publishChecks(24)
  await startInCards(page)
  await pair(page, svc)
  await pin(page, 'p20', true)
  await expect(allTileTitles(page).first()).toHaveText('Page 20')
  await settle(page)

  // A mouse click on its Pin unpins it: it goes back to the fifth place, focus on its Pin.
  const pin20 = tileOf(page, 'Page 20').getByRole('button', { name: 'Pin Page 20', exact: true })
  await pin20.click()
  await expect(allTileTitles(page).nth(4)).toHaveText('Page 20')
  await expect(pin20).toBeFocused()
  await settle(page)

  // Scrolled down by the wheel, past its row: the cards in view sit after it, so none of them moves.
  await page.mouse.move(640, 300)
  await page.mouse.wheel(0, 1300)
  await expect.poll(() => scrollY(page)).toBeGreaterThan(1000)
  await page.waitForTimeout(300)
  const y = await scrollY(page)

  // Its agent publishes it again: the card moves to the top, the view stays put, focus stays on its Pin.
  await publish(svc, 'p20', 'checks', 'Page 20')
  await expect(allTileTitles(page).first()).toHaveText('Page 20')
  await page.waitForTimeout(400)
  expect(await scrollY(page)).toBe(y)
  await expect(pin20).toBeFocused()
})

test('mouse_opened_confirm_holds_the_grid', async ({ page }) => {
  await publish(svc, 'da', 'checks', 'Dialog A')
  await publish(svc, 'db', 'checks', 'Dialog B')
  await publish(svc, 'dc', 'checks', 'Dialog C')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Dialog C', 'Dialog B', 'Dialog A'])

  // A mouse click on a card's Delete opens the confirm: the grid holds behind it.
  await tileOf(page, 'Dialog B').getByRole('button', { name: 'Delete Dialog B', exact: true }).click()
  await expect(deleteStep(page)).toBeVisible()
  const before = await tilePlaces(page)
  await publish(svc, 'dd', 'checks', 'Dialog D')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await page.waitForTimeout(300)
  expect(await tilePlaces(page)).toEqual(before)

  // Cancel: the confirm closes and the change applies.
  await deleteStep(page).getByRole('button', { name: 'Cancel', exact: true }).click()
  await expect(deleteStep(page)).toHaveCount(0)
  await expect(allTileTitles(page)).toHaveText(['Dialog D', 'Dialog C', 'Dialog B', 'Dialog A'])
  await expect(changesLine(page)).toHaveCount(0)
})

test('keyboard_focus_leaving_the_grid_releases_it', async ({ page }) => {
  await publish(svc, 'ka', 'checks', 'Key A')
  await publish(svc, 'kb', 'checks', 'Key B')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Key B', 'Key A'])
  await away(page)

  // Keyboard focus on the first card's Pin holds the grid.
  await layoutButton(page, 'Cards').focus()
  await tabTo(page, 'Pin Key B')
  await publish(svc, 'kc', 'checks', 'Key C')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()
  await expect(allTileTitles(page)).toHaveText(['Key B', 'Key A'])

  // Shift+Tab back out of the grid to the toolbar: the change applies.
  for (let i = 0; i < 10 && (await heldList(page).evaluate((el) => el.contains(document.activeElement))); i += 1) {
    await page.keyboard.press('Shift+Tab')
  }
  expect(await heldList(page).evaluate((el) => el.contains(document.activeElement))).toBe(false)
  await expect(allTileTitles(page)).toHaveText(['Key C', 'Key B', 'Key A'])
  await expect(changesLine(page)).toHaveCount(0)
})

test('leaving_cards_stay_at_their_own_last_box', async ({ page }) => {
  await publishChecks(6)
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Page 06', 'Page 05', 'Page 04', 'Page 03', 'Page 02', 'Page 01'])
  await away(page)

  // Keyboard focus holds the grid while two cards apart are deleted: both grey in place.
  await layoutButton(page, 'Cards').focus()
  await tabTo(page, 'Pin Page 06')
  expect((await cli(svc, 'delete', 'p05', '--session', SESSION)).code).toBe(0)
  expect((await cli(svc, 'delete', 'p02', '--session', SESSION)).code).toBe(0)
  await expect(heldList(page).getByText('2 changes waiting', { exact: true })).toBeVisible()
  const last = Object.fromEntries(
    await allTiles(page).evaluateAll((els) =>
      els.map((el) => {
        const r = el.getBoundingClientRect()
        return [el.querySelector('.tile-title')?.textContent ?? '', `${Math.round(r.left + window.scrollX)},${Math.round(r.top + window.scrollY)}`] as const
      }),
    ),
  )

  // Every frame of their fade, each leaving card sits at its own last box (page coordinates).
  await page.evaluate(() => {
    const w = window as unknown as { __aoLeaving: string[] }
    w.__aoLeaving = []
    const tick = () => {
      for (const el of Array.from(document.querySelectorAll('.page-tile.tile-leave-active'))) {
        const r = el.getBoundingClientRect()
        w.__aoLeaving.push(`${el.querySelector('.tile-title')?.textContent ?? ''} ${Math.round(r.left + window.scrollX)},${Math.round(r.top + window.scrollY)}`)
      }
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
  await showNow(page).click()
  await expect(allTileTitles(page)).toHaveText(['Page 06', 'Page 04', 'Page 03', 'Page 01'])
  await page.waitForTimeout(300)
  const seen = await page.evaluate(() => (window as unknown as { __aoLeaving: string[] }).__aoLeaving)
  for (const title of ['Page 05', 'Page 02']) expect(seen.filter((s) => s.startsWith(`${title} `)).length).toBeGreaterThan(0)
  expect(seen.filter((s) => s !== `${s.slice(0, 7)} ${last[s.slice(0, 7)]}`)).toEqual([])
})

test('releasing_a_keyboard_hold_by_mouse_never_scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 500 })
  // No slide: the moved card is drawn at its new place at once, where focus would scroll to.
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await publishChecks(24)
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page).first()).toHaveText('Page 24')
  await away(page)

  // Keyboard focus on the first card holds the grid; Page 20's agent publishes it again.
  await layoutButton(page, 'Cards').focus()
  await tabTo(page, 'Pin Page 24')
  await publish(svc, 'p20', 'checks', 'Page 20')
  await expect(heldList(page).getByText('1 change waiting', { exact: true })).toBeVisible()

  // Scrolled down so Page 20's Pin shows and the top row doesn't.
  const pin20 = tileOf(page, 'Page 20').getByRole('button', { name: 'Pin Page 20', exact: true })
  const docY = await pin20.evaluate((el) => el.getBoundingClientRect().top + window.scrollY)
  await page.mouse.move(640, 300)
  await page.mouse.wheel(0, docY - 200)
  await expect.poll(() => scrollY(page)).toBeGreaterThan(300)
  await page.waitForTimeout(300)
  const y = await scrollY(page)
  const box = await pin20.boundingBox()
  expect(box && box.y > 0 && box.y < 500).toBeTruthy()

  // A mouse click on that Pin ends the hold: its card moves to the top, the view stays put.
  await page.mouse.click(box!.x + box!.width / 2, box!.y + box!.height / 2)
  await expect(allTileTitles(page).first()).toHaveText('Page 20')
  await page.waitForTimeout(400)
  expect(await scrollY(page)).toBe(y)
})

// Open a card's session (add-open-in-claude): an icon button before Pin.

const DESK = 'e2e-desk'
const OPEN_LINE = 'open location "claude://claude.ai/epitaxy/local_e2e-card"'
const deskReports = () => hook(svc, DESK, 'start', undefined, undefined, 'local_e2e-card')

test('taken_over_card_keeps_focus_on_its_open_button', async ({ page }) => {
  await deskReports()
  await publish(svc, 'desk', 'checks', 'Changes Hands', {}, undefined, DESK)
  await startInCards(page)
  await pair(page, svc)
  const tile = tileOf(page, 'Changes Hands')
  const open = tile.locator('[data-role="open"]')
  await open.focus()
  await publish(svc, 'desk', 'checks', 'Changes Hands', {}, undefined, 'e2e-terminal')
  await expect(open).toHaveAttribute('aria-disabled', 'true')
  await expect(open).toBeFocused()
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(opened(svc)).toEqual([])

  await page.keyboard.press('Tab')
  await expect(tile.getByRole('button', { name: 'Pin Changes Hands', exact: true })).toBeFocused()
  await expect(open).toHaveCount(0)
})

test('taken_over_card_that_moves_keeps_a_clicks_focus', async ({ page }) => {
  await deskReports()
  await publish(svc, 'desk', 'checks', 'Changes Hands', {}, undefined, DESK)
  await publish(svc, 'other', 'checks', 'Other Page')
  await startInCards(page)
  await pair(page, svc)
  await expect(allTileTitles(page)).toHaveText(['Other Page', 'Changes Hands'])
  await settle(page)
  const open = tileOf(page, 'Changes Hands').locator('[data-role="open"]')
  await open.click()
  await expect.poll(() => opened(svc)).toEqual([OPEN_LINE])

  // A click doesn't hold the grid, so the takeover moves the card first.
  await publish(svc, 'desk', 'checks', 'Changes Hands', {}, undefined, 'e2e-terminal')
  await expect(allTileTitles(page)).toHaveText(['Changes Hands', 'Other Page'])
  await expect(open).toHaveAttribute('aria-disabled', 'true')
  await expect(open).toBeFocused()

  await page.keyboard.press('Tab')
  await expect(open).toHaveCount(0)
})

test('card_opens_the_session', async ({ page }) => {
  await deskReports()
  await publish(svc, 'term', 'checks', 'From a Terminal')
  await publish(svc, 'desk', 'checks', 'From the Desktop', {}, undefined, DESK)
  await listen(svc)
  await listen(svc, DESK)
  await startInCards(page)
  await pair(page, svc)
  const tile = tileOf(page, 'From the Desktop')
  const open = tile.getByRole('button', { name: 'Open in Claude: From the Desktop', exact: true })
  await expect(open).toBeVisible()
  await settle(page)
  await open.hover()
  await expect(tile.locator('.tip')).toHaveText(['Open in Claude'])

  await open.click()
  await expect.poll(() => opened(svc)).toEqual([OPEN_LINE])
  await expect(open).toBeFocused()
  await expect(tile.getByRole('alert')).toHaveCount(0)
  await expect(anyCard(page)).toHaveCount(0)
  expect(page.url()).toBe(`${svc.origin}/`)

  // A failure shows in the card's own line; the next press clears it.
  failOpening(svc, true)
  await open.click()
  await expect(tile.getByRole('alert')).toHaveText('Not opened (open_failed)')
  await expect(open).toBeFocused()
  failOpening(svc, false)
  await open.click()
  await expect.poll(() => opened(svc)).toHaveLength(3)
  await expect(tile.getByRole('alert')).toHaveCount(0)

  // A terminal session's card has no button, and its Pin, Delete and agent dot sit where the other's do.
  const terminal = tileOf(page, 'From a Terminal')
  await expect(terminal.locator('[data-role="open"]')).toHaveCount(0)
  const places = (t: Locator) =>
    t.evaluate((el) =>
      ['.tile-agent .dot', '[data-role="pin"]', '[data-role="delete"]'].map(
        (sel) => el.querySelector(sel)!.getBoundingClientRect().left - el.getBoundingClientRect().left,
      ),
    )
  const [withOpen, without] = [await places(tile), await places(terminal)]
  withOpen.forEach((left, i) => expect(Math.abs(left - without[i]!)).toBeLessThanOrEqual(0.5))
})

test('narrowest_card_footer_fits_three_buttons', async ({ page }) => {
  // One 19 rem column: the window less the main column's side padding.
  await page.setViewportSize({ width: 304 + 48, height: 800 })
  await deskReports()
  await publish(svc, 'ask', 'options', 'Asks You', OPTIONS, undefined, DESK)
  await startInCards(page)
  await pair(page, svc)
  const tile = tileOf(page, 'Asks You')
  await expect(tile.locator('[data-role="open"]')).toBeVisible()

  const at = await tile.evaluate((el) => {
    const box = (e: Element) => {
      const { left, right, top, bottom, width } = e.getBoundingClientRect()
      return { left, right, top, bottom, width }
    }
    const footer = el.querySelector('.tile-footer')!
    const parts = ['.tile-type', '.tile-state .tag', '.tile-agent', '[data-role="open"]', '[data-role="pin"]', '[data-role="delete"]']
    return {
      card: box(el),
      footer: { ...box(footer), overflows: footer.scrollWidth > footer.clientWidth },
      parts: parts.map((sel) => ({ sel, ...box(footer.querySelector(sel)!) })),
    }
  })
  expect(at.card.width).toBe(304)
  expect(at.footer.overflows).toBe(false)
  // In order from the left, each ending before the next starts, all inside the footer.
  let end = at.footer.left
  for (const part of at.parts) {
    expect(part.left, part.sel).toBeGreaterThanOrEqual(end - 0.5)
    end = part.right
  }
  expect(end).toBeLessThanOrEqual(at.footer.right + 0.5)
  for (const button of at.parts.slice(3)) expect(button.width, button.sel).toBe(32)
  // The agent's tooltip answers its own 1.75 rem, not the space beside it.
  expect(at.parts[2]!.width).toBe(28)
})
