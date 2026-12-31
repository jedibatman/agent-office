import { type Locator, type Page, expect, test } from '@playwright/test'
import {
  SESSION,
  type Service,
  cli,
  commentControl,
  hook,
  newWebApp,
  pair,
  publish,
  publishFixture,
  fixture,
  reply,
  selectInReport,
  startService,
  stopService,
  watchForScript,
} from './harness'

// The top bar stays in view (reload-after-update D2; browser-ui: The Top Bar
// Stays in View, Nothing Is Left Behind the Top Bar): it is above whatever
// opens over the page but a dialog, and nothing is placed, scrolled to or
// focused behind it. The scenarios that name the update bar run once without
// it and once with it; its own are in `update.spec.ts`.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  await hook(svc, SESSION, 'start')
})

test.afterEach(async () => {
  await stopService(svc)
})

interface Edges {
  left: number
  top: number
  right: number
  bottom: number
}

const bar = (page: Page) => page.getByRole('banner')
/** The top bar, and the update bar under it while it shows. */
const block = (page: Page) => page.locator('.pinned-top')
const updateBar = (page: Page) => page.getByRole('region', { name: 'Update', exact: true })
/** Where the window starts for what isn't pinned. */
const under = async (page: Page) => (await edges(block(page))).bottom
const barLinks = (page: Page) => bar(page).getByRole('link')
const main = (page: Page) => page.getByRole('main')
const pinnedCard = (page: Page) => page.getByRole('dialog', { name: /^Thread: / })
const composeBox = (page: Page) => page.getByRole('form', { name: 'Comment on the Report' })
const pageCard = (page: Page) => page.getByRole('dialog', { name: /: details$/ })
const finder = (page: Page) => page.getByRole('dialog', { name: 'Find a page' })
const indexRow = (page: Page, text: string) => page.locator('.comment-index [data-comment-thread]').filter({ hasText: text })
const pill = (page: Page) => page.locator('.reply-pill')
const pillShow = (page: Page) => page.getByRole('button', { name: "Show the agent's reply", exact: true })
const messageBox = (page: Page) => page.getByRole('textbox', { name: 'Message', exact: true })

const FILLER = Array.from({ length: 40 }, (_, i) => `Filler paragraph ${i + 1} keeps the end of the page far below.`).join('\n\n')
const OPTIONS = {
  questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
}

/** Two frames, in which the page places what has moved. */
const frames = (page: Page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))

/** Where `loc` is in the window, once its opening animation is over. */
async function edges(loc: Locator): Promise<Edges> {
  await loc.evaluate((el) => Promise.allSettled(el.getAnimations().map((a) => a.finished)).then(() => undefined))
  return loc.evaluate((el) => {
    const { left, top, right, bottom } = el.getBoundingClientRect()
    return { left, top, right, bottom }
  })
}

const scrollTo = async (page: Page, y: number) => {
  await page.evaluate((top) => window.scrollTo({ top, behavior: 'instant' }), y)
  await frames(page)
}
const scrollBy = async (page: Page, dy: number) => scrollTo(page, (await page.evaluate(() => window.scrollY)) + dy)

/** Opens a report with `body`. */
async function openReport(page: Page, body: string): Promise<void> {
  await publish(svc, 'rep', 'report', 'Long Report', { format: 'markdown', body })
  await pair(page, svc, '/pages/rep')
  await expect(page.locator('.report-host')).toContainText(body.slice(0, 12))
}

/** Where `text`, in the report, is in the window. */
function textRect(page: Page, text: string): Promise<Edges> {
  return page.evaluate((wanted) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const at = (node.nodeValue ?? '').indexOf(wanted)
      if (at < 0) continue
      const range = document.createRange()
      range.setStart(node, at)
      range.setEnd(node, at + wanted.length)
      const { left, top, right, bottom } = range.getBoundingClientRect()
      return { left, top, right, bottom }
    }
    throw new Error(`text not found: ${wanted}`)
  }, text)
}

/** Scrolls so that the top of `text` is `top` px down the window. */
const bringTo = async (page: Page, text: string, top: number) => scrollBy(page, (await textRect(page, text)).top - top)

async function clickText(page: Page, text: string): Promise<void> {
  const r = await textRect(page, text)
  await page.mouse.move((r.left + r.right) / 2, (r.top + r.bottom) / 2, { steps: 4 })
  await page.mouse.down()
  await page.mouse.up()
}

/** Selects `quote` and opens the compose box on it. */
async function compose(page: Page, quote: string): Promise<Locator> {
  await selectInReport(page, quote)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(composeBox(page).getByRole('textbox', { name: 'Comment' })).toBeFocused()
  return composeBox(page)
}

/** Scrolls to `quote` and comments on it, leaving its thread closed. */
async function commentOn(page: Page, quote: string, text: string): Promise<void> {
  await bringTo(page, quote, 200)
  const box = await compose(page, quote)
  await page.keyboard.type(text)
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(pinnedCard(page)).toContainText(text)
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page)).toHaveCount(0)
  await expect(indexRow(page, text)).toHaveCount(1)
  // A click on words that are still selected only clears the selection.
  await page.evaluate(() => document.getSelection()?.removeAllRanges())
  await frames(page)
}

/** The ids of the comments and messages the agent hasn't taken yet, oldest first. */
async function take(): Promise<string[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((l) => l.trim() !== '')
    .map((l) => (JSON.parse(l) as { id: string }).id)
}

/** The bar is whole at the window's top, edge to edge, and nothing is drawn over it. */
async function expectBarOnTop(page: Page, where: string): Promise<void> {
  const seen = await bar(page).evaluate((el) => {
    const { left, top, right, bottom } = el.getBoundingClientRect()
    const covered: string[] = []
    for (let x = left + 2; x < right; x += 20) {
      for (const y of [top + 2, (top + bottom) / 2, bottom - 2]) {
        const at = document.elementFromPoint(x, y)
        if (!at || !el.contains(at)) covered.push(`${at?.className ?? 'nothing'} at ${Math.round(x)}, ${Math.round(y)}`)
      }
    }
    return { left, top, right, width: document.documentElement.clientWidth, covered: covered.slice(0, 3) }
  })
  expect(seen, where).toEqual({ left: 0, top: 0, right: seen.width, width: seen.width, covered: [] })
}

/** Whether something is drawn over part of the bar. */
const barIsCovered = (page: Page) =>
  bar(page).evaluate((el) => {
    const { right, height } = el.getBoundingClientRect()
    return Array.from({ length: Math.floor(right / 20) }, (_, i) => document.elementFromPoint(i * 20 + 2, height / 2)).some((at) => !el.contains(at))
  })

/** Every control in the bar takes a press where it is. */
async function expectBarPressable(page: Page): Promise<void> {
  await expect(barLinks(page)).toHaveCount(4)
  for (const link of await barLinks(page).all()) await link.click({ trial: true })
}

/** `loc` is wholly in the window, below the bar. */
async function expectClear(page: Page, loc: Locator, what: string): Promise<void> {
  const top = await under(page)
  // A smooth scroll takes a moment.
  await expect.poll(async () => (await edges(loc)).top, `${what}: top`).toBeGreaterThanOrEqual(top)
  expect((await edges(loc)).bottom, `${what}: bottom`).toBeLessThanOrEqual(page.viewportSize()!.height)
}

/**
 * A scenario of what is clear of the pinned bars, run with the top bar alone, then with the update bar too: there
 * every load of the page is out of date. `loaded` waits, after each load, for the bars to be there.
 */
function clearOfTheBars(name: string, scenario: (page: Page, loaded: () => Promise<void>) => Promise<void>): void {
  test(name, async ({ page }) => {
    await scenario(page, async () => {
      expect(await under(page)).toBe(53)
    })
  })
  test(`${name}_and_the_update_bar`, async ({ page, context }) => {
    await newWebApp(context, svc, 'checks')
    await scenario(page, async () => {
      await expect(updateBar(page)).toBeVisible()
      await frames(page)
      expect(await under(page)).toBeGreaterThan(53 + 30)
    })
  })
}

// 1280 by 1024 px at 400% zoom.
clearOfTheBars('text_boxes_stay_in_view_in_a_low_window', async (page, loaded) => {
  await openReport(page, `${FILLER}\n\nThe phrase to note is here.\n\n${FILLER}`)
  await page.setViewportSize({ width: 320, height: 256 })
  await loaded()
  const updated = (await updateBar(page).count()) > 0
  await page.locator('.page-head .message').click()
  await expect(messageBox(page)).toBeFocused()
  await expectClear(page, messageBox(page), 'Message')
  // Typing brings up the update bar's warning.
  await page.keyboard.type('H')
  await frames(page)
  await expectClear(page, messageBox(page), 'Message, typed in')
  if (updated) {
    // The low window's bar still says what happened, what may be lost and what to press.
    await expect(updateBar(page).getByText('Agent Office was updated.')).toBeVisible()
    await expect(updateBar(page).getByText("Text you typed and haven't sent may be lost.")).toBeVisible()
    await expect(updateBar(page).getByRole('button', { name: 'Reload', exact: true })).toBeInViewport({ ratio: 1 })
    await expect(updateBar(page).getByText('Reload to use the new version.')).toBeHidden()
  }

  await page.setViewportSize({ width: 320, height: 600 })
  await bringTo(page, 'phrase to note', 200)
  await selectInReport(page, 'phrase to note')
  await expect(commentControl(page)).toBeVisible()
  await page.setViewportSize({ width: 320, height: 256 })
  await bringTo(page, 'phrase to note', (await under(page)) + 10)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const box = composeBox(page).getByRole('textbox', { name: 'Comment' })
  await expect(box).toBeFocused()
  // The sheet slides in.
  await edges(page.locator('.comment-sheet'))
  await expectClear(page, box, 'a new comment')
  await page.keyboard.type('H')
  await frames(page)
  await expectClear(page, box, 'a new comment, typed in')
})

/** Opens a popover over the top of the window, as a card scrolled there would be. */
async function coverTheTop(page: Page): Promise<void> {
  await page.evaluate(() => {
    const pop = document.createElement('div')
    pop.className = 'test-popover'
    pop.setAttribute('popover', 'manual')
    Object.assign(pop.style, { inset: '0 0 auto', width: '100%', height: '80px', margin: '0' })
    document.body.append(pop)
    pop.showPopover()
  })
  await frames(page)
}

test('top_bar_stays_in_view_as_you_scroll', async ({ page }) => {
  for (let i = 1; i <= 12; i++) await publish(svc, `p${i}`, 'checks', `Page ${i}`)
  await openReport(page, FILLER)
  const views: [string, Locator][] = [
    ['/pages/rep', page.locator('.report-host')],
    ['/', main(page).getByRole('link', { name: 'Page 12', exact: true })],
    ['/settings', page.getByRole('heading', { name: 'Settings', level: 1 })],
  ]
  for (const width of [320, 375, 1000]) {
    await page.setViewportSize({ width, height: 300 })
    for (const [path, shown] of views) {
      await page.goto(`${svc.origin}${path}`)
      await expect(shown).toBeVisible()
      await frames(page)
      await scrollTo(page, 100_000)
      expect(await page.evaluate(() => window.scrollY), `${path} at ${width} scrolls`).toBeGreaterThan(60)
      await expectBarOnTop(page, `${path} at ${width}`)
      await expectBarPressable(page)
    }
    await barLinks(page).filter({ hasText: 'Waiting on You' }).click()
    await expect(page).toHaveURL(`${svc.origin}/waiting`)
  }
})

test('top_bar_covers_nothing_at_the_top_and_prints_once', async ({ page }) => {
  await openReport(page, FILLER)
  expect(await under(page)).toBe(53)
  expect((await edges(page.locator('.page-head'))).top, 'the page starts where it did').toBe(53 + 24)
  // On paper it is on the first page alone: at the top of the page, not of each window.
  await scrollTo(page, 600)
  await page.emulateMedia({ media: 'print' })
  expect((await edges(bar(page))).top).toBe(-600)
})

test('top_bar_shows_over_open_cards', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await openReport(page, `${FILLER}\n\nThe pinned phrase is here.\n\n${FILLER}`)
  await commentOn(page, 'pinned phrase', 'About it.')

  /** Scrolls `loc` until the bar lies across its upper part. */
  const reach = async (loc: Locator, what: string) => {
    await scrollBy(page, (await edges(loc)).top - 10)
    const at = await edges(loc)
    expect([at.top < 53, at.bottom > 53], `${what} reaches the bar`).toEqual([true, true])
    await expectBarOnTop(page, what)
    await expectBarPressable(page)
  }
  await clickText(page, 'pinned phrase')
  await expect(pinnedCard(page)).toBeVisible()
  await reach(pinnedCard(page), 'a thread')
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page)).toHaveCount(0)
  await bringTo(page, 'pinned phrase', 300)
  await reach(await compose(page, 'Filler paragraph 40'), 'a compose box')

  // A preview keeps below the bar and closes on a scroll, so it is put there by hand.
  await page.goto(`${svc.origin}/`)
  await main(page).locator('.row', { hasText: 'Pick a Database' }).last().locator('.row-age').hover()
  await expect(pageCard(page)).toBeVisible()
  await pageCard(page).evaluate((el) => {
    el.style.inset = '0 0 auto auto'
  })
  await frames(page)
  await expectBarOnTop(page, 'a page preview')
  await expectBarPressable(page)
  expect(await problems()).toEqual([])
})

test('top_bar_returns_after_a_dialog', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc, '/')
  await page.getByRole('link', { name: 'Pick a Database', exact: true }).first().click()
  await expect(page.locator('.page-head h1')).toBeVisible()
  const deleteStep = page.getByRole('alertdialog', { name: 'Delete this page?' })
  const openDelete = async () => {
    // By script: a press would take focus from the bar before the dialog opens.
    await page.locator('.page-head .delete').evaluate((el: HTMLElement) => el.click())
    await expect(deleteStep).toBeVisible()
  }

  // A card opened before the dialog, with focus in the bar, so the bar is still under it.
  await barLinks(page).first().focus()
  await coverTheTop(page)
  expect(await barIsCovered(page), 'put off while focus is in the bar').toBe(true)
  await openDelete()
  // Nor is it raised over the dialog, whose buttons work.
  expect(await barIsCovered(page), 'put off while a dialog is open').toBe(true)
  await deleteStep.getByRole('button', { name: 'Cancel', exact: true }).click()
  await expect(deleteStep).toHaveCount(0)
  await page.locator('.page-head h1').click()
  await expectBarOnTop(page, 'after the dialog')

  // The finder, and a card that opens while it is up.
  await page.keyboard.press('ControlOrMeta+k')
  await expect(finder(page)).toBeVisible()
  await coverTheTop(page)
  expect(await barIsCovered(page)).toBe(true)
  await finder(page).getByRole('combobox').fill('Pick')
  await page.keyboard.press('Escape')
  await expect(finder(page)).toBeHidden()
  await frames(page)
  await expectBarOnTop(page, 'after the finder')

  // A dialog that goes with a screen change closes without saying so.
  await openDelete()
  await coverTheTop(page)
  expect(await barIsCovered(page)).toBe(true)
  await page.goBack()
  await expect(page).toHaveURL(`${svc.origin}/`)
  await expect(deleteStep).toHaveCount(0)
  await frames(page)
  await expectBarOnTop(page, 'after a screen change')
})

test('top_bar_keeps_focus_when_a_card_opens', async ({ page }) => {
  await publish(svc, 'pick', 'options', 'Pick a Database', OPTIONS)
  await pair(page, svc, '/')
  const link = barLinks(page).last()
  await link.focus()
  await link.evaluate((el) => el.addEventListener('blur', () => el.setAttribute('data-left', ''), { once: true }))
  await main(page).locator('.row', { hasText: 'Pick a Database' }).last().locator('.row-age').hover()
  await expect(pageCard(page)).toBeVisible()
  await pageCard(page).evaluate((el) => {
    el.style.inset = '0 0 auto auto'
  })
  await frames(page)
  await expect(link).toBeFocused()
  await expect(link).not.toHaveAttribute('data-left')
  expect(await barIsCovered(page)).toBe(true)
  await page.keyboard.press('Tab')
  await expect(link).not.toBeFocused()
  await expect(pageCard(page)).toBeVisible()
  await expectBarOnTop(page, 'once focus has left')
})

test('click_on_the_top_bar_closes_a_thread', async ({ page }) => {
  await openReport(page, `The pinned phrase is here.\n\n${FILLER}`)
  await commentOn(page, 'pinned phrase', 'About it.')
  await clickText(page, 'pinned phrase')
  await expect(pinnedCard(page)).toBeVisible()
  await page.mouse.click(900, 26)
  await expect(pinnedCard(page)).toHaveCount(0)
  // Escape with focus in the bar closes it too, as from anywhere else on the page.
  await clickText(page, 'pinned phrase')
  await expect(pinnedCard(page)).toBeVisible()
  await barLinks(page).first().focus()
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page)).toHaveCount(0)
})

test('selecting_up_to_the_top_bar_keeps_the_selection', async ({ page }) => {
  const long = 'and says enough about it to run on over most of the line it is on'
  await publish(svc, 'many', 'options', 'Many Questions', {
    questions: Array.from({ length: 30 }, (_, i) => ({ ...OPTIONS.questions[0], id: `q${i}`, title: `Question ${i + 1}`, why: `Reason ${i + 1} ${long}.` })),
  })
  await openReport(page, Array.from({ length: 60 }, (_, i) => `Paragraph ${i + 1} ${long}.`).join('\n\n'))
  await page.setViewportSize({ width: 1280, height: 600 })
  for (const id of ['rep', 'many']) {
    await page.goto(`${svc.origin}/pages/${id}`)
    await expect(page.locator('.page-head h1')).toBeVisible()
    await expect(page.locator('article')).toContainText(long)
    await scrollTo(page, 1200)
    await page.mouse.move(400, 180)
    await page.mouse.down()
    await page.mouse.move(380, 48, { steps: 12 })
    await page.mouse.up()
    await expect(commentControl(page), id).toBeVisible()
    const top = await page.evaluate(() => {
      const root = document.querySelector('.report-host')?.shadowRoot
      const at = document.getSelection()?.getComposedRanges({ shadowRoots: root ? [root] : [] })[0]
      if (!at) throw new Error('no selection')
      const range = document.createRange()
      range.setStart(at.startContainer, at.startOffset)
      range.setEnd(at.endContainer, at.endOffset)
      return range.getBoundingClientRect().top
    })
    // Where the drag ended, give or take a line and the space between two.
    expect(Math.abs(top - 48), `${id}: the selection starts at ${top}`).toBeLessThan(60)
  }
})

clearOfTheBars('focus_stops_below_the_top_bar', async (page, loaded) => {
  await publishFixture(svc, 'plan', fixture('plan'))
  await publishFixture(svc, 'blk', fixture('blocks'))
  const links = Array.from({ length: 30 }, (_, i) => `Paragraph ${i + 1} has [link ${i + 1}](https://example.com/${i + 1}) in it.`).join('\n\n')
  await openReport(page, links)
  await page.setViewportSize({ width: 1000, height: 500 })
  for (const id of ['rep', 'plan', 'blk']) {
    await page.goto(`${svc.origin}/pages/${id}`)
    await expect(page.locator('.page-head h1')).toBeVisible()
    await loaded()
    await messageBox(page).focus()
    let stops = 0
    for (;;) {
      await page.keyboard.press('Shift+Tab')
      const at = await page.evaluate(() => {
        let el = document.activeElement
        while (el?.shadowRoot?.activeElement) el = el.shadowRoot.activeElement
        if (!el || el === document.body || el.closest('.pinned-top')) return undefined
        return { what: el.outerHTML.slice(0, 120), top: el.getBoundingClientRect().top }
      })
      if (!at) break
      stops += 1
      expect(at.top, `${id}: ${at.what}`).toBeGreaterThanOrEqual(await under(page))
    }
    expect(stops, `${id}: stops`).toBeGreaterThan(8)
  }
})

clearOfTheBars('what_is_scrolled_to_stops_below_the_top_bar', async (page, loaded) => {
  await publishFixture(svc, 'blk', fixture('blocks'))
  await openReport(page, `${FILLER}\n\nThe phrase to show is here.\n\n${FILLER}`)
  await loaded()
  await commentOn(page, 'phrase to show', 'About it.')
  await page.setViewportSize({ width: 1000, height: 500 })

  // Message.
  await scrollTo(page, 0)
  await page.locator('.page-head .message').click()
  await expect(messageBox(page)).toBeFocused()
  await expectClear(page, messageBox(page), 'Message')

  // An index row's Show, beside its words and, in a narrower window, with the thread in the sheet.
  for (const width of [1000, 800]) {
    await page.setViewportSize({ width, height: 500 })
    await indexRow(page, 'About it.').getByRole('button', { name: /^Show/ }).click()
    await expect(pinnedCard(page)).toBeVisible()
    const words = await textRect(page, 'phrase to show')
    expect(words.top, `words shown at ${width}`).toBeGreaterThanOrEqual(await under(page))
    // The middle of the room below the bars, or 15% down it above the sheet.
    const middle = (await under(page)) + (500 - (await under(page))) * (width === 1000 ? 0.5 : 0.15)
    expect(Math.abs((words.top + words.bottom) / 2 - middle), `words at ${width}`).toBeLessThanOrEqual(2)
    expect((await edges(pinnedCard(page))).top).toBeGreaterThanOrEqual(await under(page))
    if (width === 800) expect(words.bottom).toBeLessThanOrEqual((await edges(pinnedCard(page))).top)
    await pinnedCard(page).press('Escape')
    await expect(pinnedCard(page)).toHaveCount(0)
  }

  // Show on the reply pill: a message's reply, one that fits in the window and one only just too tall for the room below the bar.
  await page.setViewportSize({ width: 1000, height: 500 })
  await messageBox(page).fill('Which one?')
  await messageBox(page).press('Enter')
  await expect(page.locator('.answers')).toContainText('Which one?')
  const message = (await take()).at(-1)!
  const row = page.locator('.answers [data-reply-id]')
  await scrollTo(page, 0)
  await reply(svc, 'rep', message, 'This one.')
  await pillShow(page).click()
  await expectClear(page, row.first(), 'a reply')
  await expect(pill(page)).toHaveCount(0)
  await scrollTo(page, 0)
  await reply(svc, 'rep', message, Array.from({ length: 12 }, (_, i) => `Line ${i + 1}.`).join('\n\n'))
  await expect(row).toHaveCount(2)
  const tall = await edges(row.last())
  expect(tall.bottom - tall.top).toBeGreaterThan(500 - (await under(page)))
  expect(tall.bottom - tall.top).toBeLessThan(500)
  await pillShow(page).click()
  expect((await edges(row.last())).bottom, 'a tall reply shows its end').toBeLessThanOrEqual(500)

  // Show for a thread whose words are gone, with its row behind the bar: pressed by script, as a press would scroll to it.
  await publish(svc, 'rep', 'report', 'Long Report', { format: 'markdown', body: `${FILLER}\n\nOther words.\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('Other words.')
  const goneRow = indexRow(page, 'About it.')
  await main(page).evaluate((el) => {
    el.style.paddingBottom = '600px'
  })
  await scrollBy(page, (await edges(goneRow)).top - 20)
  expect((await edges(goneRow)).top, 'the row starts behind the bar').toBeLessThan(53)
  await goneRow.getByRole('button', { name: /^Show/ }).evaluate((el: HTMLElement) => el.click())
  await expect(pinnedCard(page)).toBeVisible()
  await expectClear(page, goneRow, 'the row of a thread without its words')

  // Submit with a required input unanswered.
  await page.goto(`${svc.origin}/pages/blk`)
  await expect(page.locator('.page-head h1')).toBeVisible()
  await loaded()
  await page.getByRole('button', { name: 'Send choices' }).click()
  const input = page.locator('.block-input', { hasText: 'Which run do we keep?' })
  await expect(input.getByRole('radio').first()).toBeFocused()
  await expectClear(page, input.locator('.block-input-head'), 'the input to answer')
})

clearOfTheBars('cards_open_below_the_top_bar', async (page, loaded) => {
  const long = `The long phrase starts here ${'and runs on over several lines of the report '.repeat(8)}until it ends.`
  for (let i = 1; i <= 12; i++) await publish(svc, `p${i}`, 'options', `Page ${i}`, OPTIONS)
  await openReport(page, `${FILLER}\n\n${long}\n\nThe short phrase follows.\n\n${FILLER}`)
  await loaded()
  await page.setViewportSize({ width: 1280, height: 500 })
  await commentOn(page, long, 'About the long one.')
  await commentOn(page, 'short phrase', 'About the short one.')
  const below = async (loc: Locator, what: string) => {
    await expect(loc).toBeVisible()
    expect((await edges(loc)).top, what).toBeGreaterThanOrEqual(await under(page))
  }

  // Words whose first line is behind the bar, and words just under it.
  await bringTo(page, long, (await under(page)) - 13)
  await clickText(page, 'until it ends')
  await below(pinnedCard(page), 'a thread on words partly behind the bar')
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page)).toHaveCount(0)
  await bringTo(page, 'short phrase', (await under(page)) + 3)
  await clickText(page, 'short phrase')
  await below(pinnedCard(page), 'a thread')
  await page.keyboard.press('Escape')

  // A hover card above its words, with little room there.
  await page.setViewportSize({ width: 1280, height: 300 })
  await bringTo(page, 'short phrase', 200)
  const words = await textRect(page, 'short phrase')
  await page.mouse.move(words.left + 10, words.top + 10, { steps: 4 })
  await below(page.locator('.thread-card[data-card="preview"]'), 'a hover card')
  await page.mouse.move(5, 200, { steps: 4 })
  await expect(page.locator('.thread-card')).toHaveCount(0)

  // Its words are behind the bar by the time Comment is pressed, from the keyboard.
  await page.setViewportSize({ width: 1280, height: 500 })
  await bringTo(page, 'Filler paragraph 40', 300)
  await selectInReport(page, 'Filler paragraph 40')
  await expect(commentControl(page)).toBeVisible()
  await bringTo(page, 'Filler paragraph 40', -60)
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await below(composeBox(page), 'a compose box')
  await page.keyboard.press('Escape')

  // A preview above its row, held to the room there, and one in a window it fills.
  for (const height of [420, 260]) {
    await page.setViewportSize({ width: 1280, height })
    await page.goto(`${svc.origin}/`)
    const row = main(page).locator('.row', { hasText: 'Page 6' }).last()
    await expect(row).toBeVisible()
    await loaded()
    await scrollBy(page, (await edges(row)).top - (height - 60))
    await row.locator('.row-age').hover()
    await below(pageCard(page), `a preview at ${height}`)
    await page.mouse.move(5, 200)
    await expect(pageCard(page)).toHaveCount(0)
  }

  // The bottom sheet of a small window.
  await page.setViewportSize({ width: 320, height: 400 })
  await page.goto(`${svc.origin}/pages/rep`)
  await expect(indexRow(page, 'About the short one.')).toHaveCount(1)
  await loaded()
  const ids = await take()
  await reply(svc, 'rep', ids.at(-1)!, Array.from({ length: 30 }, (_, i) => `Line ${i + 1}.`).join('\n\n'))
  await indexRow(page, 'About the short one.').getByRole('button', { name: /^Show/ }).click()
  await expect(pinnedCard(page)).toContainText('Line 30.')
  await below(pinnedCard(page), 'the sheet')
  // However low the window.
  await page.setViewportSize({ width: 320, height: Math.round(await under(page)) + 97 })
  await below(pinnedCard(page), 'the sheet in a low window')
})

test('reply_behind_the_top_bar_raises_the_pill', async ({ page }) => {
  await openReport(page, `The carded phrase is here.\n\n${FILLER}`)
  await page.setViewportSize({ width: 1280, height: 500 })
  // In a row: the second reply lands where the first one's space ends, behind the bar.
  await messageBox(page).fill('Which one?')
  await messageBox(page).press('Enter')
  await expect(page.locator('.answers')).toContainText('Which one?')
  const message = (await take()).at(-1)!
  const rows = page.locator('.answers [data-reply-id]')
  await reply(svc, 'rep', message, 'The first answer.')
  await expect(rows).toHaveCount(1)
  await rows.first().scrollIntoViewIfNeeded()
  await expect(pill(page)).toHaveCount(0)
  // Room under it, so that it can be scrolled past the window's top, and stays there as the next one comes.
  await main(page).evaluate((el) => {
    el.style.paddingBottom = '600px'
    document.documentElement.style.overflowAnchor = 'none'
  })
  await scrollBy(page, (await edges(rows.first())).bottom + 18)
  await reply(svc, 'rep', message, 'The second answer.')
  await expect(rows).toHaveCount(2)
  const at = await edges(rows.last())
  expect([at.top > -at.bottom, at.bottom <= 60], `in the window, behind the bar: ${JSON.stringify(at)}`).toEqual([true, true])
  await expect(pill(page)).toContainText('The agent replied')
  // Out from behind it, it is seen.
  await scrollBy(page, -100)
  await expect(pill(page)).toHaveCount(0)

  // In a card.
  await scrollTo(page, 0)
  await commentOn(page, 'carded phrase', 'And this?')
  const comment = (await take()).at(-1)!
  await clickText(page, 'carded phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await scrollBy(page, (await edges(card.locator('.thread-card-foot'))).top)
  await reply(svc, 'rep', comment, 'Yes.')
  await expect(card.locator('[data-reply-id]')).toHaveCount(1)
  const inCard = await edges(card.locator('[data-reply-id]'))
  expect([inCard.top > -inCard.bottom, inCard.bottom <= 53], `in the window, behind the bar: ${JSON.stringify(inCard)}`).toEqual([true, true])
  await expect(pill(page)).toContainText('The agent replied')
  await page.waitForTimeout(700)
  await expect(pill(page)).toContainText('The agent replied')
})
