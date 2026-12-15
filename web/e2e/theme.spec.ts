import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { type Browser, type Locator, type Page, expect, test } from '@playwright/test'
import { parse } from 'yaml'
import { SESSION, type Service, fixture, hook, pair, publish, publishFixture, startService, stopService } from './harness'

// The Blueprint shell (add-visual-identity D3–D5): the top bar, controls and
// focus rings take their colours from the tokens in DESIGN.md, motion stops
// under reduced motion, and the app icon is linked from /assets/
// (add-visual-identity D14).

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  await hook(svc, SESSION, 'start')
})

test.afterEach(async () => {
  await stopService(svc)
})

type Mode = 'light' | 'dark'

const DESIGN_MD = fileURLToPath(new URL('../../DESIGN.md', import.meta.url))

/** A colour token from DESIGN.md as the browser computes it: `rgb(r, g, b)`. */
function token(mode: Mode, name: string): string {
  const text = readFileSync(DESIGN_MD, 'utf8')
  const front = /^---\n([\s\S]*?)\n---\n/.exec(text)?.[1] ?? ''
  const colors = (parse(front) as { colors: Record<Mode, Record<string, string>> }).colors
  const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(colors[mode][name] ?? '')
  if (!hex) throw new Error(`colors.${mode}.${name} is not #RRGGBB`)
  return `rgb(${hex
    .slice(1)
    .map((h) => parseInt(h, 16))
    .join(', ')})`
}

/** A paired tab in its own context, in `scheme`. */
async function openTab(browser: Browser, scheme: Mode, path = '/', reducedMotion: 'reduce' | 'no-preference' = 'no-preference'): Promise<Page> {
  const context = await browser.newContext({ colorScheme: scheme, reducedMotion })
  const page = await context.newPage()
  await pair(page, svc, path)
  return page
}

const css = (el: Locator, prop: string) => el.evaluate((e, p) => getComputedStyle(e).getPropertyValue(p), prop)
const navLink = (page: Page, name: string | RegExp) => page.locator('header.top nav.nav').getByRole('link', { name })

/** Presses Tab until `target` has focus. */
async function tabTo(page: Page, target: Locator, max = 30): Promise<void> {
  for (let i = 0; i < max; i++) {
    await page.keyboard.press('Tab')
    if (await target.evaluate((el) => el === document.activeElement)) return
  }
  throw new Error(`never reached ${String(target)} in ${max} presses of Tab`)
}

test('top_bar_uses_bar_colours_and_icons', async ({ browser }) => {
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  for (const mode of ['light', 'dark'] as const) {
    const page = await openTab(browser, mode)
    const header = page.locator('header.top')
    await expect(navLink(page, /^Waiting on You/)).toContainText('Waiting on You (1)')
    expect(await css(header, 'background-color'), `bar (${mode})`).toBe(token(mode, 'bar'))
    expect(await css(header, 'color'), `on-bar (${mode})`).toBe(token(mode, 'on-bar'))
    // The app mark leads the bar.
    expect(await css(header.locator('.brand .brand-mark'), 'background-image')).toMatch(/^url\(".+\/assets\/[^/]+\.svg"\)$/)

    for (const [name, word] of [
      ['All Pages', 'All Pages'],
      [/^Waiting on You/, 'Waiting on You'],
      ['Settings', 'Settings'],
    ] as const) {
      const link = navLink(page, name)
      await expect(link.locator('svg[aria-hidden="true"]'), `${word} icon`).toHaveCount(1)
      await expect(link.getByText(word, { exact: true }), `${word} word`).toBeVisible()
    }
    const count = navLink(page, /^Waiting on You/).locator('.nav-count')
    await expect(count).toHaveText('(1)')
    expect(await css(count, 'color'), `bar-waiting (${mode})`).toBe(token(mode, 'bar-waiting'))
    await page.context().close()
  }
})

test('buttons_inputs_and_focus_ring_follow_tokens', async ({ browser }) => {
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  for (const mode of ['light', 'dark'] as const) {
    // Inputs on the list: surface fill, control edge.
    const list = await openTab(browser, mode)
    const search = list.getByRole('searchbox', { name: 'Search pages' })
    await expect(search).toBeVisible()
    expect(await css(search, 'background-color'), `input surface (${mode})`).toBe(token(mode, 'surface'))
    expect(await css(search, 'border-top-color'), `input control (${mode})`).toBe(token(mode, 'control'))
    await list.context().close()

    // A primary button, and the focus ring on a button.
    const page = await openTab(browser, mode, '/pages/opts')
    const primary = page.locator('.submit-row button.primary')
    await expect(primary).toBeVisible()
    expect(await css(primary, 'background-color'), `primary (${mode})`).toBe(token(mode, 'primary'))
    expect(await css(primary, 'color'), `on-primary (${mode})`).toBe(token(mode, 'on-primary'))
    const message = page.getByRole('button', { name: 'Message', exact: true })
    await tabTo(page, message)
    expect(await css(message, 'outline-style'), `outline style (${mode})`).toBe('solid')
    expect(await css(message, 'outline-width'), `outline width (${mode})`).toBe('2px')
    expect(await css(message, 'outline-color'), `outline colour (${mode})`).toBe(token(mode, 'primary'))
    await page.context().close()
  }
})

test('toolbar_selects_draw_a_centred_caret', async ({ browser }) => {
  for (const mode of ['light', 'dark'] as const) {
    const page = await openTab(browser, mode)
    const toolbar = page.locator('main .list-toolbar')
    const rect = (el: Locator) => el.evaluate((e) => e.getBoundingClientRect().toJSON() as DOMRect)
    const search = await rect(toolbar.getByRole('searchbox', { name: 'Search pages' }))
    const clear = toolbar.getByRole('button', { name: 'Clear Closed Pages' })
    for (const name of ['Filter', 'Sort']) {
      const select = toolbar.getByRole('combobox', { name })
      await expect(select).toBeVisible()
      // The browser's arrow is hidden; the caret is drawn beside the select.
      expect(await css(select, 'appearance'), `${name} appearance (${mode})`).toBe('none')
      const caret = select.locator('xpath=following-sibling::*[contains(@class, "tool-caret")]')
      await expect(caret).toHaveAttribute('aria-hidden', 'true')
      expect(await css(caret, 'color'), `${name} caret colour (${mode})`).toBe(token(mode, 'muted'))
      const [box, c] = await select.evaluate((e) => {
        const caretEl = e.parentElement?.querySelector('.tool-caret')
        if (!caretEl) throw new Error('no caret')
        return [e.getBoundingClientRect().toJSON() as DOMRect, caretEl.getBoundingClientRect().toJSON() as DOMRect]
      })
      // A click on the caret reaches the select.
      expect(
        await select.evaluate((e, p) => document.elementFromPoint(p.x, p.y) === e, { x: c.left + c.width / 2, y: c.top + c.height / 2 }),
        `${name} caret passes clicks to the select`,
      ).toBe(true)
      expect(c.width, `${name} caret size`).toBe(16)
      expect(Math.abs(c.top + c.height / 2 - (box.top + box.height / 2)), `${name} caret centred`).toBeLessThanOrEqual(0.5)
      expect(Math.abs(box.right - c.right - 10), `${name} caret 10 px from the end`).toBeLessThanOrEqual(0.5)
      // The text stops short of the caret.
      expect(parseFloat(await css(select, 'padding-right')), `${name} end padding`).toBeGreaterThanOrEqual(c.width + 10)
      // Same height and radius as the search box and the buttons beside it.
      expect(box.height, `${name} height matches search`).toBe(search.height)
      expect(box.height, `${name} height matches button`).toBe((await rect(clear)).height)
      expect(await css(select, 'border-top-left-radius'), `${name} radius`).toBe(await css(clear, 'border-top-left-radius'))
    }
    await page.context().close()
  }
})

test('radios_and_checkboxes_follow_tokens', async ({ browser }) => {
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  for (const mode of ['light', 'dark'] as const) {
    const page = await openTab(browser, mode, '/pages/opts')
    const radios = page.getByRole('radio')
    await expect(radios.first()).toBeVisible()
    const unchecked = radios.nth(1)
    const checked = radios.first()
    await checked.check()
    await expect(checked).toBeChecked()
    await expect(unchecked).not.toBeChecked()
    expect(await css(unchecked, 'appearance'), `appearance (${mode})`).toBe('none')
    expect(await css(unchecked, 'border-top-color'), `unchecked edge (${mode})`).toBe(token(mode, 'control'))
    expect(await css(unchecked, 'background-color'), `unchecked fill (${mode})`).toBe(token(mode, 'surface'))
    // Wait out the fast transition before reading the checked colours.
    await expect.poll(() => css(checked, 'border-top-color'), { message: `checked edge (${mode})` }).toBe(token(mode, 'primary'))
    expect(await css(checked, 'background-color'), `checked fill (${mode})`).toBe(token(mode, 'primary'))
    await page.context().close()
  }
})

/** Each radio's centre minus its label text's centre, and its top, in `labels`. */
const radioOffsets = (labels: Locator) =>
  labels.evaluateAll((all) =>
    all.map((label) => {
      const input = label.querySelector('input')!
      const dot = input.getBoundingClientRect()
      const words = document.createRange()
      words.selectNodeContents(label)
      words.setStartAfter(input)
      const text = words.getBoundingClientRect()
      return { top: dot.top, off: dot.top + dot.height / 2 - (text.top + text.height / 2) }
    }),
  )

const top = (el: Locator) => el.evaluate((e) => e.getBoundingClientRect().top)

test('checking_a_radio_moves_nothing', async ({ page }) => {
  // The checked dot once moved the radio's baseline, which dropped the radio
  // below its label's text and moved what sat beside it.
  await publish(svc, 'verdict-row', 'draft', 'Verdict Row', { drafts: [{ id: 'pr', target: 'PR', name: 'The PR', text: 'Some text.' }] })
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  await pair(page, svc, '/pages/verdict-row')
  const row = page.getByRole('group', { name: 'Verdict on The PR', exact: true })
  const chips = row.locator('label.choice')
  await expect(chips).toHaveCount(3)
  const before = await radioOffsets(chips)
  await row.getByRole('radio', { name: 'Approve', exact: true }).check()
  const after = await radioOffsets(chips)
  expect(after).toHaveLength(3)
  expect(after, 'chip radios after a pick').toEqual(before)
  for (const { off } of after) expect(Math.abs(off), 'chip radio centre to text centre').toBeLessThanOrEqual(1.5)

  await page.goto(`${svc.origin}/pages/opts`)
  const card = page.locator('.option').filter({ has: page.locator('.tag.recommended') }).first()
  const tag = card.locator('.tag.recommended')
  const labels = page.locator('label.option-label')
  const was = { tag: await top(tag), height: (await card.boundingBox())!.height, radios: await radioOffsets(labels) }
  await card.getByRole('radio').check()
  await expect(card.getByRole('radio')).toBeChecked()
  expect(await top(tag), 'Recommended tag after a pick').toBe(was.tag)
  expect((await card.boundingBox())!.height, 'card height after a pick').toBe(was.height)
  const radios = await radioOffsets(labels)
  expect(radios, 'option radios after a pick').toEqual(was.radios)
  for (const { off } of radios) expect(Math.abs(off), 'option radio centre to text centre').toBeLessThanOrEqual(1.5)
})

test('option_head_is_centred_and_spaced_from_the_body', async ({ page }) => {
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  await pair(page, svc, '/pages/opts')
  const card = page.locator('.option').filter({ has: page.locator('.tag.recommended') }).first()
  const box = (sel: string) => card.locator(sel).first().evaluate((e) => e.getBoundingClientRect().toJSON() as DOMRect)
  const centre = (r: DOMRect) => r.top + r.height / 2
  const name = await box('.option-name')
  const tag = await box('.tag.recommended')
  const head = await box('.option-head')
  const body = await card.locator('.option-head + *').evaluate((e) => e.getBoundingClientRect().toJSON() as DOMRect)
  expect(Math.abs(centre(tag) - centre(name)), 'Recommended tag centred on the name').toBeLessThanOrEqual(1)
  expect(body.top - head.bottom, 'space between the option row and its body').toBeGreaterThanOrEqual(6)

  // A name that wraps keeps the tag on its first line.
  await card.evaluate((e) => (e.style.width = '200px'))
  const wrapped = await box('.option-name')
  expect(wrapped.height, 'the name wraps').toBeGreaterThan(name.height)
  const firstLine = (await box('.option-label')).top + 11
  expect(Math.abs(centre(await box('.tag.recommended')) - firstLine), 'tag on the first line').toBeLessThanOrEqual(1)
})

test('result_rows_line_up_in_columns', async ({ page }) => {
  const rows = [
    { name: 'Approach', outcome: 'Applied', note: 'Own updater on GitHub Releases' },
    { name: 'Release trigger', outcome: 'Applied', note: 'Every merge to main is a prerelease' },
    { name: 'Extras', outcome: 'Deferred', note: 'Intel build and Homebrew tap' },
    { name: 'Docs', outcome: 'Applied in a follow-up pull request later' },
  ]
  await publish(svc, 'outcome', 'options', 'Outcome', { questions: [] }, { closed: true, result: { heading: 'Direction Taken', text: 'Done.', rows } })
  // A half-width window, where a wide badge column would squeeze the notes.
  await page.setViewportSize({ width: 700, height: 800 })
  await pair(page, svc, '/pages/outcome')
  const items = page.locator('.result-rows > li')
  await expect(items).toHaveCount(4)
  type Box = { left: number; right: number; top: number; width: number; height: number }
  const all = await items.evaluateAll((lis) =>
    lis.map((li) => {
      const at = (sel: string) => (li.querySelector(sel)?.getBoundingClientRect().toJSON() ?? null) as Box | null
      return { name: at(':scope > :first-child')!, tag: at('.outcome')!, note: at('.muted') }
    }),
  )
  expect(all).toHaveLength(4)
  // The last row has no note, and an outcome too long for its column.
  const cells = all.slice(0, 3).map((c) => ({ ...c, note: c.note! }))
  const [first, second] = cells as [(typeof cells)[number], (typeof cells)[number]]
  const doc = all[3]!
  expect(doc.note, 'the last row has no note').toBeNull()
  expect(doc.tag.left - doc.name.right, 'space after a name with no note').toBeGreaterThanOrEqual(8)
  expect(doc.tag.width, 'a long outcome is cut short').toBeLessThanOrEqual(161)
  expect(Math.round(doc.tag.left), 'a long outcome stays in its column').toBe(Math.round(first.tag.left))
  await expect(items.nth(3).locator('.outcome')).toHaveAttribute('title', 'Applied in a follow-up pull request later')
  // Names take only their own width, so the space beside one isn't a link.
  expect(first.name.width, 'a short name keeps its own width').toBeLessThan(second.name.width)
  for (const { name, tag, note } of cells) {
    expect(note.width, 'a usable note column').toBeGreaterThanOrEqual(160)
    expect(tag.left - name.right, 'space after the name').toBeGreaterThanOrEqual(8)
    expect(note.left - tag.right, 'space after the outcome').toBeGreaterThanOrEqual(8)
    expect(Math.abs(tag.top + tag.height / 2 - (name.top + 11)), 'badge on the first line').toBeLessThanOrEqual(1)
  }
  expect(new Set(cells.map((c) => Math.round(c.tag.left))).size, 'badges line up').toBe(1)
  expect(new Set(cells.map((c) => Math.round(c.note.left))).size, 'notes line up').toBe(1)
  expect(new Set(all.map((c) => Math.round(c.tag.width))).size, 'outcome badges share a width').toBe(1)
})

test('top_bar_focus_ring_uses_mark', async ({ browser }) => {
  for (const mode of ['light', 'dark'] as const) {
    const page = await openTab(browser, mode)
    const link = navLink(page, 'All Pages')
    await tabTo(page, link)
    expect(await css(link, 'outline-style'), `outline style (${mode})`).toBe('solid')
    expect(await css(link, 'outline-width'), `outline width (${mode})`).toBe('2px')
    expect(await css(link, 'outline-color'), `outline colour (${mode})`).toBe(token(mode, 'mark'))
    await page.context().close()
  }
})

/** Switches the page list to Cards and waits for its tiles; the pointer goes to the top bar. */
async function showCards(page: Page): Promise<void> {
  await page.getByRole('main').getByRole('group', { name: 'Layout', exact: true }).getByRole('button', { name: 'Cards', exact: true }).click()
  await expect(page.locator('.page-tile').first()).toBeVisible()
  await page.mouse.move(5, 5)
}

/**
 * Publishes a page `id` while the card grid shows and returns the motion seen
 * on its tiles and sections as the change landed: each running transition or
 * animation, and each non-zero transition duration, as `<what>: <value>`.
 */
async function gridChangeMotion(page: Page, id: string): Promise<string[]> {
  await page.evaluate(() => {
    const w = window as unknown as { __aoGridMotion: string[] }
    w.__aoGridMotion = []
    const list = document.querySelector('.held-list')!
    new MutationObserver(() => {
      for (const el of Array.from(list.querySelectorAll<HTMLElement>('section, .page-tile'))) {
        const what = `${el.tagName.toLowerCase()}.${el.className}`
        for (const a of el.getAnimations()) w.__aoGridMotion.push(`${what}: ${a.constructor.name}`)
        const d = getComputedStyle(el).transitionDuration
        if (d.split(',').some((v) => parseFloat(v) > 0)) w.__aoGridMotion.push(`${what}: ${d}`)
      }
    }).observe(list, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'style'] })
  })
  await publish(svc, id, 'checks', `Grid ${id}`)
  await expect(page.getByRole('link', { name: `Grid ${id}`, exact: true }).first()).toBeVisible()
  await page.waitForTimeout(300)
  return page.evaluate(() => (window as unknown as { __aoGridMotion: string[] }).__aoGridMotion)
}

/** Every element's transition and animation durations that are not zero, as `<tag.class>: <value>`. */
function moving(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const found: string[] = []
    const nonZero = (v: string) => v.split(',').some((d) => parseFloat(d) > 0)
    for (const el of Array.from(document.querySelectorAll('*'))) {
      for (const pseudo of [null, '::before', '::after', ...(el instanceof HTMLDialogElement ? ['::backdrop'] : [])]) {
        const s = getComputedStyle(el, pseudo)
        for (const v of [s.transitionDuration, s.animationDuration]) {
          if (nonZero(v)) found.push(`${el.tagName.toLowerCase()}.${el.className}${pseudo ?? ''}: ${v}`)
        }
      }
    }
    return found
  })
}

test('reduced_motion_turns_transitions_off', async ({ browser }) => {
  await publish(svc, 'checks', 'checks', 'Plan A')

  // Without the preference rows do move, so the check below can fail.
  const moved = await openTab(browser, 'light')
  await expect(moved.getByRole('link', { name: 'Plan A', exact: true })).toBeVisible()
  expect(await css(moved.locator('.row').first(), 'transition-duration')).not.toBe('0s')
  // So do an open confirm dialog and its backdrop.
  await moved.getByRole('button', { name: 'Delete Plan A', exact: true }).first().click()
  const movedStep = moved.getByRole('alertdialog', { name: 'Delete this page?' })
  await expect(movedStep).toBeVisible()
  expect(await css(movedStep, 'animation-duration')).not.toBe('0s')
  expect(await movedStep.evaluate((el) => getComputedStyle(el, '::backdrop').animationDuration)).not.toBe('0s')
  await moved.keyboard.press('Escape')
  await expect(movedStep).toBeHidden()
  // And an open page card.
  await moved.locator('.row').first().locator('.row-age').hover()
  const movedCard = moved.getByRole('dialog', { name: 'Plan A: details' })
  await expect(movedCard).toBeVisible()
  expect(await css(movedCard, 'animation-duration')).not.toBe('0s')
  await moved.mouse.move(5, 5)
  await expect(movedCard).toBeHidden()
  // And the card grid's moves as a change arrives.
  await showCards(moved)
  expect((await gridChangeMotion(moved, 'grid-moved')).some((m) => m.endsWith(': CSSTransition'))).toBe(true)
  await moved.context().close()

  for (const mode of ['light', 'dark'] as const) {
    const page = await openTab(browser, mode, '/', 'reduce')
    await expect(page.getByRole('link', { name: 'Plan A', exact: true })).toBeVisible()
    // A toast, with its dismiss tooltip showing.
    const title = `Question ${mode}`
    await publish(svc, `opts-${mode}`, 'options', title, {
      questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }] }],
    })
    const dismiss = page.getByRole('button', { name: `Dismiss ${title}` })
    await expect(dismiss).toBeVisible()
    await dismiss.hover()
    await expect(page.locator('.toast .tip')).toHaveCount(1)
    expect(await moving(page), `moving (${mode})`).toEqual([])
    // An open page card, its preview drawn.
    await page.getByRole('main').getByRole('region', { name: 'All Pages' }).locator('.row').filter({ hasText: 'Plan A' }).locator('.row-age').hover()
    const card = page.getByRole('dialog', { name: 'Plan A: details' })
    await expect(card).toBeVisible()
    await expect(card.locator('.preview-canvas')).toBeVisible()
    expect(await moving(page), `moving with a card (${mode})`).toEqual([])
    await page.mouse.move(5, 5)
    await expect(card).toBeHidden()
    // The card grid, as a change arrives: no tile or section moves, fades or slides.
    await showCards(page)
    expect(await gridChangeMotion(page, `grid-${mode}`), `grid moving (${mode})`).toEqual([])
    expect(await moving(page), `moving with the grid (${mode})`).toEqual([])
    // An open confirm dialog, with its backdrop.
    await page.getByRole('button', { name: 'Delete Plan A', exact: true }).first().click()
    await expect(page.getByRole('alertdialog', { name: 'Delete this page?' })).toBeVisible()
    expect(await moving(page), `moving with a dialog (${mode})`).toEqual([])
    await page.context().close()
  }
})

test('favicon_is_linked_from_assets', async ({ page }) => {
  await pair(page, svc, '/')
  const icons = page.locator('link[rel="icon"]')
  await expect(icons).toHaveCount(2)
  const hrefs = await icons.evaluateAll((links) => links.map((l) => l.getAttribute('href') ?? ''))
  for (const href of hrefs) {
    expect(href).toMatch(/^\/assets\/[^/]+\.svg$/)
    const res = await page.request.get(`${svc.origin}${href}`)
    expect(res.status(), href).toBe(200)
    expect(res.headers()['content-type'], href).toBe('image/svg+xml')
  }
})

test('pros_and_cons_have_coloured_markers', async ({ browser }) => {
  await publishFixture(svc, 'opts', fixture('options'), 'Pick A Database')
  for (const mode of ['light', 'dark'] as const) {
    const page = await openTab(browser, mode, '/pages/opts')
    const pro = page.locator('.pros li').first()
    const con = page.locator('.cons li').first()
    await expect(pro).toBeVisible()
    const marker = (li: Locator, prop: string) =>
      li.evaluate((e, p) => getComputedStyle(e, '::before').getPropertyValue(p), prop)
    // A plus in the working green and a minus in the danger red, silent to
    // screen readers (the Pros and Cons labels already say which list it is).
    expect(await marker(pro, 'content')).toBe('"+" / ""')
    expect(await marker(pro, 'color')).toBe(token(mode, 'working'))
    expect(await marker(con, 'content')).toBe('"−" / ""')
    expect(await marker(con, 'color')).toBe(token(mode, 'danger'))
    expect(await css(pro, 'list-style-type')).toBe('none')
    await page.context().close()
  }
})
