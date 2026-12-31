import { mkdirSync, readFileSync, readdirSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { type Locator, type Page, expect, test } from '@playwright/test'
import { ulid } from 'ulid'
import {
  FAKE_CLAUDE,
  FAKE_OSASCRIPT,
  SESSION,
  type Service,
  cli,
  commentControl,
  listen,
  pair,
  patchState,
  publish,
  reply,
  selectInReport,
  socket,
  startService,
  stopService,
  watchForScript,
} from './harness'

// Comments on what a page draws from its data (add-comments-everywhere):
// words selected in an item's parts, on every page type, and where a comment
// goes when the page changes. A report's body is in comments.spec.ts.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
  // Listening, so the header's agent mark can't change between two readings of a page's places.
  await listen(svc)
})

test.afterEach(async () => {
  await stopService(svc)
})

interface Anchor {
  item?: Record<string, unknown>
  part?: string
  start?: number
  end?: number
  quote: string
}

/** The answers the agent takes, as `take` prints them. */
async function take(): Promise<{ kind: string; data?: unknown; anchor?: Anchor }[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((line) => line.trim() !== '')
    .map((line) => JSON.parse(line) as { kind: string; data?: unknown; anchor?: Anchor })
}

/** Posts a comment, or an Ask, on `version` of page `id` from the paired page, as its browser would. */
async function commentAt(page: Page, id: string, version: number, anchor: Anchor, text: string, ask = false): Promise<string> {
  const out = await page.evaluate(
    async ([pageId, body]) => {
      const res = await fetch(`/api/pages/${encodeURIComponent(pageId)}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      })
      return { status: res.status, body: (await res.json()) as { id: string } }
    },
    [id, { kind: 'comment', version, client_id: ulid(), data: ask ? { text, ask } : { text }, anchor }] as const,
  )
  expect(out.status, JSON.stringify(out.body)).toBeLessThan(300)
  return out.body.id
}

/** The anchor on `quote`, which starts at `start` in `part` of `item`. */
const on = (item: Record<string, unknown>, part: string, quote: string, start = 0): Anchor => ({
  item,
  part,
  start,
  end: start + quote.length,
  quote,
})

/** The ranges of a highlight, as text, in its order. */
const highlighted = (page: Page, name = 'ao-comment'): Promise<string[]> =>
  page.evaluate((n) => [...(CSS.highlights.get(n) ?? [])].map((r) => r.toString()), name)

const article = (page: Page) => page.getByRole('article')
const pinnedCard = (page: Page) => page.getByRole('dialog', { name: /^Thread: / })
const rows = (page: Page) => page.locator('.comment-index [data-comment-thread]')
const markers = (page: Page) => page.locator('.comment-layer .comment-marker')
const marker = (page: Page, quote: string) => page.locator(`.comment-layer .comment-marker[aria-label^=${JSON.stringify(`Comment: ${quote},`)}]`)

/** The marker an item has for the comments on it that have no highlight. */
const itemMarker = (page: Page, name: string) => page.locator(`.comment-layer .item-marker[aria-label^=${JSON.stringify(`Comment: ${name},`)}]`)

interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

/** The box of `words` where they are first drawn inside `scope`, scrolled clear of the sticky top bar. */
async function boxOf(scope: Locator, words: string): Promise<Box> {
  return scope.first().evaluate((el, wanted) => {
    const { top, bottom } = el.getBoundingClientRect()
    if (top < 80 || bottom > innerHeight - 20) el.scrollIntoView({ block: 'center' })
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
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
  }, words)
}

/** Drags the mouse over `words` in `scope`, or from there to the end of `to`. */
async function select(page: Page, scope: Locator, words: string, to?: { scope: Locator; words: string }): Promise<void> {
  const from = await boxOf(scope, words)
  const end = to ? await boxOf(to.scope, to.words) : from
  await page.mouse.move(from.left + 1, (from.top + from.bottom) / 2)
  await page.mouse.down()
  await page.mouse.move(end.right - 1, (end.top + end.bottom) / 2, { steps: 8 })
  await page.mouse.up()
}

const selectedText = (page: Page) => page.evaluate(() => document.getSelection()?.toString() ?? '')

/** Comments on what is selected, through the control and the compose box, which names what the words are in. */
async function send(page: Page, form: string, text: string): Promise<void> {
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const box = page.getByRole('form', { name: form, exact: true })
  await box.getByRole('textbox', { name: 'Comment' }).fill(text)
  await box.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(box).toHaveCount(0)
}

/** Clicks the middle of `words` in `scope`, `count` times. */
async function clickWords(page: Page, scope: Locator, words: string, count = 1): Promise<void> {
  const box = await boxOf(scope, words)
  await page.mouse.click((box.left + box.right) / 2, (box.top + box.bottom) / 2, { clickCount: count })
}

/** Two frames: a repaint waits for one. */
const frames = (page: Page) =>
  page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))))

const CACHE = {
  summary: 'Two choices block the plan.',
  questions: [
    {
      id: 'cache',
      title: 'Where Does the Cache Live?',
      why: 'It is cold after every restart.',
      options: [
        {
          id: 'disk',
          name: 'On Disk',
          summary: 'Survives a restart without help.',
          pros: ['No new service'],
          cons: ['Needs a clean-up job'],
          cost: 'About two hours',
        },
        { id: 'memory', name: 'In Memory', summary: 'Gone after each restart.' },
      ],
    },
  ],
}
const DISK = { kind: 'option', of: 'cache', id: 'disk' }
/** The same page with On Disk's con rewritten. */
const rewritten = {
  ...CACHE,
  questions: CACHE.questions.map((q) => ({
    ...q,
    options: q.options.map((o) => (o.id === 'disk' ? { ...o, cons: ['Someone has to empty it'] } : o)),
  })),
}

const option = (page: Page, name: string) => article(page).locator('.option', { has: page.getByRole('radio', { name, exact: true }) })

/** An item's own icon: "Comment on", and its name. */
const icon = (page: Page, name: string) => article(page).getByRole('button', { name, exact: true })

/** The items whose icons show, by their Comment icon's name. */
const iconsShown = (page: Page): Promise<string[]> =>
  article(page).evaluate((el) =>
    [...el.querySelectorAll('.comment-tools')]
      .filter((t) => getComputedStyle(t).opacity !== '0' && t.checkVisibility())
      .map((t) => t.querySelector('button')?.getAttribute('aria-label') ?? ''),
  )

/**
 * Where every element of the form is, to a hundredth of a pixel: the icons' buttons too, but not
 * the drawings in them, which are left out until they show.
 */
const places = (page: Page): Promise<string> =>
  page.locator('.answer-form').evaluate((form) =>
    [...form.querySelectorAll('*')]
      .filter((el) => !el.closest('.comment-tools svg'))
      .map((el) => {
        const { x, y, width, height } = el.getBoundingClientRect()
        return [x + scrollX, y + scrollY, width, height].map((n) => n.toFixed(2)).join(' ')
      })
      .join('\n'),
  )

/**
 * What lies under an item's icons or their margin, or under `over`: every word, link, control and picture of
 * the article whose box meets one. Pictures an image block shows are left out: icons may lie over those.
 */
const underIcons = (page: Page, over = '.comment-tools'): Promise<string[]> =>
  article(page).evaluate((el, selector) => {
    const all = [...el.querySelectorAll(selector)].filter((t) => t.checkVisibility())
    const tools = all.map((t) => ({ name: t.getAttribute('aria-label') ?? '', box: t.getBoundingClientRect() }))
    const out: string[] = []
    /** The part of `r` that is drawn: what a clipping or scrolling box around `at` cuts off lies under nothing. */
    const drawn = (at: Element, { left, top, right, bottom }: DOMRect) => {
      for (let up: Element | null = at; up && up !== el; up = up.parentElement) {
        if (getComputedStyle(up).overflowX === 'visible') continue
        const box = up.getBoundingClientRect()
        ;[left, right] = [Math.max(left, box.left), Math.min(right, box.right)]
        ;[top, bottom] = [Math.max(top, box.top), Math.min(bottom, box.bottom)]
      }
      return { left, top, right, bottom, width: right - left, height: bottom - top }
    }
    const check = (what: string, at: Element, rects: Iterable<DOMRect>) => {
      for (const full of rects) {
        const r = drawn(at, full)
        if (r.width < 2 || r.height < 2) continue
        const hit = tools.find(
          ({ box }) => r.left < box.right - 0.5 && r.right > box.left + 0.5 && r.top < box.bottom - 0.5 && r.bottom > box.top + 0.5,
        )
        if (hit) out.push(`${what} under ${hit.name.slice(0, 40)}`)
      }
    }
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const of = node.parentElement
      if (!of?.checkVisibility() || of.closest('.comment-tools, .comment-layer, .sr-only, legend') || !node.nodeValue?.trim()) continue
      const range = document.createRange()
      range.selectNodeContents(node)
      check(JSON.stringify(node.nodeValue.trim().slice(0, 30)), of, range.getClientRects())
    }
    for (const control of el.querySelectorAll('a, button, input, textarea, select')) {
      if (control.checkVisibility() && !control.closest('.comment-tools, .comment-layer, .mockup-thumb')) check(control.tagName, control, [control.getBoundingClientRect()])
    }
    // Two icons on one another.
    all.forEach((t, i) => {
      const a = t.getBoundingClientRect()
      for (const other of all.slice(i + 1)) {
        const b = other.getBoundingClientRect()
        if (a.left < b.right && a.right > b.left && a.top < b.bottom - 0.5 && a.bottom > b.top + 0.5) out.push(`${t.ariaLabel} on ${other.ariaLabel}`)
      }
    })
    return out
  }, over)

/** A sentence of many words, each its own, to run past any first line. */
const wordy = (tag: string, count = 40) => Array.from({ length: count }, (_, i) => `${tag}${String(i).padStart(2, '0')}`).join(' ')

/** The last word on the first line of `scope`. */
const lastOfFirstLine = (scope: Locator): Promise<string> =>
  scope.evaluate((el) => {
    const words: { word: string; box: DOMRect }[] = []
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      for (const found of (node.nodeValue ?? '').matchAll(/\S+/g)) {
        const range = document.createRange()
        range.setStart(node, found.index)
        range.setEnd(node, found.index + found[0].length)
        words.push({ word: found[0], box: range.getBoundingClientRect() })
      }
    }
    const top = Math.min(...words.map((w) => w.box.top))
    return words.filter((w) => w.box.top < top + 6).sort((a, b) => b.box.right - a.box.right)[0]?.word ?? ''
  })

const focusedName = (page: Page) =>
  page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.textContent?.trim() ?? '')

/** Two questions of three options. */
const TWO = {
  questions: ['First', 'Second'].map((q) => ({
    id: q.toLowerCase(),
    title: `${q} Question`,
    options: ['A', 'B', 'C'].map((o) => ({ id: o.toLowerCase(), name: `${q} ${o}`, summary: `What ${o} does.` })),
  })),
}

test('item_icons_show_for_the_innermost_item', async ({ page }) => {
  await publish(svc, 'hover', 'options', 'Hover', CACHE)
  await pair(page, svc, '/pages/hover')
  await expect(option(page, 'On Disk')).toBeVisible()
  await page.mouse.move(2, 2)
  await expect.poll(() => iconsShown(page)).toEqual([])
  const before = await places(page)

  await article(page).getByRole('heading', { name: 'Where Does the Cache Live?' }).hover()
  await expect.poll(() => iconsShown(page)).toEqual(['Comment on Where Does the Cache Live?'])
  expect(await places(page)).toBe(before)

  await option(page, 'On Disk').locator('.cons li').hover()
  await expect.poll(() => iconsShown(page)).toEqual(['Comment on On Disk'])
  expect(await places(page)).toBe(before)
  // Inside the card's top right corner.
  const card = await option(page, 'On Disk').boundingBox()
  const at = await icon(page, 'Comment on On Disk').boundingBox()
  if (!card || !at) throw new Error('not drawn')
  expect(at.y).toBeGreaterThanOrEqual(card.y)
  expect(at.y + at.height).toBeLessThanOrEqual(card.y + 48)
  expect(at.x + at.width).toBeLessThanOrEqual(card.x + card.width)
  expect(at.x + at.width).toBeGreaterThanOrEqual(card.x + card.width - 24)

  // The one tooltip says what the icon under the pointer does.
  await icon(page, 'Comment on On Disk').hover()
  await expect(page.locator('.comment-tip')).toHaveText('Comment')
  await expect(page.locator('.comment-tip')).toHaveCount(1)

  await page.mouse.move(2, 2)
  await expect.poll(() => iconsShown(page)).toEqual([])
  await expect(page.locator('.comment-tip')).toHaveCount(0)
  expect(await places(page)).toBe(before)
})

test('item_icon_tooltip_stays_under_the_pointer', async ({ page }) => {
  await publish(svc, 'tip', 'options', 'Tip', CACHE)
  await pair(page, svc, '/pages/tip')
  const tip = page.locator('.comment-tip')
  const onDisk = icon(page, 'Comment on On Disk')
  await option(page, 'On Disk').hover()
  await onDisk.hover()
  await expect(tip).toHaveText('Comment')
  // Slowly from the icon onto the tip, across the gap between them, and it stays.
  const [from, to] = [await onDisk.boundingBox(), await tip.boundingBox()]
  if (!from || !to) throw new Error('not drawn')
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 20 })
  await page.mouse.move(to.x + to.width / 2 + 3, to.y + to.height / 2 + 2, { steps: 3 })
  await page.waitForTimeout(400)
  await expect(tip).toHaveText('Comment')
  // Off it, it goes.
  await page.mouse.move(2, 2)
  await expect(tip).toHaveCount(0)

  // Escape hides it, and it stays away until the pointer has left the icon.
  await onDisk.hover()
  await expect(tip).toHaveText('Comment')
  await page.keyboard.press('Escape')
  await expect(tip).toHaveCount(0)
  await page.mouse.move(from.x + 8, from.y + 8, { steps: 4 })
  await page.waitForTimeout(400)
  await expect(tip).toHaveCount(0)
  await page.mouse.move(2, 2)
  await onDisk.hover()
  await expect(tip).toHaveText('Comment')
  await page.mouse.move(2, 2)
  await expect(tip).toHaveCount(0)

  // At once on keyboard focus, for the icon the arrows reach, until Escape or until focus leaves.
  await icon(page, 'Comment on Where Does the Cache Live?').focus()
  await page.keyboard.press('ArrowDown')
  await expect(icon(page, 'Comment on On Disk')).toBeFocused()
  await expect(tip).toHaveText('Comment')
  await page.keyboard.press('Escape')
  await expect(tip).toHaveCount(0)
  await expect(onDisk).toBeFocused()

  // The item under the pointer is taken away: the tip goes with it, the pointer still.
  await icon(page, 'Comment on In Memory').scrollIntoViewIfNeeded()
  await option(page, 'In Memory').hover()
  await icon(page, 'Comment on In Memory').hover()
  await expect(tip).toHaveText('Comment')
  const [question] = CACHE.questions
  await publish(svc, 'tip', 'options', 'Tip', { ...CACHE, questions: [{ ...question, options: question!.options.slice(0, 1) }] })
  await expect(option(page, 'In Memory')).toHaveCount(0)
  await expect(tip).toHaveCount(0)
})

test('renaming_an_item_keeps_focus_on_its_icon', async ({ page }) => {
  const choice = (label: string, first = 'Ex') => ({
    type: 'choice',
    id: 'pick',
    label,
    optional: true,
    options: [
      { id: 'x', name: first },
      { id: 'y', name: 'Why' },
    ],
  })
  const blocks = (label: string, body: string, first?: string) => ({ blocks: [choice(label, first), { type: 'text', body }] })
  const stops = () => article(page).locator('.comment-tools button[tabindex="0"]').evaluateAll((all) => all.map((b) => b.getAttribute('aria-label')))
  await publish(svc, 'named', 'blocks', 'Named', blocks('Pick one', 'Words one.'))
  await pair(page, svc, '/pages/named')

  await icon(page, 'Comment on Pick one').focus()
  await publish(svc, 'named', 'blocks', 'Named', blocks('Pick two', 'Words one.'))
  await expect(icon(page, 'Comment on Pick two')).toBeFocused()
  await expect(article(page).getByRole('toolbar', { name: 'Comments on Pick two', exact: true })).toHaveCount(1)
  expect(await stops()).toEqual(['Comment on Pick two', 'Comment on Words one.'])

  // With the stop on an option, the block's new name makes no second one, nor does the option's own.
  await page.keyboard.press('ArrowDown')
  await expect(icon(page, 'Comment on Ex')).toBeFocused()
  await publish(svc, 'named', 'blocks', 'Named', blocks('Pick three', 'Words one.', 'Exit'))
  await expect(icon(page, 'Comment on Exit')).toBeFocused()
  await expect(icon(page, 'Comment on Pick three')).toHaveCount(1)
  expect(await stops()).toEqual(['Comment on Exit', 'Comment on Words one.'])

  // A text block's name is its words.
  await icon(page, 'Comment on Words one.').focus()
  await publish(svc, 'named', 'blocks', 'Named', blocks('Pick three', 'Words two.', 'Exit'))
  await expect(icon(page, 'Comment on Words two.')).toBeFocused()

  // The option holding the stop goes: the block's own Comment is it again.
  const without = blocks('Pick three', 'Words two.')
  ;(without.blocks[0] as ReturnType<typeof choice>).options.shift()
  await publish(svc, 'named', 'blocks', 'Named', without)
  await expect(icon(page, 'Comment on Exit')).toHaveCount(0)
  await expect.poll(stops).toEqual(['Comment on Pick three', 'Comment on Words two.'])
})

test('focus_returns_when_the_icons_item_is_gone', async ({ page }) => {
  const [question] = CACHE.questions
  const plan = (sections: string[][], options = question!.options) => ({
    sections: sections.map((questions, i) => ({ heading: `Step ${i + 1}`, body: 'Do it.', questions })),
    questions: [{ ...question, options }],
  })
  const box = page.locator('.comment-box')
  await publish(svc, 'gone', 'plan', 'Gone', plan([['cache'], []]))
  await pair(page, svc, '/pages/gone')

  // The question is drawn anew in another section: focus goes to its new icon.
  await icon(page, 'Comment on On Disk').click()
  await expect(box).toBeVisible()
  await publish(svc, 'gone', 'plan', 'Gone', plan([[], ['cache']]))
  await expect(article(page).locator('.plan-section').nth(1).getByRole('radio', { name: 'On Disk', exact: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(box).toHaveCount(0)
  await expect(icon(page, 'Comment on On Disk')).toBeFocused()

  // The option is gone: its question's icon takes focus, on Send too.
  await icon(page, 'Comment on On Disk').click()
  await publish(svc, 'gone', 'plan', 'Gone', plan([[], ['cache']], question!.options.slice(1)))
  await expect(option(page, 'On Disk')).toHaveCount(0)
  await page.keyboard.type('Where did it go?')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(icon(page, 'Comment on Where Does the Cache Live?')).toBeFocused()

  // The question is gone too: the page's heading.
  await icon(page, 'Comment on Where Does the Cache Live?').click()
  await publish(svc, 'gone', 'plan', 'Gone', { sections: [{ heading: 'Step 1', body: 'Do it.' }], questions: [] })
  await expect(article(page).locator('.question')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(box).toHaveCount(0)
  await expect(article(page).getByRole('heading', { level: 1 })).toBeFocused()
})

test('closing_a_box_finds_its_item_where_it_moved', async ({ page }) => {
  const box = page.locator('.comment-box')
  const plan = (...headings: string[]) => ({ sections: headings.map((heading) => ({ heading, body: 'Do it.' })), questions: [] })
  await publish(svc, 'moved', 'plan', 'Moved', plan('Cut Over', 'Check'))
  await pair(page, svc, '/pages/moved')
  await icon(page, 'Comment on Cut Over').click()
  await expect(box).toBeVisible()
  // The section that takes its place is drawn in the very same elements.
  await publish(svc, 'moved', 'plan', 'Moved', plan('Back Up', 'Cut Over', 'Check'))
  await expect(icon(page, 'Comment on Back Up')).toHaveCount(1)
  await page.keyboard.press('Escape')
  await expect(box).toHaveCount(0)
  await expect(icon(page, 'Comment on Cut Over')).toBeFocused()

  // Its section gone, another in its place: not that one's icon, but the page's heading.
  await icon(page, 'Comment on Back Up').click()
  await publish(svc, 'moved', 'plan', 'Moved', plan('Cut Over', 'Check'))
  await expect(icon(page, 'Comment on Back Up')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(article(page).getByRole('heading', { level: 1 })).toBeFocused()

  // So are blocks with no id.
  const blocks = (...bodies: string[]) => ({ blocks: bodies.map((body) => ({ type: 'text', body })) })
  await publish(svc, 'moved-blocks', 'blocks', 'Moved Blocks', blocks('Words one.'))
  await page.goto(`${svc.origin}/pages/moved-blocks`)
  await icon(page, 'Comment on Words one.').click()
  await expect(box).toBeVisible()
  await publish(svc, 'moved-blocks', 'blocks', 'Moved Blocks', blocks('Words none.', 'Words one.'))
  await expect(icon(page, 'Comment on Words none.')).toHaveCount(1)
  await page.keyboard.press('Escape')
  await expect(icon(page, 'Comment on Words one.')).toBeFocused()
})

test('focus_on_an_icon_stays_with_its_item', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 400 })
  const top = () => page.evaluate(() => scrollY)

  // A state patch moves a step.
  const steps = Object.fromEntries(['build', 'test', 'ship'].map((id) => [id, { name: `Do ${id}`, state: 'pass', detail: long }]))
  await publish(svc, 'steps', 'checks', 'Steps', {}, { order: ['build', 'test', 'ship'], steps })
  await pair(page, svc, '/pages/steps')
  // The browser's own scroll anchoring follows a step that moves; without it, only focus could scroll.
  await page.evaluate(() => (document.documentElement.style.overflowAnchor = 'none'))
  for (const order of [['ship', 'build', 'test'], ['test', 'ship', 'build'], ['build', 'test', 'ship']]) {
    for (const id of ['build', 'test', 'ship']) await expect(icon(page, `Comment on Do ${id}`)).toHaveCount(1)
    await icon(page, 'Comment on Do ship').focus()
    const at = await top()
    await patchState(svc, 'steps', { order })
    await expect.poll(() => article(page).locator('.step-name').allTextContents()).toEqual(order.map((id) => `Do ${id}`))
    await expect(icon(page, 'Comment on Do ship')).toBeFocused()
    expect(await top()).toBe(at)
  }

  // A version moves an option; then drops it, and then its question.
  const [question] = CACHE.questions
  const options = (ids: string[]) => ({
    questions: [
      ...(ids.length > 0 ? [{ ...question, options: ids.map((id) => ({ id, name: `Pick ${id}` })) }] : []),
      { id: 'other', title: 'Another?', options: [{ id: 'x', name: 'Ex' }] },
    ],
  })
  await publish(svc, 'picks', 'options', 'Picks', options(['a', 'b', 'c']))
  await page.goto(`${svc.origin}/pages/picks`)
  for (const ids of [['c', 'a', 'b'], ['b', 'c', 'a']]) {
    await icon(page, 'Comment on Pick c').focus()
    await publish(svc, 'picks', 'options', 'Picks', options(ids))
    await expect.poll(() => article(page).locator('.option').first().textContent()).toContain(`Pick ${ids[0]}`)
    await expect(icon(page, 'Comment on Pick c')).toBeFocused()
  }
  await icon(page, 'Comment on Pick c').focus()
  await publish(svc, 'picks', 'options', 'Picks', options(['a', 'b']))
  await expect(icon(page, 'Comment on Pick c')).toHaveCount(0)
  await expect(icon(page, 'Comment on Where Does the Cache Live?')).toBeFocused()
  await publish(svc, 'picks', 'options', 'Picks', options([]))
  await expect(icon(page, 'Comment on Where Does the Cache Live?')).toHaveCount(0)
  await expect(article(page).getByRole('heading', { level: 1 })).toBeFocused()

  // A section moves out of the elements it was drawn in.
  const plan = (...headings: string[]) => ({ sections: headings.map((heading) => ({ heading, body: 'Do it.' })), questions: [] })
  await publish(svc, 'plan', 'plan', 'Plan', plan('Cut Over'))
  await page.goto(`${svc.origin}/pages/plan`)
  await icon(page, 'Comment on Cut Over').focus()
  await publish(svc, 'plan', 'plan', 'Plan', plan('Back Up', 'Cut Over'))
  await expect(icon(page, 'Comment on Back Up')).toHaveCount(1)
  await expect(icon(page, 'Comment on Cut Over')).toBeFocused()

  // Focus you took away yourself stays away.
  await page.evaluate(() => (document.activeElement as HTMLElement).blur())
  await frames(page)
  await publish(svc, 'plan', 'plan', 'Plan', plan('Cut Over', 'Back Up'))
  await expect.poll(() => article(page).locator('.plan-section h2').allTextContents()).toEqual(['Cut Over', 'Back Up'])
  await frames(page)
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true)
})

const linked = (tag: string) => wordy(tag).replace(/\S+/g, (w) => `[${w}](https://example.com/${w})`)
const long = wordy('long', 60)
/** As long as every title may be. */
const title = wordy('t', 28)
/** Pages whose every item has words up to its corner, in every shape an item's first line takes. */
const CORNERS: Record<string, { type: string; data: unknown; state?: unknown }> = {
  links: { type: 'blocks', data: { summary: linked('s'), blocks: [{ type: 'text', body: linked('t') }] } },
  words: {
    type: 'blocks',
    data: {
      summary: wordy('s'),
      blocks: [
        { type: 'text', body: wordy('t') },
        { type: 'table', columns: ['First', 'Second', 'Third', 'Lastone'], rows: [['a', 'b', 'c', 'd']] },
      ],
    },
  },
  blocks: {
    type: 'blocks',
    data: {
      item: { name: title, url: 'https://example.com/item' },
      summary: `\`\`\`ts\nconst line = '${long}'\n\`\`\`\n\n${long}`,
      blocks: [
        { type: 'text', body: 'Short.' },
        { type: 'text', body: 'Short too.' },
        { type: 'text', body: `| A | B |\n|---|---|\n| ${wordy('c', 8)} | ${wordy('d', 8)} |\n\n${long}` },
        { type: 'text', body: `# ${long}\n\n${long}` },
        { type: 'text', body: `- ${long}\n- ${long}` },
        { type: 'table', columns: Array.from({ length: 12 }, (_, i) => `Column ${i}`), rows: [Array.from({ length: 12 }, () => 'cell')] },
        { type: 'table', caption: title, columns: ['A', 'B'], rows: [[long, 1]] },
        { type: 'callout', tone: 'risk', body: long },
        { type: 'code', title, language: 'ts', source: 'x' },
        { type: 'code', language: 'ts', source: long },
        { type: 'diff', title, patch: '--- a/x.ts\n+++ b/x.ts\n@@ -1 +1 @@\n-const a = 1\n+const a = 2\n' },
        { type: 'diff', patch: '--- a/x.ts\n+++ b/x.ts\n@@ -1 +1 @@\n-const a = 1\n+const a = 2\n' },
        { type: 'choice', id: 'c', label: title, help: long, optional: true, options: [{ id: 'x', name: title, summary: long }, { id: 'y', name: 'Y' }] },
        { type: 'field', id: 'f', label: title, help: long, optional: true },
        { type: 'group', title, folded: true, blocks: [{ type: 'text', body: long }] },
        { type: 'group', title, blocks: [{ type: 'text', body: long }, { type: 'text', body: 'Short.' }] },
      ],
    },
  },
  options: {
    type: 'options',
    data: {
      summary: long,
      questions: [{ id: 'q', title, why: long, options: [{ id: 'a', name: title, summary: long, recommended: true, why: long, cost: title }, { id: 'b', name: 'B', summary: long }] }],
    },
    state: { result: { heading: title, text: long, rows: [{ name: title, outcome: 'ok' }] } },
  },
  plan: { type: 'plan', data: { summary: 'Short.', sections: [{ heading: title, body: long }, { heading: 'Short', body: long }, { heading: `One ${'x'.repeat(90)}`, body: 'Short.' }], questions: [] } },
  decisions: { type: 'decisions', data: { asks: [{ id: 'a', name: title, kind: 'Kind', change: long, reason: long, ifRejected: long, risk: long }, { id: 'b', name: title, kind: 'Kind', change: long, choices: [{ name: title.slice(0, 80), effect: long, recommended: true, why: long }, { name: 'B', effect: 'Short.' }] }] } },
  draft: {
    type: 'draft',
    data: { drafts: [{ id: 'a', target: title, name: title, why: long, recommend: 'approve', text: long, markdown: true, url: 'https://example.com/d' }, { id: 'b', target: 'T', name: 'Short', why: long, recommend: 'skip', text: long, editable: false }] },
  },
  checks: {
    type: 'checks',
    data: { summary: long },
    state: { order: ['a', 'b', 'c', 'd'], steps: { a: { name: title, state: 'pass', detail: long }, b: { name: 'B', state: 'pass' }, c: { name: 'C', state: 'pass' }, d: { name: 'D', state: 'fail', detail: `\`\`\`\n${long}\n\`\`\`` } } },
  },
}

for (const touch of [false, true]) test(`nothing_lies_under_the_item_icons${touch ? ' on touch' : ''}`, async ({ browser }) => {
  test.setTimeout(120_000)
  const context = await browser.newContext({ hasTouch: touch, isMobile: touch })
  const page = await context.newPage()
  await context.route('https://example.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>Linked</title>' }))
  for (const [id, { type, data, state }] of Object.entries(CORNERS)) await publish(svc, id, type, `Page ${id}`, data, state)
  await pair(page, svc, '/pages/links')

  for (const width of [1280, 600, 375, 320]) {
    await page.setViewportSize({ width, height: 900 })
    for (const id of Object.keys(CORNERS)) {
      await page.goto(`${svc.origin}/pages/${id}`)
      await expect(article(page).locator('.comment-tools').first()).toBeAttached()
      await expect(page.locator('.page-head h1')).toHaveText(`Page ${id}`)
      expect(await underIcons(page), `${id} at ${width}`).toEqual([])
      const sideways = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
      expect(sideways, `${id} at ${width} scrolls sideways`).toBeLessThanOrEqual(0)
    }

    // A link ending the first line opens, and no box does.
    await page.goto(`${svc.origin}/pages/links`)
    for (const scope of [article(page).locator('.summary'), article(page).locator('.block-text')]) {
      const word = await lastOfFirstLine(scope)
      const popup = page.waitForEvent('popup')
      await clickWords(page, scope, word)
      const opened = await popup
      expect(opened.url(), `at ${width}`).toBe(`https://example.com/${word}`)
      await opened.close()
      await expect(page.locator('.comment-box')).toHaveCount(0)
    }

    // A highlighted word there opens its thread.
    await page.goto(`${svc.origin}/pages/words`)
    const texts: [Locator, Record<string, unknown>, string, string][] = [
      [article(page).locator('.summary'), { kind: 'summary' }, 'summary', wordy('s')],
      [article(page).locator('.block-text'), { kind: 'block', type: 'text', path: [0] }, 'body', wordy('t')],
      [article(page).locator('.block-table thead'), { kind: 'block', type: 'table', path: [1] }, 'cells', 'FirstSecondThirdLastone'],
    ]
    for (const [scope, item, part, text] of texts) {
      const word = item.type === 'table' ? 'Lastone' : await lastOfFirstLine(scope)
      await commentAt(page, 'words', 1, on(item, part, word, text.indexOf(word)), `On ${word}`)
      await expect.poll(() => highlighted(page)).toContain(word)
      await clickWords(page, scope, word)
      await expect(pinnedCard(page), `${word} at ${width}`).toHaveAccessibleName(`Thread: ${word}`)
      await expect(page.locator('.comment-box')).toHaveCount(0)
      await page.keyboard.press('Escape')
      await expect(pinnedCard(page)).toHaveCount(0)
    }
    await page.evaluate(() => document.getSelection()?.removeAllRanges())
  }
  await context.close()
})

test('narrow_diff_header_keeps_its_path', async ({ page }) => {
  await publish(svc, 'path', 'blocks', 'Path', {
    blocks: [{ type: 'diff', patch: 'diff --git a/src/x.ts b/src/x.ts\n--- a/src/x.ts\n+++ b/src/x.ts\n@@ -1 +1 @@\n-const a = 1\n+const a = 2\n' }],
  })
  await pair(page, svc, '/pages/path')
  await page.setViewportSize({ width: 320, height: 900 })
  const head = article(page).locator('.diff-head')
  await expect(head.locator('.diff-path')).toHaveText(/src\/x\.ts/)
  // The whole path reads, on the icons' line; the counts and buttons are on the next.
  expect(await head.locator('.diff-path').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0)
  const [path, copy, tools] = [await head.locator('.diff-path').boundingBox(), await head.locator('.code-copy').boundingBox(), await article(page).locator('.block .comment-tools').boundingBox()]
  if (!path || !copy || !tools) throw new Error('not drawn')
  expect(copy.y).toBeGreaterThanOrEqual(tools.y + tools.height - 0.5)
  expect(path.y + path.height).toBeLessThanOrEqual(copy.y)
  expect(copy.x + copy.width).toBeLessThanOrEqual(320 - 24)
})

test('item_icons_skip_what_takes_no_comment', async ({ page }) => {
  const long = 'x'.repeat(201)
  await publish(svc, 'long', 'checks', 'Long', {}, {
    order: ['build', long],
    steps: { build: { name: 'Build', state: 'pass' }, [long]: { name: 'Too Long', state: 'pass' } },
  })
  await pair(page, svc, '/pages/long')
  await expect(article(page).locator('.step')).toHaveCount(2)
  await expect(article(page).locator('.comment-tools button')).toHaveCount(1)
  await expect(icon(page, 'Comment on Build')).toHaveCount(1)
  await publish(svc, 'other', 'options', 'Other', { questions: [{ ...CACHE.questions[0], other: true }] })
  await page.goto(`${svc.origin}/pages/other`)
  await expect(page.getByRole('radio', { name: 'Other', exact: true })).toBeVisible()
  await expect(icon(page, 'Comment on On Disk')).toHaveCount(1)
  await expect(icon(page, 'Comment on Other')).toHaveCount(0)
})

test('comment_controls_do_not_print', async ({ page }) => {
  await publish(svc, 'print', 'options', 'Print', CACHE)
  await pair(page, svc, '/pages/print')
  const controls = page.locator('.comment-tools:visible, .comment-tip:visible, .comment-control:visible')
  await select(page, option(page, 'On Disk').locator('.cons li'), 'clean-up job')
  await expect(commentControl(page)).toBeVisible()
  await icon(page, 'Comment on On Disk').hover()
  await expect(page.locator('.comment-tip')).toBeVisible()
  expect(await controls.count()).toBeGreaterThanOrEqual(6)
  await page.emulateMedia({ media: 'print' })
  await expect(controls).toHaveCount(0)
})

test('open_comment_surfaces_do_not_print', async ({ page }) => {
  await publish(svc, 'paper', 'options', 'Paper', CACHE)
  await pair(page, svc, '/pages/paper')
  await commentAt(page, 'paper', 1, on(DISK, 'cons', 'clean-up', 8), 'Why?', true)
  await expect(page.locator('.reply-pill')).toBeVisible()
  const surfaces = page.locator('.thread-card:visible, .comment-box:visible, .comment-sheet:visible, .reply-pill:visible')
  const print = async (what: string) => {
    await expect(page.locator(what)).toBeVisible()
    await page.emulateMedia({ media: 'print' })
    await expect(surfaces, what).toHaveCount(0)
    await page.emulateMedia({ media: 'screen' })
    await expect(page.locator(what)).toBeVisible()
  }
  await marker(page, 'clean-up').click()
  await print('.thread-card')
  await page.keyboard.press('Escape')
  await icon(page, 'Comment on On Disk').click()
  await print('.comment-box')
  // Both in the sheet.
  await page.setViewportSize({ width: 375, height: 800 })
  await print('.comment-sheet .comment-box')
  await page.keyboard.press('Escape')
  await marker(page, 'clean-up').click()
  await print('.comment-sheet .thread-card')
})

test('comment_on_a_whole_item', async ({ page }) => {
  await publish(svc, 'whole', 'options', 'Whole', CACHE)
  await pair(page, svc, '/pages/whole')
  await option(page, 'On Disk').hover()
  await icon(page, 'Comment on On Disk').click()
  const box = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
  await expect(box.locator('.comment-box-quote')).toHaveText('On Disk')
  await expect(box.getByRole('textbox', { name: 'Comment' })).toBeFocused()
  // Under the icon.
  const [at, under] = [await icon(page, 'Comment on On Disk').boundingBox(), await box.boundingBox()]
  if (!at || !under) throw new Error('not drawn')
  expect(under.y).toBeGreaterThanOrEqual(at.y + at.height)
  expect(under.y).toBeLessThanOrEqual(at.y + at.height + 16)
  // They stay in sight while the box is open, with the pointer elsewhere.
  await page.mouse.move(2, 2)
  await frames(page)
  expect(await iconsShown(page)).toEqual(['Comment on On Disk'])

  await page.keyboard.type('Why not both?')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(icon(page, 'Comment on On Disk')).toBeFocused()
  await expect(rows(page)).toHaveCount(1)
  await expect.poll(async () => (await take()).map(({ kind, data, anchor }) => ({ kind, data, anchor }))).toEqual([
    { kind: 'comment', data: { text: 'Why not both?' }, anchor: { item: DISK, quote: 'On Disk' } },
  ])

  // Cancel and Escape give focus back to the icon too.
  for (const close of ['Cancel', 'Escape']) {
    await icon(page, 'Comment on On Disk').click()
    await expect(box.getByRole('textbox', { name: 'Comment' })).toBeFocused()
    if (close === 'Cancel') await box.getByRole('button', { name: 'Cancel', exact: true }).click()
    else await page.keyboard.press('Escape')
    await expect(box).toHaveCount(0)
    await expect(icon(page, 'Comment on On Disk'), close).toBeFocused()
  }
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

test('item_icons_always_show_on_touch', async ({ browser }) => {
  await publish(svc, 'touch', 'options', 'Touch', CACHE)
  const context = await browser.newContext({ viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true })
  try {
    const page = await context.newPage()
    await pair(page, svc, '/pages/touch')
    await expect(option(page, 'On Disk')).toBeVisible()
    expect(await page.evaluate(() => matchMedia('(hover: none)').matches)).toBe(true)
    // The summary, the question and its two options.
    expect(await iconsShown(page)).toEqual([
      'Comment on Two choices block the plan.',
      'Comment on Where Does the Cache Live?',
      'Comment on On Disk',
      'Comment on In Memory',
    ])
    const buttons = await article(page).locator('.comment-tools button').all()
    expect(buttons).toHaveLength(4)
    for (const button of buttons) {
      const box = await button.boundingBox()
      expect(box?.width).toBeGreaterThanOrEqual(40)
      expect(box?.height).toBeGreaterThanOrEqual(40)
    }
    // Nothing lies under them.
    expect(await underIcons(page)).toEqual([])
    for (const [id, { type, data, state }] of Object.entries(CORNERS)) {
      await publish(svc, id, type, `Page ${id}`, data, state)
      await page.goto(`${svc.origin}/pages/${id}`)
      await expect(page.locator('.page-head h1')).toHaveText(`Page ${id}`)
      await expect(article(page).locator('.comment-tools').first()).toBeAttached()
      expect(await underIcons(page), id).toEqual([])
      // A step keeps its number.
      const steps = await article(page).locator('.step').evaluateAll((all) => all.map((li) => getComputedStyle(li).display))
      expect(steps.filter((display) => !display.includes('list-item'))).toEqual([])
      const sideways = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
      expect(sideways, `${id} scrolls sideways`).toBeLessThanOrEqual(0)
    }
  } finally {
    await context.close()
  }
})

test('item_icons_never_pick_the_option', async ({ page }) => {
  await publish(svc, 'never', 'options', 'Never', CACHE)
  await pair(page, svc, '/pages/never')
  const radio = page.getByRole('radio', { name: 'On Disk', exact: true })
  await option(page, 'On Disk').hover()
  await icon(page, 'Comment on On Disk').click()
  const box = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
  await expect(box).toBeVisible()
  await expect(radio).not.toBeChecked()
  await page.keyboard.press('Escape')
  await expect(box).toHaveCount(0)

  // 4 px beside each side of it: nothing.
  const comment = await icon(page, 'Comment on On Disk').boundingBox()
  if (!comment) throw new Error('not drawn')
  const middle = comment.y + comment.height / 2
  for (const [x, y] of [
    [comment.x - 4, middle],
    [comment.x + comment.width + 4, middle],
    [comment.x + 10, comment.y + comment.height + 4],
  ] as const) {
    await page.mouse.click(x, y)
    await frames(page)
    await expect(radio).not.toBeChecked()
    await expect(page.locator('.comment-box')).toHaveCount(0)
  }

  await clickWords(page, option(page, 'On Disk').locator('.md p'), 'Survives')
  await expect(radio).toBeChecked()
})

test('one_comment_button_from_both_places', async ({ page }) => {
  await publish(svc, 'one', 'options', 'One', CACHE)
  await pair(page, svc, '/pages/one')
  // From a selection.
  await select(page, option(page, 'On Disk').locator('.cons li'), 'clean-up job')
  await expect(commentControl(page).getByRole('button')).toHaveCount(1)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  let box = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
  await expect(box.locator('.comment-box-title')).toHaveText('Comment')
  await expect(box).not.toContainText('changes nothing')
  await expect(box.locator('.comment-box-quote')).toHaveText('clean-up job')
  await box.getByRole('textbox', { name: 'Comment', exact: true }).fill('Which job?')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(page.locator('.comment-status')).toHaveText('Comment sent')
  // From an item's icon, the only one it has.
  await option(page, 'In Memory').hover()
  await expect(option(page, 'In Memory').locator('.comment-tools button')).toHaveCount(1)
  await icon(page, 'Comment on In Memory').click()
  box = page.getByRole('form', { name: 'Comment on In Memory', exact: true })
  await box.getByRole('textbox', { name: 'Comment', exact: true }).fill('How big?')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(rows(page)).toHaveCount(2)
  // Nothing on the page offers to ask, and a question is a comment like any other: no tag, no pill.
  await expect(page.getByRole('button', { name: /^Ask/ })).toHaveCount(0)
  await expect(page.locator('.tag.ask')).toHaveCount(0)
  await expect(page.locator('.reply-pill')).toHaveCount(0)

  const taken: Awaited<ReturnType<typeof take>> = []
  await expect.poll(async () => taken.push(...(await take()))).toBe(2)
  expect(taken.map(({ kind, data, anchor }) => ({ kind, data, anchor }))).toEqual([
    { kind: 'comment', data: { text: 'Which job?' }, anchor: on(DISK, 'cons', 'clean-up job', 8) },
    { kind: 'comment', data: { text: 'How big?' }, anchor: { item: { ...DISK, id: 'memory' }, quote: 'In Memory' } },
  ])
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

test('earlier_asks_keep_their_tag_and_pill', async ({ page }) => {
  await publish(svc, 'ask', 'options', 'Ask', CACHE)
  await pair(page, svc, '/pages/ask')
  // As a tab opened before the update still sends them.
  await commentAt(page, 'ask', 1, on(DISK, 'cons', 'clean-up job', 8), 'Which job?', true)
  await commentAt(page, 'ask', 1, { item: { ...DISK, id: 'memory' }, quote: 'In Memory' }, 'How big?', true)
  await expect(rows(page)).toHaveCount(2)
  await expect(rows(page).locator('.tag.ask')).toHaveText(['Ask', 'Ask'])
  await expect(page.locator('.reply-pill')).toContainText('Waiting for 2 answers')
  const taken: Awaited<ReturnType<typeof take>> = []
  await expect.poll(async () => taken.push(...(await take()))).toBe(2)
  expect(taken.map(({ data }) => data)).toEqual([
    { text: 'Which job?', ask: true },
    { text: 'How big?', ask: true },
  ])
  for (const quote of ['clean-up job', 'In Memory']) {
    await rows(page).filter({ hasText: quote }).getByRole('button', { name: `Show: ${quote}`, exact: true }).click()
    await expect(pinnedCard(page)).toHaveAccessibleName(`Thread: ${quote}`)
    await expect(pinnedCard(page).locator('.tag.ask')).toHaveText('Ask')
  }
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

/** An empty part of the page, beside its column. */
const margin = (page: Page) => page.mouse.click(12, 520)

/** The CACHE page with a thread on each option, the first with a stored comment on "clean-up job", at 1,280 px. */
async function twoThreads(page: Page, id: string): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 900 })
  await publish(svc, id, 'options', 'Outside', CACHE)
  await pair(page, svc, `/pages/${id}`)
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, id, 1, on(DISK, 'cons', 'clean-up job', 8), 'Which job?')
  await commentAt(page, id, 1, on({ ...DISK, id: 'memory' }, 'summary', 'restart', 16), 'Any restart?')
  await expect.poll(() => highlighted(page)).toEqual(['clean-up job', 'restart'])
  await frames(page)
}

test('click_outside_closes_a_pinned_thread', async ({ page }) => {
  await twoThreads(page, 'out')
  await marker(page, 'restart').click()
  const card = pinnedCard(page)
  await card.getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('Half a reply')
  // The click does its own work too: it picks the option.
  await clickWords(page, option(page, 'On Disk').locator('.md p'), 'Survives')
  await expect(card).toHaveCount(0)
  await expect(page.getByRole('radio', { name: 'On Disk', exact: true })).toBeChecked()
  await expect(marker(page, 'restart')).not.toBeFocused()

  await marker(page, 'restart').click()
  await expect(card.getByRole('textbox', { name: 'Reply' })).toHaveValue('Half a reply')
  await margin(page)
  await expect(card).toHaveCount(0)
  await expect(marker(page, 'restart')).not.toBeFocused()

  // A toast is outside too.
  await marker(page, 'restart').click()
  await expect(card).toBeVisible()
  await publish(svc, 'out-toast', 'options', 'Another Question', CACHE)
  const toast = page.getByRole('status', { name: 'Notifications' }).locator('.toast', { hasText: 'Another Question' })
  await toast.click({ position: { x: 4, y: 4 } })
  await expect(card).toHaveCount(0)
  expect(await take().then((all) => all.map((a) => a.kind))).toEqual(['comment', 'comment'])
})

test('click_outside_keeps_what_is_not_a_click', async ({ page }) => {
  await twoThreads(page, 'drag')
  await marker(page, 'restart').click()
  const card = pinnedCard(page)
  const stays = async (what: string) => {
    await frames(page)
    await expect(card, what).toHaveAccessibleName('Thread: restart')
  }
  await expect(card).toBeVisible()
  await select(page, option(page, 'On Disk').locator('.md p'), 'Survives a restart')
  expect(await selectedText(page)).toBe('Survives a restart')
  await stays('a drag over words')

  const box = await card.boundingBox()
  if (!box) throw new Error('not drawn')
  await page.mouse.move(box.x + box.width / 2, box.y + box.height - 6)
  await page.mouse.down()
  await page.mouse.move(12, 520, { steps: 5 })
  await page.mouse.up()
  await stays('a drag out of the card')

  await page.keyboard.down('Shift')
  await margin(page)
  await page.keyboard.up('Shift')
  await stays('a click with Shift')

  // From the keyboard, a button that opens a dialog, and a click in that.
  await page.locator('.page-head').getByRole('button', { name: 'Delete', exact: true }).press('Enter')
  const confirm = page.getByRole('alertdialog', { name: 'Delete this page?' })
  await confirm.getByRole('button', { name: 'Cancel' }).click()
  await expect(confirm).toHaveCount(0)
  await stays('a dialog')

  await page.keyboard.press('ControlOrMeta+k')
  const finder = page.getByRole('dialog', { name: 'Find a Page' })
  await finder.getByRole('combobox').click()
  await page.keyboard.press('Escape')
  await expect(finder).toHaveCount(0)
  await stays('the finder')

  await margin(page)
  await expect(card).toHaveCount(0)
})

test('click_outside_keeps_a_box_with_text', async ({ page }) => {
  await publish(svc, 'boxed', 'options', 'Boxed', CACHE)
  await pair(page, svc, '/pages/boxed')
  const box = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
  await icon(page, 'Comment on On Disk').click()
  await expect(box.getByRole('textbox')).toBeFocused()
  await margin(page)
  await expect(box).toHaveCount(0)
  await expect(icon(page, 'Comment on On Disk')).not.toBeFocused()

  await icon(page, 'Comment on On Disk').click()
  await page.keyboard.type('Not lost')
  await margin(page)
  await frames(page)
  await expect(box.getByRole('textbox')).toHaveValue('Not lost')
})

test('click_outside_leaves_what_it_opens', async ({ page }) => {
  await twoThreads(page, 'opens')
  const card = pinnedCard(page)
  const show = (quote: string) => rows(page).getByRole('button', { name: `Show: ${quote}`, exact: true })
  await marker(page, 'restart').click()
  await expect(card).toHaveAccessibleName('Thread: restart')
  // An item's icon: its box, and the thread is gone.
  await option(page, 'On Disk').hover()
  await icon(page, 'Comment on On Disk').click()
  await expect(card).toHaveCount(0)
  await expect(page.getByRole('form', { name: 'Comment on On Disk', exact: true }).getByRole('textbox')).toBeFocused()
  await page.keyboard.press('Escape')

  // Show in the list: the thread it names, twice over.
  await marker(page, 'restart').click()
  await expect(card).toHaveAccessibleName('Thread: restart')
  for (let i = 0; i < 2; i++) {
    await show('clean-up job').click()
    await frames(page)
    await expect(card).toHaveAccessibleName('Thread: clean-up job')
  }
  // Another highlight: its thread.
  await clickWords(page, option(page, 'In Memory').locator('.md p'), 'restart')
  await frames(page)
  await expect(card).toHaveAccessibleName('Thread: restart')
})

test('double_click_on_send_keeps_the_new_thread', async ({ page }) => {
  await twoThreads(page, 'double')
  // Narrow enough that Send lies over the page's column.
  await page.setViewportSize({ width: 1000, height: 900 })
  await frames(page)
  const card = pinnedCard(page)
  // A click on a highlight, which a double-click there would take back.
  await clickWords(page, option(page, 'In Memory').locator('.md p'), 'restart')
  await expect(card).toHaveAccessibleName('Thread: restart')
  await icon(page, 'Comment on On Disk').press('Enter')
  const box = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
  await expect(box.getByRole('textbox')).toBeFocused()
  await page.keyboard.type('Sent twice?')
  await box.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
  const at = await box.getByRole('button', { name: 'Send', exact: true }).boundingBox()
  if (!at) throw new Error('not drawn')
  // The second click lands on what the box was over.
  await page.mouse.dblclick(at.x + at.width / 2, at.y + at.height / 2)
  await expect(box).toHaveCount(0)
  await frames(page)
  await expect(card).toHaveAccessibleName('Thread: On Disk')
  await expect(rows(page)).toHaveCount(3)
})

test('long_answer_under_a_whole_quote_counts_as_read', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 })
  const words = wordy('quoted', 55)
  const [question] = CACHE.questions
  await publish(svc, 'under', 'options', 'Under', { questions: [{ ...question, options: [{ id: 'disk', name: 'On Disk', summary: words }] }] })
  await pair(page, svc, '/pages/under')
  await expect(option(page, 'On Disk')).toBeVisible()
  // Long enough to push the answer below the card's fold.
  const id = await commentAt(page, 'under', 1, on(DISK, 'summary', words), `Why so? ${wordy('asked', 60)}`, true)
  await take()
  await markers(page).click()
  const card = pinnedCard(page)
  await card.locator('.thread-card-quote').getByRole('button').click()
  await expect(card.locator('.whole')).toHaveCount(1)
  await reply(svc, 'under', id, Array.from({ length: 60 }, (_, i) => `Paragraph ${i + 1}.`).join('\n\n'))
  await expect(card).toContainText('Paragraph 60.')
  const pill = page.locator('.reply-pill')
  await expect(pill).toContainText('The agent answered')
  await page.waitForTimeout(900)
  await expect(pill).toContainText('The agent answered')
  await card.evaluate((el) => el.scrollTo(0, 700))
  await expect(pill).toHaveCount(0)
})

test('sliver_of_an_answer_in_a_hover_card_stays_unread', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 900 })
  await publish(svc, 'sliver', 'options', 'Sliver', CACHE)
  await pair(page, svc, '/pages/sliver')
  await expect(option(page, 'On Disk')).toBeVisible()
  const whole = { item: DISK, quote: 'On Disk' }
  const first = await commentAt(page, 'sliver', 1, whole, 'First?', true)
  const second = await commentAt(page, 'sliver', 1, whole, 'Second?', true)
  await take()
  const long = (n: number) => Array.from({ length: n }, (_, i) => `Paragraph ${i + 1}.`).join('\n\n')
  await reply(svc, 'sliver', first, long(6))
  await reply(svc, 'sliver', second, long(40))
  const pill = page.locator('.reply-pill')
  await expect(pill).toContainText('The agent answered')
  await itemMarker(page, 'On Disk').focus()
  const card = page.locator('.thread-card')
  await expect(card.locator('.thread-card-thread')).toHaveCount(2)
  await frames(page)
  // The second answer's first lines show at the card's foot, and no more.
  const showing = await card.evaluate((el) => {
    const [, thread] = el.querySelectorAll('.thread-card-thread')
    const answer = [...thread!.querySelectorAll('.thread-card-entry')].at(-1)!
    return el.getBoundingClientRect().bottom - answer.getBoundingClientRect().top
  })
  expect(showing).toBeGreaterThan(20)
  expect(showing).toBeLessThan(200)
  await page.waitForTimeout(1500)
  await expect(pill).toContainText('The agent answered')
  await card.evaluate((el) => el.scrollTo(0, el.scrollHeight))
  await expect(pill).toHaveCount(0)
})

test('blank_box_tap_on_a_highlight_never_picks', async ({ browser }) => {
  const context = await browser.newContext({ hasTouch: true, viewport: { width: 430, height: 1250 } })
  const page = await context.newPage()
  await publish(svc, 'tapped', 'options', 'Tapped', CACHE)
  await pair(page, svc, '/pages/tapped')
  await expect(option(page, 'In Memory')).toBeVisible()
  await commentAt(page, 'tapped', 1, on({ ...DISK, id: 'memory' }, 'summary', 'after each', 5), 'Each?')
  await expect.poll(() => highlighted(page)).toEqual(['after each'])
  await icon(page, 'Comment on In Memory').tap()
  const box = page.getByRole('form', { name: 'Comment on In Memory', exact: true })
  await expect(box).toBeVisible()
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
  await frames(page)
  const end = await page.evaluate(() => window.scrollY)
  const at = await boxOf(option(page, 'In Memory').locator('.md p'), 'after each')
  // The words were in view there, so finding them scrolled nothing.
  expect(await page.evaluate(() => window.scrollY)).toBe(end)
  await page.touchscreen.tap((at.left + at.right) / 2, (at.top + at.bottom) / 2)
  await expect(box).toHaveCount(0)
  await expect(pinnedCard(page)).toHaveAccessibleName('Thread: after each')
  await expect(page.getByRole('radio', { checked: true })).toHaveCount(0)
  // The page did move as the box closed.
  expect(end).toBeGreaterThan(await page.evaluate(() => document.documentElement.scrollHeight - innerHeight - (parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--ao-sheet-inset')) || 0)))
  await context.close()
})

test('item_icons_take_one_tab_stop_per_question', async ({ page }) => {
  await publish(svc, 'tabs', 'options', 'Tabs', TWO)
  await pair(page, svc, '/pages/tabs')
  await expect(option(page, 'First A')).toBeVisible()
  await article(page).getByRole('heading', { level: 1 }).focus()
  const stops: string[] = []
  for (let i = 0; i < 40; i++) {
    await page.keyboard.press('Tab')
    const at = await focusedName(page)
    if (/^Comment on /.test(at)) stops.push(at)
    if (at === 'Submit Decisions') break
  }
  expect(stops).toEqual(['Comment on First Question', 'Comment on Second Question'])
  expect(await focusedName(page)).toBe('Submit Decisions')

  // The arrows reach all four of the first question's, and stay inside it.
  await icon(page, 'Comment on First Question').focus()
  const seen = [await focusedName(page)]
  for (const key of ['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowDown', 'ArrowDown']) {
    await page.keyboard.press(key)
    seen.push(await focusedName(page))
  }
  expect(seen).toEqual([
    'Comment on First Question',
    'Comment on First Question',
    'Comment on First A',
    'Comment on First A',
    'Comment on First B',
    'Comment on First C',
  ])
  // Only the item with focus shows its icons.
  await page.mouse.move(2, 2)
  await expect.poll(() => iconsShown(page)).toEqual(['Comment on First C'])
  await page.keyboard.press('ArrowDown')
  expect(await focusedName(page)).toBe('Comment on First C')
  await page.keyboard.press('Home')
  expect(await focusedName(page)).toBe('Comment on First Question')
  await page.keyboard.press('End')
  expect(await focusedName(page)).toBe('Comment on First C')
  // Left there, the question is still one stop: Tab leaves it, and Shift and Tab come back to where it was.
  await page.keyboard.press('Tab')
  expect(await focusedName(page)).toBe('Comment on Second Question')
  await page.keyboard.press('Shift+Tab')
  expect(await focusedName(page)).toBe('Comment on First C')
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

test('whole_item_comment_works_from_keyboard', async ({ page }) => {
  await publish(svc, 'keys', 'options', 'Keys', TWO)
  await pair(page, svc, '/pages/keys')
  await expect(option(page, 'First A')).toBeVisible()
  await article(page).getByRole('heading', { level: 1 }).focus()
  for (let i = 0; i < 12 && (await focusedName(page)) !== 'Comment on First Question'; i++) await page.keyboard.press('Tab')
  await page.keyboard.press('ArrowDown')
  await expect(icon(page, 'Comment on First A')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('form', { name: 'Comment on First A', exact: true }).getByRole('textbox')).toBeFocused()
  await page.keyboard.type('Looks right.')
  await page.keyboard.press('Enter')
  // Its thread opens, and leaves focus on the icon (rewriting-state-and-sent-threads D7).
  await expect(pinnedCard(page)).toContainText('Looks right.')
  await expect(icon(page, 'Comment on First A')).toBeFocused()
  await expect.poll(async () => (await take()).map((a) => a.anchor)).toEqual([
    { item: { kind: 'option', of: 'first', id: 'a' }, quote: 'First A' },
  ])
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

test('first_whole_item_comment_shows_its_thread', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await publish(svc, 'first', 'options', 'First', CACHE)
  await pair(page, svc, '/pages/first')
  await expect(option(page, 'On Disk')).toBeVisible()
  // The page has no comment, so nothing has been drawn for them yet.
  await expect(page.locator('.comment-layer')).toHaveCount(0)
  await icon(page, 'Comment on On Disk').press('Enter')
  await expect(page.getByRole('form', { name: 'Comment on On Disk', exact: true }).getByRole('textbox')).toBeFocused()
  await page.keyboard.type('Why this one?')
  const scroll = await page.evaluate(() => scrollY)
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toHaveAccessibleName('Thread: On Disk')
  await expect(card).toContainText('Why this one?')
  await expect(icon(page, 'Comment on On Disk')).toBeFocused()
  // Beside the option, over neither its new marker nor the icon with focus.
  const beside = async (what: string) => {
    await card.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
    const [at, of] = [await card.boundingBox(), await option(page, 'On Disk').boundingBox()]
    if (!at || !of) throw new Error('not drawn')
    for (const clear of [itemMarker(page, 'On Disk'), icon(page, 'Comment on On Disk')]) {
      const box = await clear.boundingBox()
      if (!box) throw new Error('not drawn')
      const over = box.x < at.x + at.width && at.x < box.x + box.width && box.y < at.y + at.height && at.y < box.y + box.height
      expect(over, `${what}: ${JSON.stringify({ at, box })}`).toBe(false)
    }
    return { at, of }
  }
  const { at, of } = await beside('sent')
  expect(at.y).toBeGreaterThanOrEqual(of.y - 1)
  expect(at.y).toBeLessThan(of.y + of.height)
  expect(await page.evaluate(() => scrollY)).toBe(scroll)
  // In a window too short for a card at its usual place, and back.
  for (const height of [400, 900]) {
    await page.setViewportSize({ width: 1280, height })
    await frames(page)
    await beside(`${height} high`)
  }
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

test('stepping_keeps_a_sent_cards_place', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 420 })
  await publish(svc, 'steps', 'options', 'Steps', CACHE)
  await pair(page, svc, '/pages/steps')
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, 'steps', 1, { item: DISK, quote: 'On Disk' }, 'The first')
  await expect(itemMarker(page, 'On Disk')).toBeVisible()
  await icon(page, 'Comment on On Disk').press('Enter')
  await page.keyboard.type('The second')
  // Low in the window, where the card is held by its bottom edge.
  await icon(page, 'Comment on On Disk').evaluate((el) => window.scrollBy(0, el.getBoundingClientRect().top - 300))
  await frames(page)
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toContainText('The second')
  const place = () => card.evaluate(async (el) => {
    await Promise.all(el.getAnimations().map((a) => a.finished))
    return [el.style.top, el.style.bottom, el.style.left]
  })
  const at = await place()
  expect(at[0]).toBe('auto')
  await card.getByRole('button', { name: 'Previous', exact: true }).press('Enter')
  await expect(card).toContainText('The first')
  await frames(page)
  expect(await place()).toEqual(at)
  await expect(card.getByRole('button', { name: 'Previous', exact: true })).toBeFocused()
})

test('held_enter_opens_no_second_box', async ({ page }) => {
  await publish(svc, 'held', 'options', 'Held', CACHE)
  await pair(page, svc, '/pages/held')
  await icon(page, 'Comment on On Disk').press('Enter')
  const box = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
  await expect(box.getByRole('textbox')).toBeFocused()
  await page.keyboard.type('Sent once.')
  // Held down: the first press sends, and the rest reach the icon, which has focus again.
  await page.keyboard.down('Enter')
  await expect(icon(page, 'Comment on On Disk')).toBeFocused()
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await frames(page)
  await expect(box).toHaveCount(0)
  await expect(pinnedCard(page)).toContainText('Sent once.')
  await expect(rows(page)).toHaveCount(1)
  // A new press opens it as ever.
  await page.keyboard.press('Enter')
  await expect(box).toBeVisible()
})

test('held_enter_on_another_icon_sends_nothing', async ({ page }) => {
  await publish(svc, 'moved', 'options', 'Moved', CACHE)
  await pair(page, svc, '/pages/moved')
  await icon(page, 'Comment on On Disk').press('Enter')
  await page.keyboard.type('Half a comment')
  await icon(page, 'Comment on In Memory').focus()
  // The first press moves the box to the other item; the rest reach its text box.
  await page.keyboard.down('Enter')
  const box = page.getByRole('form', { name: 'Comment on In Memory', exact: true })
  await expect(box.getByRole('textbox')).toBeFocused()
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await frames(page)
  await expect(box.getByRole('textbox')).toHaveValue('Half a comment')
  await expect(rows(page)).toHaveCount(0)
  await page.keyboard.press('Enter')
  await expect(rows(page)).toHaveCount(1)
})

test('tab_from_a_form_selection_reaches_comment', async ({ page }) => {
  await publish(svc, 'from', 'options', 'From', CACHE)
  await pair(page, svc, '/pages/from')
  await select(page, option(page, 'On Disk').locator('.cons li'), 'clean-up job')
  await expect(commentControl(page)).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(commentControl(page).getByRole('button', { name: 'Comment', exact: true })).toBeFocused()
  expect(await selectedText(page)).toBe('clean-up job')
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

test('comment_on_selected_words_on_every_page_type', async ({ page }) => {
  test.setTimeout(90_000)
  const problems = await watchForScript(page)
  const cases: {
    type: string
    data: unknown
    state?: unknown
    scope: string
    quote: string
    form: string
    anchor: Anchor
    triple?: boolean
  }[] = [
    {
      type: 'options',
      data: CACHE,
      scope: '.cons li',
      quote: 'clean-up job',
      form: 'Comment on On Disk',
      anchor: on(DISK, 'cons', 'clean-up job', 8),
    },
    {
      type: 'decisions',
      data: { asks: [{ id: 'volume', name: 'Delete the Old Volume', change: 'Delete the data claim.', reason: 'Nothing mounts it.', ifRejected: 'It stays.', risk: 'Saved data is lost.' }] },
      scope: '.ask .field:last-of-type',
      quote: 'data is lost',
      form: 'Comment on Delete the Old Volume',
      anchor: on({ kind: 'ask', id: 'volume' }, 'risk', 'data is lost', 6),
    },
    {
      type: 'plan',
      data: { sections: [{ heading: 'Gate the Ingress', body: 'Add the gate to one ingress.' }], questions: [] },
      scope: '.plan-section p',
      quote: 'Add the gate to one ingress.',
      form: 'Comment on Gate the Ingress',
      anchor: on({ kind: 'section', index: 0, heading: 'Gate the Ingress' }, 'body', 'Add the gate to one ingress.'),
      triple: true,
    },
    {
      type: 'draft',
      data: {
        drafts: [{ id: 'pr', target: 'PR Description', name: 'Lower the Sampling', markdown: true, text: 'Drops **sampling** to one in ten.' }],
      },
      scope: '.draft-text',
      quote: 'one in ten',
      form: 'Comment on Lower the Sampling',
      anchor: on({ kind: 'draft', id: 'pr' }, 'text', 'one in ten', 18),
    },
    {
      type: 'blocks',
      data: { blocks: [{ type: 'table', id: 'runs', caption: 'Final Numbers', columns: ['Run', 'Loss'], rows: [['baseline run', 3]] }] },
      scope: 'td',
      quote: 'baseline run',
      form: 'Comment on Final Numbers',
      anchor: on({ kind: 'block', id: 'runs' }, 'cells', 'baseline run', 7),
    },
    {
      type: 'checks',
      data: {},
      state: { order: ['build'], steps: { build: { name: 'Build', state: 'pass', detail: 'Took forty seconds.' } } },
      scope: '.step-detail',
      quote: 'forty seconds',
      form: 'Comment on Build',
      anchor: on({ kind: 'step', id: 'build' }, 'detail', 'forty seconds', 5),
    },
    {
      type: 'report',
      data: { summary: 'The nightly run was slower.', format: 'markdown', body: 'One query took most of it.' },
      scope: '.summary',
      quote: 'nightly run',
      form: 'Comment on The nightly run was slower.',
      anchor: on({ kind: 'summary' }, 'summary', 'nightly run', 4),
    },
  ]
  for (const c of cases) await publish(svc, `on-${c.type}`, c.type, `On ${c.type}`, c.data, c.state)
  await pair(page, svc, '/')
  for (const c of cases) {
    await page.goto(`${svc.origin}/pages/on-${c.type}`)
    const scope = article(page).locator(c.scope)
    await expect(scope.first()).toContainText(c.quote)
    if (c.triple) await clickWords(page, scope, c.quote, 3)
    else await select(page, scope, c.quote)
    await send(page, c.form, `About ${c.type}`)
    await expect.poll(() => highlighted(page), c.type).toEqual([c.quote])
    await expect(marker(page, c.quote)).toHaveCount(1)
    const taken = await take()
    expect(taken.map((a) => a.kind)).toEqual(['comment'])
    expect(taken[0]?.anchor, c.type).toEqual(c.anchor)
    await expect(rows(page)).toContainText(c.quote)
  }
  expect(await problems()).toEqual([])
})

test('triple_click_before_code_offers_a_comment', async ({ page }) => {
  test.setTimeout(60_000)
  // The browser ends such a selection at the first code row, past the code bar's Copy, which can't be selected.
  const fenced = 'Run it like this.\n\n```sh\nrun --keep a\n```\n'
  const words = 'Run it like this.'
  const cases: { type: string; data: unknown; scope: string; anchor: Anchor }[] = [
    {
      type: 'blocks',
      data: { blocks: [{ type: 'text', id: 'how', body: words }, { type: 'code', id: 'cmd', language: 'sh', source: 'run --keep a' }] },
      scope: '.block[data-type="text"] p',
      anchor: on({ kind: 'block', id: 'how' }, 'body', words),
    },
    {
      type: 'blocks',
      data: {
        blocks: [
          { type: 'callout', id: 'warn', tone: 'warning', body: words },
          { type: 'code', id: 'cmd', language: 'sh', title: 'The Command', source: 'run --keep a' },
        ],
      },
      scope: '.callout [data-ao-part="body"] p',
      anchor: on({ kind: 'block', id: 'warn' }, 'body', words),
    },
    {
      type: 'blocks',
      data: { blocks: [{ type: 'text', id: 'how', body: fenced }] },
      scope: '.block[data-type="text"] p',
      anchor: on({ kind: 'block', id: 'how' }, 'body', words),
    },
    {
      type: 'draft',
      data: { drafts: [{ id: 'pr', target: 'PR Description', name: 'How to Run', markdown: true, text: fenced }] },
      scope: '.draft-text p',
      anchor: on({ kind: 'draft', id: 'pr' }, 'text', words),
    },
    {
      type: 'plan',
      data: { sections: [{ heading: 'Run It', body: fenced }], questions: [] },
      scope: '.plan-section p',
      anchor: on({ kind: 'section', index: 0, heading: 'Run It' }, 'body', words),
    },
    { type: 'checks', data: { summary: fenced }, scope: '.summary p', anchor: on({ kind: 'summary' }, 'summary', words) },
  ]
  for (const [i, c] of cases.entries()) await publish(svc, `code-${i}`, c.type, `Code ${i}`, c.data)
  await pair(page, svc, '/')
  for (const [i, c] of cases.entries()) {
    await page.goto(`${svc.origin}/pages/code-${i}`)
    const where = `${c.type} ${c.scope} (${i})`
    // Drawn whole: the rows are there to end in.
    await expect(article(page).locator('.code-row').first(), where).toBeVisible()
    await clickWords(page, article(page).locator(c.scope), words, 3)
    await expect(commentControl(page), where).toBeVisible()
    await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
    const box = page.getByRole('form', { name: /^Comment on / })
    await box.getByRole('textbox', { name: 'Comment' }).fill('Where?')
    await box.getByRole('button', { name: 'Send', exact: true }).click()
    await expect(marker(page, words), where).toHaveCount(1)
    expect((await take())[0]?.anchor, where).toEqual(c.anchor)
    // Drawn on the paragraph alone: the marker stands at its end, not at the code's.
    const line = await boxOf(article(page).locator(c.scope), words)
    const mark = await marker(page, words).evaluate((el) => el.getBoundingClientRect().toJSON() as Box)
    expect(Math.abs(mark.left - line.right), where).toBeLessThanOrEqual(4)
    expect(Math.abs(mark.top - line.top), where).toBeLessThanOrEqual(12)
  }
})

/** The page is drawn and its code has its colours: until then a report's text is still being replaced. */
async function coloured(page: Page): Promise<void> {
  await expect(page.locator('[data-ao-colour="done"]').first()).toBeAttached({ timeout: 15_000 })
  await expect(page.locator('[data-ao-colour="pending"]')).toHaveCount(0, { timeout: 15_000 })
  await frames(page)
}

/** 45 lines of code, of which 20 show, and seven files of one change each, of which the last two start collapsed. */
const FOLDED = Array.from({ length: 45 }, (_, i) => `const line${i + 1} = ${i + 1}`).join('\n')
const SEVEN_FILES = Array.from({ length: 7 }, (_, i) =>
  [`diff --git a/f${i + 1}.ts b/f${i + 1}.ts`, `--- a/f${i + 1}.ts`, `+++ b/f${i + 1}.ts`, '@@ -1,2 +1,2 @@', ' keep', `-was ${i + 1}`, `+now ${i + 1}`].join('\n'),
).join('\n')

test('triple_click_quotes_only_text_that_shows', async ({ page }) => {
  await publish(svc, 'shown', 'blocks', 'Shown', {
    blocks: [
      { type: 'code', id: 'code', language: 'ts', source: FOLDED },
      { type: 'diff', id: 'diff', patch: SEVEN_FILES },
      { type: 'text', id: 'after', body: 'After the code.' },
    ],
  })
  await publish(svc, 'body', 'report', 'Body', {
    format: 'markdown',
    body: `Before.\n\n\`\`\`ts\n${FOLDED}\n\`\`\`\n\nBetween.\n\n\`\`\`diff\n${SEVEN_FILES}\n\`\`\`\n\nAfter the code.\n`,
  })
  await pair(page, svc, '/')
  const file = (n: number) => ({ file: `f${n}.ts`, side: 'new', line: 2 })
  const cases = [
    // The line before a fold.
    { line: '.code-row[data-n="20"]', words: 'const line20 = 20', on: 'line20', code: { line: 20 } },
    // The last line of a file: the next one's header lines are kept hidden in place.
    { line: '.diff-file:nth-of-type(1) .diff-added', words: '+now 1', on: 'now', code: file(1) },
    // The same, with collapsed files after it.
    { line: '.diff-file:nth-of-type(5) .diff-added', words: '+now 5', on: 'now', code: file(5) },
  ]
  for (const id of ['shown', 'body']) {
    await page.goto(`${svc.origin}/pages/${id}`)
    await coloured(page)
    for (const { line, words, on, code } of cases) {
      const row = article(page).locator(line)
      await expect(row, `${id} ${words}`).toHaveCount(1)
      await clickWords(page, row, on, 3)
      await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
      const box = page.getByRole('form', { name: /^Comment on / })
      await expect(box.locator('.comment-box-quote'), `${id} ${words}`).toHaveText(words)
      await box.getByRole('textbox', { name: 'Comment' }).fill('Why?')
      await box.getByRole('button', { name: 'Send', exact: true }).click()
      await expect(marker(page, words)).toHaveCount(1)
      const [sent] = await take()
      expect(sent?.anchor?.quote).toBe(words)
      if (id === 'shown') expect(sent?.anchor).toMatchObject({ code })
      // Nothing folded has opened for it.
      await expect(article(page).getByRole('button', { name: 'Show all 45 lines' })).toBeVisible()
      await expect(article(page).locator('.diff-collapsed')).toHaveCount(2)
    }
  }
})

test('control_keeps_to_text_that_shows_in_a_report', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await publish(svc, 'body', 'report', 'Body', {
    format: 'markdown',
    body: `Before.\n\n\`\`\`ts\n${FOLDED}\n\`\`\`\n\n<details><summary>Sum line</summary>\n\nInside closed.\n\n</details>\n`,
  })
  await pair(page, svc, '/pages/body')
  await coloured(page)
  // Before a fold, it is level with the line selected, not with the lines hidden under it.
  const row = article(page).locator('.code-row[data-n="20"]')
  await clickWords(page, row, 'line20', 3)
  await expect(commentControl(page)).toBeVisible()
  const line = await boxOf(row, 'line20')
  const control = await commentControl(page).boundingBox()
  if (!control) throw new Error('the control has no box')
  expect(control.y).toBeLessThan(line.bottom)
  expect(control.y + control.height).toBeGreaterThan(line.top)
  // The click that ends a triple-click opens a closed fold: the words selected are still the summary's.
  const summary = article(page).locator('summary')
  await clickWords(page, summary, 'Sum', 3)
  await expect(article(page).getByText('Inside closed.')).toBeVisible()
  await frames(page)
  // It follows the summary when the window narrows.
  await page.setViewportSize({ width: 1000, height: 900 })
  await expect
    .poll(async () => {
      const [words, at] = [await boxOf(summary, 'Sum line'), await commentControl(page).boundingBox()]
      return at !== null && Math.abs(at.x - words.right) < 24
    })
    .toBe(true)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(page.getByRole('form', { name: /^Comment on / }).locator('.comment-box-quote')).toHaveText('Sum line')
})

test('escape_closes_the_control_once_for_a_selection', async ({ page }) => {
  await publish(svc, 'esc', 'report', 'Escape', {
    format: 'markdown',
    body: `Alpha words.\n\nBravo words.\n\n\`\`\`ts\n${FOLDED}\n\`\`\`\n\n<details><summary>Sum line</summary>\n\nInside closed.\n\n</details>\n`,
  })
  await pair(page, svc, '/pages/esc')
  await coloured(page)
  // A fold opened inside the selection, by the click that made it or by hand: releasing Escape brings nothing back.
  await clickWords(page, article(page).locator('summary'), 'Sum', 3)
  await expect(article(page).getByText('Inside closed.')).toBeVisible()
  await expect(commentControl(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  await clickWords(page, article(page).locator('.code-row[data-n="20"]'), 'line20', 3)
  await expect(commentControl(page)).toBeVisible()
  await article(page)
    .getByRole('button', { name: /^Show all/ })
    .evaluate((el: HTMLElement) => el.click())
  await frames(page)
  await page.keyboard.press('Escape')
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  // Another selection, then the first again, however fast: it is offered again.
  const [alpha, bravo] = [article(page).getByText('Alpha words.'), article(page).getByText('Bravo words.')]
  await clickWords(page, alpha, 'Alpha', 2)
  await expect(commentControl(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(commentControl(page)).toHaveCount(0)
  const [a, b] = [await boxOf(alpha, 'Alpha'), await boxOf(bravo, 'Bravo')]
  const at = (r: typeof a) => [(r.left + r.right) / 2, (r.top + r.bottom) / 2] as const
  await Promise.all([page.mouse.click(...at(b), { clickCount: 2 }), page.mouse.click(...at(a), { clickCount: 2 })])
  await expect(commentControl(page)).toBeVisible()
})

test('control_quotes_what_the_selected_text_says_now', async ({ page }) => {
  const steps = (detail: string) => ({ order: ['one'], steps: { one: { name: 'Build', state: 'running', detail } } })
  await publish(svc, 'live', 'checks', 'Live', {}, steps('Detail v1words end.'))
  await pair(page, svc, '/pages/live')
  const detail = article(page).getByText('Detail v1words end.')
  await clickWords(page, detail, 'v1words', 3)
  await expect(commentControl(page)).toBeVisible()
  // The text changes in place, under a selection whose ends stay where they were.
  await patchState(svc, 'live', steps('Detail v2words end.'))
  await expect(article(page).getByText('Detail v2words end.')).toBeVisible()
  await frames(page)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(page.getByRole('form', { name: /^Comment on / }).locator('.comment-box-quote')).toHaveText('Detail v2words end.')
})

test('show_opens_closed_code_over_its_comment', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 700 })
  const filler = (tag: string) => Array.from({ length: 8 }, (_, i) => ({ type: 'text', body: wordy(`${tag}${i}x`, 80) }))
  await publish(svc, 'closed', 'blocks', 'Closed', {
    blocks: [...filler('a'), { type: 'code', id: 'code', language: 'ts', source: FOLDED }, ...filler('b'), { type: 'diff', id: 'diff', patch: SEVEN_FILES }, ...filler('c')],
  })
  await pair(page, svc, '/pages/closed')
  await coloured(page)
  const places = [
    { words: 'const line40 = 40', on: on({ kind: 'block', id: 'code' }, 'source', 'const line40 = 40', FOLDED.indexOf('const line40')) },
    { words: '+now 6', on: on({ kind: 'block', id: 'diff' }, 'patch', '+now 6', SEVEN_FILES.indexOf('+now 6')) },
  ]
  const fold = article(page).getByRole('button', { name: /^Show (first 20|all 45) lines$/ })
  const sixth = article(page).locator('.diff-file:nth-of-type(6) .diff-toggle')
  const open = async () => [await fold.getAttribute('aria-expanded'), await sixth.getAttribute('aria-expanded')]
  const asks: string[] = []
  for (const { words, on: anchor } of places) asks.push(await commentAt(page, 'closed', 1, anchor, `On ${words}`, true))
  // Newly placed, each opens the code it is in; then both are closed by hand.
  await expect.poll(open).toEqual(['true', 'true'])
  const close = async () => {
    for (const button of [fold, sixth]) if ((await button.getAttribute('aria-expanded')) === 'true') await button.click()
    await expect.poll(open).toEqual(['false', 'false'])
  }
  await close()
  // A repaint leaves them closed.
  await commentAt(page, 'closed', 1, on({ kind: 'block', type: 'text', path: [0] }, 'body', 'a0x00'), 'Elsewhere')
  await expect(marker(page, 'a0x00')).toHaveCount(1)
  await frames(page)
  expect(await open()).toEqual(['false', 'false'])

  /** Whether the highlight of `words` and the pinned card, both drawn, are whole in the window. */
  const inWindow = (words: string) =>
    page.evaluate((wanted) => {
      const range = [...(CSS.highlights.get('ao-comment') ?? [])].find((r) => r.toString() === wanted) as Range | undefined
      const card = document.querySelector('.thread-card[data-card="pinned"]')
      // Folded text still has a box, so whether it is drawn is asked too.
      return [range, card].map((at) => {
        const r = at?.getBoundingClientRect()
        const drawn = at instanceof Range ? at.startContainer.parentElement?.checkVisibility() : at?.checkVisibility()
        return !!drawn && !!r && r.height > 0 && r.top >= 0 && r.bottom <= innerHeight
      })
    }, words)
  await take()
  for (const [i, { words }] of places.entries()) {
    const opened = i === 0 ? ['true', 'false'] : ['false', 'true']
    // From the list.
    await page.evaluate(() => scrollTo(0, document.body.scrollHeight))
    await rows(page).filter({ hasText: `On ${words}` }).getByRole('button', { name: /^Show/ }).click()
    await expect(pinnedCard(page)).toHaveAccessibleName(`Thread: ${words}`)
    await expect.poll(() => inWindow(words)).toEqual([true, true])
    expect(await open()).toEqual(opened)
    await page.keyboard.press('Escape')
    await expect(pinnedCard(page)).toHaveCount(0)
    await close()

    // From the pill.
    await page.evaluate(() => scrollTo(0, 0))
    await reply(svc, 'closed', asks[i]!, 'Because.')
    await page.locator('.reply-pill').getByRole('button', { name: "Show the agent's reply", exact: true }).click()
    await expect(pinnedCard(page)).toHaveAccessibleName(`Thread: ${words}`)
    await expect.poll(() => inWindow(words)).toEqual([true, true])
    expect(await open()).toEqual(opened)
    await page.keyboard.press('Escape')
    await expect(pinnedCard(page)).toHaveCount(0)
    await close()
  }
})

test('selection_across_parts_is_cut_to_the_first', async ({ page }) => {
  await publish(svc, 'cut', 'options', 'Cut', CACHE)
  await pair(page, svc, '/pages/cut')
  const card = option(page, 'On Disk')
  const summary = card.getByText('Survives a restart without help.')
  await select(page, summary, 'restart without help.', { scope: card.locator('.cons li'), words: 'clean-up' })
  const control = commentControl(page)
  await expect(control).toBeVisible()
  // At the end of the words that are quoted, not of the whole selection.
  const at = await control.evaluate((el) => el.getBoundingClientRect().top)
  const end = await boxOf(summary, 'help.')
  const cons = await boxOf(card.locator('.cons li'), 'clean-up')
  expect(Math.abs(at - end.bottom)).toBeLessThan(Math.abs(at - cons.bottom))
  await send(page, 'Comment on On Disk', 'Which part?')
  await expect.poll(() => highlighted(page)).toEqual(['restart without help.'])
  expect((await take())[0]?.anchor).toEqual(on(DISK, 'summary', 'restart without help.', 11))
})

test('unmarked_text_offers_no_comment', async ({ page }) => {
  await publish(svc, 'plain', 'options', 'Plain', CACHE, { status: 'Waiting on you' })
  await publish(svc, 'plain-draft', 'draft', 'Plain Draft', {
    drafts: [{ id: 'pr', target: 'PR Description', name: 'Lower It', markdown: true, text: 'Drops it.' }],
  })
  await publish(svc, 'plain-rows', 'blocks', 'Plain Rows', {
    blocks: [
      {
        type: 'rows',
        id: 'cases',
        label: 'Which Cases?',
        columns: ['Case'],
        rows: [{ id: 'one', cells: ['First case'] }],
        choices: ['Keep it', 'Drop it'],
        note: true,
      },
    ],
  })
  await pair(page, svc, '/pages/plain')
  const nothing = async (scope: Locator, words: string) => {
    await select(page, scope, words)
    expect((await selectedText(page)).trim(), words).not.toBe('')
    await frames(page)
    await expect(commentControl(page), words).toHaveCount(0)
    await page.evaluate(() => document.getSelection()?.removeAllRanges())
  }
  await nothing(article(page).locator('.status'), 'Waiting on you')
  await nothing(option(page, 'On Disk').locator('.pros .field-label'), 'Pros')
  // The words beside them do offer one.
  await select(page, option(page, 'On Disk').locator('.pros li'), 'new service')
  await expect(commentControl(page)).toBeVisible()
  await page.evaluate(() => document.getSelection()?.removeAllRanges())
  await page.getByRole('radio', { name: 'On Disk', exact: true }).check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await nothing(option(page, 'On Disk').locator('.tag.submitted'), 'Submitted')

  await page.goto(`${svc.origin}/pages/plain-draft`)
  await nothing(article(page).locator('.counter'), 'characters')

  await page.goto(`${svc.origin}/pages/plain-rows`)
  await expect(article(page)).toContainText('First case')
  await nothing(article(page).locator('label', { hasText: 'Keep it' }), 'Keep it')
  const note = article(page).locator('textarea').first()
  if ((await note.count()) === 0) await article(page).getByRole('button', { name: /note/i }).first().click()
  await note.fill('My own words')
  await note.selectText()
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
})

test('draft_opens_as_text_with_edit_text', async ({ page }) => {
  const draft = (text: string, summary = 'One.') => ({ summary, drafts: [{ id: 'pr', target: 'PR Description', name: 'Lower It', text }] })
  const agents = 'Drops *sampling*.\n\n  - lab-02 only'
  await publish(svc, 'words', 'draft', 'Words', draft(agents))
  await pair(page, svc, '/pages/words')
  const card = article(page).locator('section.draft')
  const text = card.locator('.draft-text')
  const box = page.getByRole('textbox', { name: 'Text of Lower It' })
  const edit = card.getByRole('button', { name: 'Edit Text' })
  const show = card.getByRole('button', { name: 'Show Text' })
  // As it would be posted: a plain draft's Markdown isn't drawn.
  await expect(text).toBeVisible()
  expect(await text.evaluate((el) => el.textContent)).toBe(agents)
  await expect(box).toHaveCount(0)

  await edit.click()
  await expect(box).toBeFocused()
  await expect(box).toHaveValue(agents)
  await expect(text).toHaveCount(0)
  await box.fill('Drops it on lab-02.')
  await show.click()
  await expect(text).toHaveText('Drops it on lab-02.')
  await expect(edit).toBeFocused()

  // An edit you haven't sent opens in its box, without taking focus.
  await page.reload()
  await expect(box).toHaveValue('Drops it on lab-02.')
  await expect(box).not.toBeFocused()
  await box.focus()
  await box.evaluate((el: HTMLTextAreaElement) => el.setSelectionRange(5, 8))
  await publish(svc, 'words', 'draft', 'Words', draft(agents, 'Two.'))
  await expect(article(page).locator('.summary')).toHaveText('Two.')
  await expect(box).toBeFocused()
  await expect(box).toHaveValue('Drops it on lab-02.')
  expect(await box.evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd])).toEqual([5, 8])

  await card.getByRole('radio', { name: 'Approve', exact: true }).check()
  await page.getByRole('button', { name: 'Submit Review' }).click()
  await expect(article(page).locator('.lock-line')).toBeVisible()
  await expect(text).toHaveText('Drops it on lab-02.')
  await page.reload()
  await expect(text).toHaveText('Drops it on lab-02.')
  await expect(box).toHaveCount(0)
  expect((await take())[0]?.data).toEqual({ drafts: { pr: { verdict: 'approve', edited: true, text: 'Drops it on lab-02.' } } })
})

test('edited_draft_text_offers_no_comment', async ({ page }) => {
  await publish(svc, 'mine', 'draft', 'Mine', {
    drafts: [
      { id: 'pr', target: 'PR Description', name: 'Lower It', text: 'Drops sampling to one in ten.', why: 'It is tested.', recommend: 'approve' },
      { id: 'md', target: 'Comment', name: 'Say So', markdown: true, text: 'Drops **sampling** to one in ten.', why: 'It is tested.', recommend: 'approve' },
    ],
  })
  await pair(page, svc, '/pages/mine')
  for (const [name, id, back] of [['Lower It', 'pr', 'Show Text'], ['Say So', 'md', 'Show Rendered']] as const) {
    const card = article(page).locator('section.draft', { has: page.getByRole('heading', { name, exact: true }) })
    const text = card.locator('.draft-text')
    const row = rows(page).filter({ hasText: `About ${id}` })
    // The agent's words take a comment, and it is on them.
    await select(page, text, 'one in ten')
    await send(page, `Comment on ${name}`, `About ${id}`)
    await expect.poll(() => highlighted(page)).toContain('one in ten')
    await expect(row.locator('.comment-index-note')).toHaveCount(0)

    // In the box, and then as your own words, it isn't shown, and nothing is offered on them.
    await card.getByRole('button', { name: 'Edit Text' }).click()
    await expect(row).toContainText('Not shown now')
    await page.keyboard.press('ControlOrMeta+a')
    await page.keyboard.type('My own one in ten.')
    await card.getByRole('button', { name: back }).click()
    await expect(text).toHaveText('My own one in ten.')
    await expect(row).toContainText('Not shown now')
    expect(await highlighted(page)).toEqual([])
    await select(page, text, 'My own')
    expect(await selectedText(page)).toContain('own')
    await frames(page)
    await expect(commentControl(page)).toHaveCount(0)
    await page.evaluate(() => document.getSelection()?.removeAllRanges())

    // The card's icons still work.
    await card.locator('h3').hover()
    await icon(page, `Comment on ${name}`).click()
    await page.keyboard.type(`All of ${id}`)
    await page.keyboard.press('Enter')
    await expect(itemMarker(page, name)).toHaveCount(1)

    // Back to the agent's words, the comment is on them again.
    await card.getByRole('button', { name: 'Reset to Agent Text' }).click()
    await expect.poll(() => highlighted(page)).toEqual(['one in ten'])
    await expect(row.locator('.comment-index-note')).toHaveCount(0)
    await card.getByRole('button', { name: 'Edit Text' }).click()
    await expect.poll(() => highlighted(page)).toEqual([])
  }
  const anchors = (await take()).map((a) => a.anchor)
  expect(anchors.map((a) => [a?.item?.id, a?.part, a?.quote])).toEqual([
    ['pr', 'text', 'one in ten'],
    ['pr', undefined, 'Lower It'],
    ['md', 'text', 'one in ten'],
    ['md', undefined, 'Say So'],
  ])
})

test('clicking_a_highlight_in_an_option_never_picks', async ({ page }) => {
  await publish(svc, 'clicks', 'options', 'Clicks', CACHE)
  await pair(page, svc, '/pages/clicks')
  const card = option(page, 'On Disk')
  const radio = page.getByRole('radio', { name: 'On Disk', exact: true })
  await expect(card).toBeVisible()
  await commentAt(page, 'clicks', 1, on(DISK, 'name', 'On Disk'), 'About the name')
  await commentAt(page, 'clicks', 1, on(DISK, 'summary', 'restart', 11), 'About the restart')
  await expect.poll(() => highlighted(page)).toEqual(['On Disk', 'restart'])

  for (const [scope, words] of [
    [card.locator('.option-name'), 'On Disk'],
    [card, 'restart'],
  ] as const) {
    await clickWords(page, scope, words)
    await expect(pinnedCard(page)).toHaveCount(1)
    await expect(pinnedCard(page)).toContainText(words)
    await expect(radio).not.toBeChecked()
    await page.keyboard.press('Escape')
    await expect(pinnedCard(page)).toHaveCount(0)
    // Longer than a double-click's gap, so the next press starts a click of its own.
    await page.waitForTimeout(600)
    await clickWords(page, scope, words, 2)
    await frames(page)
    await expect(radio).not.toBeChecked()
    await expect(pinnedCard(page)).toHaveCount(0)
    await page.evaluate(() => document.getSelection()?.removeAllRanges())
    await page.waitForTimeout(600)
  }

  // The word beside the highlight picks, as the whole card does.
  await clickWords(page, card, 'Survives')
  await expect(radio).toBeChecked()
  // And the control itself still works, on another option.
  await page.getByRole('radio', { name: 'In Memory', exact: true }).click()
  await expect(radio).not.toBeChecked()
})

test('selecting_words_in_a_label_never_picks', async ({ page }) => {
  await publish(svc, 'label', 'options', 'Label', CACHE)
  await pair(page, svc, '/pages/label')
  const name = option(page, 'On Disk').locator('.option-name')
  await expect(name).toBeVisible()
  await select(page, name, 'On Disk')
  expect(await selectedText(page)).toContain('Disk')
  await expect(commentControl(page)).toBeVisible()
  await expect(page.getByRole('radio', { name: 'On Disk', exact: true })).not.toBeChecked()
  await send(page, 'Comment on On Disk', 'Which disk?')
  await expect.poll(() => highlighted(page)).toEqual(['On Disk'])
  await expect(page.getByRole('radio', { name: 'On Disk', exact: true })).not.toBeChecked()
})

test('selecting_words_in_a_named_choice_never_picks', async ({ page }) => {
  const choices = [
    { name: 'Leave It Out', effect: 'We stay on **version 4** for now.', recommended: true, why: 'Nothing in version 5 is needed.' },
    { name: 'Merge It', effect: 'Version 5 goes in.' },
  ]
  await publish(svc, 'choices', 'decisions', 'Choices', { asks: [{ id: 'up', name: 'Take the Upgrade?', change: 'A bot asks.', choices }] })
  await pair(page, svc, '/pages/choices')
  const cards = article(page).locator('.option')
  const picked = page.getByRole('radio', { checked: true })
  // The words are the ask's, as one part: each choice's name, effect and why, choice by choice.
  const ask = { kind: 'ask', id: 'up' }
  const text = 'Leave It OutWe stay on version 4 for now.Nothing in version 5 is needed.Merge ItVersion 5 goes in.'
  const quotes: [Locator, string][] = [
    [cards.nth(0).locator('.option-name'), 'Leave It Out'],
    [cards.nth(0), 'version 4'],
    [cards.nth(0).locator('.pick-why'), 'version 5 is needed'],
    [cards.nth(1), 'goes in'],
  ]
  for (const [scope, quote] of quotes) {
    await select(page, scope, quote)
    await expect(commentControl(page), quote).toBeVisible()
    await expect(picked).toHaveCount(0)
    await send(page, 'Comment on Take the Upgrade?', `About ${quote}`)
    expect((await take())[0]?.anchor).toEqual(on(ask, 'choices', quote, text.indexOf(quote)))
    await expect(picked).toHaveCount(0)
  }
  // A highlight can run over the tags and the label between a choice's words, and they stay unpainted.
  await select(page, cards.nth(0).locator('.option-name'), 'Leave It Out', { scope: cards.nth(1), words: 'Merge It' })
  await send(page, 'Comment on Take the Upgrade?', 'Which?')
  expect((await take())[0]?.anchor?.quote).toBe(text.slice(0, text.indexOf('Version 5 goes')))
  await expect.poll(async () => (await highlighted(page)).length).toBe(5)
  const wash = (scope: Locator) => scope.evaluate((el) => getComputedStyle(el, '::highlight(ao-comment)').backgroundColor)
  for (const between of ['.tag.recommended', '.pick-why .field-label']) {
    expect(await wash(cards.nth(0).locator(between)), between).toBe('rgba(0, 0, 0, 0)')
  }
  expect(await wash(cards.nth(0).locator('.option-name'))).not.toBe('rgba(0, 0, 0, 0)')

  // A click on a highlight opens its thread; one beside it picks the card.
  await clickWords(page, cards.nth(1), 'goes in')
  await expect(pinnedCard(page)).toContainText('About goes in')
  await expect(picked).toHaveCount(0)
  await page.keyboard.press('Escape')
  await clickWords(page, cards.nth(1), 'Version 5')
  await expect(page.getByRole('radio', { name: 'Merge It', exact: true })).toBeChecked()
})

test('comments_work_on_locked_and_closed_pages', async ({ page }) => {
  await publish(svc, 'locked', 'options', 'Locked', CACHE)
  await pair(page, svc, '/pages/locked')
  const card = option(page, 'On Disk')
  const radio = page.getByRole('radio', { name: 'On Disk', exact: true })
  /** The form as submitted: the pick, its tag and the lock. */
  const formHolds = async () => {
    await expect(radio).toBeChecked()
    await expect(radio).toBeDisabled()
    await expect(card.locator('.tag.submitted')).toHaveText('Submitted')
    await expect(page.getByRole('radio', { name: 'In Memory', exact: true })).not.toBeChecked()
  }
  await radio.check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  // Saved, so the page has stopped growing.
  await expect(article(page).locator('.lock-line')).toBeVisible()
  await formHolds()
  await select(page, card.locator('.cons li'), 'clean-up')
  await send(page, 'Comment on On Disk', 'While locked')
  await expect.poll(() => highlighted(page)).toEqual(['clean-up'])
  await formHolds()
  await expect(article(page).locator('.lock-line')).toBeVisible()

  await patchState(svc, 'locked', { closed: true })
  await expect(article(page).locator('.tag.closed')).toBeVisible()
  await select(page, card.locator('.pros li'), 'new service')
  await send(page, 'Comment on On Disk', 'While closed')
  await expect.poll(() => highlighted(page)).toEqual(['new service', 'clean-up'])
  await expect(markers(page)).toHaveCount(2)
  await formHolds()

  // Both reached the service: the agent takes them after the Submit.
  const taken = await take()
  expect(taken.map((a) => a.kind)).toEqual(['answer', 'comment', 'comment'])
  expect(taken.slice(1).map((a) => a.anchor)).toEqual([on(DISK, 'cons', 'clean-up', 8), on(DISK, 'pros', 'new service', 3)])
})

test('comments_in_a_report_and_around_it_show_together', async ({ page }) => {
  const data = (last: string) => ({ summary: 'The nightly run was slower.', format: 'markdown', body: `One query took most of it.\n\n${last}` })
  await publish(svc, 'both', 'report', 'Both', data('First version.'))
  await pair(page, svc, '/pages/both')
  await expect(page.locator('.report-host')).toContainText('One query')
  await selectInReport(page, 'One query')
  await send(page, 'Comment on the Report', 'Which one?')
  await select(page, article(page).locator('.summary'), 'nightly run')
  await send(page, 'Comment on The nightly run was slower.', 'Which night?')
  await expect.poll(() => highlighted(page)).toEqual(['nightly run', 'One query'])
  // The summary stands above the body, so its comment comes first, though it was made last.
  await expect(rows(page).locator('.comment-index-text')).toHaveText(['Which night?', 'Which one?'])
  await expect(markers(page)).toHaveCount(2)
  const anchors = (await take()).map((a) => a.anchor)
  expect(anchors).toEqual([{ start: 0, end: 9, quote: 'One query' }, on({ kind: 'summary' }, 'summary', 'nightly run', 4)])

  await publish(svc, 'both', 'report', 'Both', data('Second version.'))
  await expect(page.locator('.report-host')).toContainText('Second version.')
  await expect.poll(() => highlighted(page)).toEqual(['nightly run', 'One query'])
  await expect(rows(page).locator('.comment-index-note')).toHaveText(['Made on version 1', 'Made on version 1'])
})

test('comment_carries_to_a_version_that_keeps_its_words', async ({ page }) => {
  await publish(svc, 'carry', 'options', 'Carry', CACHE)
  await pair(page, svc, '/pages/carry')
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, 'carry', 1, on(DISK, 'name', 'On Disk'), 'On the name')
  await commentAt(page, 'carry', 1, on(DISK, 'cons', 'clean-up', 8), 'On the con')
  await expect.poll(() => highlighted(page)).toEqual(['On Disk', 'clean-up'])

  // The option's summary is rewritten, and it comes last now.
  const [cache] = CACHE.questions
  const [disk, memory] = cache?.options ?? []
  await publish(svc, 'carry', 'options', 'Carry', {
    ...CACHE,
    questions: [{ ...cache, options: [memory, { ...disk, summary: 'Still there after the power goes.' }] }],
  })
  const card = option(page, 'On Disk')
  await expect(card).toContainText('Still there after the power goes.')
  await expect(article(page).locator('.option .option-name')).toHaveText(['In Memory', 'On Disk', 'Other'])
  await expect.poll(() => highlighted(page)).toEqual(['On Disk', 'clean-up'])
  // On the option's own words, wherever it stands now.
  expect(
    await card.evaluate((el) => [...(CSS.highlights.get('ao-comment') ?? [])].map((r) => el.contains((r as Range).startContainer))),
  ).toEqual([true, true])
  for (const quote of ['On Disk', 'clean-up']) {
    await marker(page, quote).focus()
    await page.keyboard.press('Enter')
    await expect(pinnedCard(page)).toContainText('Made on version 1')
    await page.keyboard.press('Escape')
    await expect(pinnedCard(page)).toHaveCount(0)
  }
})

test('a_highlight_across_rows_leaves_the_pick_labels_unpainted', async ({ page }) => {
  await publish(svc, 'rows', 'blocks', 'Rows', {
    blocks: [
      {
        type: 'rows',
        id: 'cases',
        label: 'Which Cases?',
        columns: ['Case'],
        rows: [
          { id: 'one', cells: ['First case'] },
          { id: 'two', cells: ['Second case'] },
        ],
        choices: ['Keep it', 'Drop it'],
      },
    ],
  })
  await pair(page, svc, '/pages/rows')
  const cells = article(page).locator('[data-ao-part="cells"]')
  await expect(cells.filter({ hasText: 'Second case' })).toHaveCount(1)
  await select(page, cells.filter({ hasText: 'First case' }), 'First case', {
    scope: cells.filter({ hasText: 'Second case' }),
    words: 'Second case',
  })
  await send(page, 'Comment on Which Cases?', 'Both?')
  // The range runs over the first row's picks, and the quote leaves them out.
  await expect.poll(async () => (await highlighted(page)).join()).toMatch(/^First case[^]*Keep it[^]*Second case$/)
  expect((await take())[0]?.anchor?.quote).toBe('First caseSecond case')
  const wash = (scope: Locator) => scope.first().evaluate((el) => getComputedStyle(el, '::highlight(ao-comment)').backgroundColor)
  expect(await wash(article(page).locator('label', { hasText: 'Keep it' }))).toBe('rgba(0, 0, 0, 0)')
  expect(await wash(cells.filter({ hasText: 'First case' }))).not.toBe('rgba(0, 0, 0, 0)')
})

test('comment_with_an_ambiguous_quote_is_outdated', async ({ page }) => {
  await publish(svc, 'twice', 'plan', 'Twice', { sections: [{ heading: 'Read Back', body: 'Prove the check.' }], questions: [] })
  await pair(page, svc, '/pages/twice')
  await expect(article(page)).toContainText('Prove the check.')
  const section = { kind: 'section', index: 0, heading: 'Read Back' }
  await commentAt(page, 'twice', 1, on(section, 'body', 'the check', 6), 'Which check?')
  await expect.poll(() => highlighted(page)).toEqual(['the check'])
  await publish(svc, 'twice', 'plan', 'Twice', {
    sections: [{ heading: 'Read Back', body: 'First run the check, then prove the check.' }],
    questions: [],
  })
  await expect(article(page)).toContainText('First run')
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')
  expect(await highlighted(page)).toEqual([])
  await expect(markers(page)).toHaveCount(0)
})

test('report_comment_carries_past_an_edit', async ({ page }) => {
  await publish(svc, 'edit', 'report', 'Edit', { format: 'markdown', body: 'The slow query is here.' })
  await pair(page, svc, '/pages/edit')
  await expect(page.locator('.report-host')).toContainText('slow query')
  await commentAt(page, 'edit', 1, { start: 4, end: 14, quote: 'slow query' }, 'Which?')
  await expect.poll(() => highlighted(page)).toEqual(['slow query'])
  await publish(svc, 'edit', 'report', 'Edit', { format: 'markdown', body: 'A new opening paragraph.\n\nThe slow query is here.' })
  await expect(page.locator('.report-host')).toContainText('A new opening')
  await expect.poll(() => highlighted(page)).toEqual(['slow query'])
  await expect(marker(page, 'slow query')).toHaveCount(1)
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Made on version 1')
})

test('report_comments_wait_through_a_type_change', async ({ page }) => {
  const report = { summary: 'The nightly run was slower.', format: 'markdown', body: 'The slow query is here.' }
  await publish(svc, 'waits', 'report', 'Waits', report)
  await pair(page, svc, '/pages/waits')
  await expect(page.locator('.report-host')).toContainText('slow query')
  await selectInReport(page, 'slow query')
  await send(page, 'Comment on the Report', 'Which?')
  await expect.poll(() => highlighted(page)).toEqual(['slow query'])
  await expect(markers(page)).toHaveCount(1)
  // Its card is open too, underlined.
  await expect.poll(() => highlighted(page, 'ao-comment-pinned')).toEqual(['slow query'])

  // The plan has the very same words, but they aren't the report's.
  await publish(svc, 'waits', 'plan', 'Waits', { sections: [{ heading: 'Next', body: 'The slow query is here.' }], questions: [] })
  await expect(article(page).getByRole('heading', { name: 'Next' })).toBeVisible()
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')
  await expect.poll(() => highlighted(page)).toEqual([])
  expect(await highlighted(page, 'ao-comment-pinned')).toEqual([])
  await expect(markers(page)).toHaveCount(0)
  await expect(page.locator('.item-marker')).toHaveCount(0)
  // Your card stays open, and its thread can be opened from its row.
  await expect(pinnedCard(page)).toContainText('Which?')
  await page.keyboard.press('Escape')
  await rows(page).getByRole('button', { name: /Show/ }).click()
  await expect(pinnedCard(page)).toContainText('Which?')

  await publish(svc, 'waits', 'report', 'Waits', { ...report, body: 'A new opening paragraph.\n\nThe slow query is here.' })
  await expect(page.locator('.report-host')).toContainText('A new opening')
  await expect.poll(() => highlighted(page)).toEqual(['slow query'])
  await expect(marker(page, 'slow query')).toHaveCount(1)
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Made on version 1')
  // On the words drawn now.
  expect(
    await page.evaluate(() => [...(CSS.highlights.get('ao-comment') ?? [])].every((r) => (r as Range).startContainer.isConnected)),
  ).toBe(true)
})

test('half_written_comment_survives_a_type_change', async ({ page }) => {
  await publish(svc, 'half', 'options', 'Half', CACHE)
  await pair(page, svc, '/pages/half')
  await select(page, option(page, 'On Disk'), 'clean-up job')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = page.getByRole('form', { name: 'Comment on On Disk', exact: true })
  const box = form.getByRole('textbox', { name: 'Comment' })
  await box.fill('Who runs')

  await publish(svc, 'half', 'decisions', 'Half', {
    asks: [{ id: 'cache', name: 'Cache', change: 'Keep it on disk.', reason: 'It survives.', ifRejected: 'It stays in memory.' }],
  })
  await expect(article(page)).toContainText('Keep it on disk.')
  await expect(article(page).locator('.type-line')).toContainText('from Options to Decisions')
  // The box, its text and its focus are as they were: you go on typing.
  await expect(box).toHaveValue('Who runs')
  await expect(box).toBeFocused()
  await page.keyboard.type(' it?')
  await form.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(form).toHaveCount(0)
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')
  // It didn't answer the line.
  await expect(article(page).locator('.type-line')).toContainText('from Options to Decisions')
  const [sent] = await take()
  expect(sent).toMatchObject({ kind: 'comment', version: 1, data: { text: 'Who runs it?' }, anchor: { item: DISK, part: 'cons', quote: 'clean-up job' } })
})

test('step_comment_is_outdated_when_the_step_is_rewritten', async ({ page }) => {
  await publish(svc, 'steps', 'checks', 'Steps', {}, { steps: { build: { name: 'Build', state: 'running', detail: 'Took forty seconds.' } } })
  await pair(page, svc, '/pages/steps')
  await expect(article(page).locator('.step-detail')).toContainText('forty')
  await commentAt(page, 'steps', 1, on({ kind: 'step', id: 'build' }, 'detail', 'forty seconds', 5), 'Why so long?')
  await expect.poll(() => highlighted(page)).toEqual(['forty seconds'])
  await page.evaluate(() => ((window as unknown as { __aoSame: boolean }).__aoSame = true))

  await patchState(svc, 'steps', { steps: { build: { detail: 'Failed at once.', state: 'fail' } } })
  await expect(article(page).locator('.step-detail')).toHaveText('Failed at once.')
  // Still version 1, so the note names no version.
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Outdated')
  await expect.poll(() => highlighted(page)).toEqual([])
  await expect(markers(page)).toHaveCount(0)
  expect(await page.evaluate(() => (window as unknown as { __aoSame?: boolean }).__aoSame), 'no reload').toBe(true)
})

test('outdated_comment_marks_its_item', async ({ page }) => {
  await publish(svc, 'old', 'options', 'Old', CACHE)
  await pair(page, svc, '/pages/old')
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, 'old', 1, on(DISK, 'cons', 'clean-up job', 8), 'Who runs it?')
  await expect.poll(() => highlighted(page)).toEqual(['clean-up job'])
  await expect(page.locator('.item-marker')).toHaveCount(0)
  // Focus on the highlight's marker as its words go: it moves to the item's, and nothing scrolls.
  await marker(page, 'clean-up job').focus()
  const scroll = await page.evaluate(() => scrollY)

  await publish(svc, 'old', 'options', 'Old', rewritten)
  await expect(option(page, 'On Disk')).toContainText('Someone has to empty it')
  await expect(page.locator('.item-marker')).toHaveCount(1)
  await expect(markers(page)).toHaveCount(0)
  expect(await highlighted(page)).toEqual([])
  const mark = itemMarker(page, 'On Disk')
  await expect(mark).toHaveAccessibleName('Comment: On Disk, Not Delivered, Outdated')
  await expect(mark).toHaveCSS('border-top-style', 'dashed')
  await expect(mark).toHaveText('')
  await expect(mark).toBeFocused()
  expect(await page.evaluate(() => scrollY)).toBe(scroll)
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')

  await mark.click()
  await expect(pinnedCard(page)).toHaveAccessibleName('Thread: clean-up job')
  await expect(pinnedCard(page)).toContainText('Made on version 1')
  await expect(pinnedCard(page)).toContainText('Who runs it?')
  await expect(mark).toHaveAttribute('aria-expanded', 'true')
  await expect(pinnedCard(page).getByRole('button', { name: 'Next' })).toHaveCount(0)
  await expect(page.getByRole('radio', { name: 'On Disk', exact: true })).not.toBeChecked()
  await mark.click()
  await expect(pinnedCard(page)).toHaveCount(0)
})

test('comment_on_a_removed_item_is_listed_only', async ({ page }) => {
  await publish(svc, 'gone', 'options', 'Gone', CACHE)
  await pair(page, svc, '/pages/gone')
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, 'gone', 1, on(DISK, 'cons', 'clean-up', 8), 'On its words')
  await commentAt(page, 'gone', 1, { item: DISK, quote: 'On Disk' }, 'On all of it')
  await expect(itemMarker(page, 'On Disk')).toHaveCount(1)
  const [cache] = CACHE.questions
  await publish(svc, 'gone', 'options', 'Gone', { ...CACHE, questions: [{ ...cache, options: cache?.options.slice(1) }] })
  await expect(option(page, 'On Disk')).toHaveCount(0)
  await expect(rows(page).locator('.comment-index-note')).toHaveText(['Made on version 1 · Outdated', 'Made on version 1 · Outdated'])
  await expect(page.locator('.item-marker, .comment-marker')).toHaveCount(0)
  expect(await highlighted(page)).toEqual([])
  // Show opens it beside its row.
  await rows(page).nth(1).getByRole('button', { name: /^Show/ }).click()
  await expect(pinnedCard(page)).toContainText('On all of it')
})

// An open thread or compose box when a new version moves the page (keep-threads-beside-their-words).

const paragraphs = (n: number) => Array.from({ length: n }, (_, i) => `Paragraph ${i + 1} of a review comment.`).join('\n\n')
/** Two long drafts, `lines` paragraphs each, over a short one that is commented on, and `below` it one more. */
const review = (lines: number, lead = 'before this runs at a venue:', below = 0) => {
  const long = paragraphs(lines)
  const verdict = { why: 'It answers the thread.', recommend: 'approve' }
  return {
    drafts: [
      { id: 'one', target: 'PR Comment', name: 'First Comment', text: long, markdown: true, ...verdict },
      { id: 'two', target: 'PR Comment', name: 'Second Comment', text: long, markdown: true, ...verdict },
      { id: 'reply', target: 'Slack', name: 'Reply to the Thread', text: `Thanks for this.\n\nQuestions to answer ${lead}\n\n1. How does it catch up?`, markdown: true, ...verdict },
      ...(below > 0 ? [{ id: 'below', target: 'PR Comment', name: 'Third Comment', text: paragraphs(below), markdown: true, ...verdict }] : []),
    ],
  }
}
const draftCard = (id: string) => `[data-ao-item='["draft","${id}"]']`
const LAST_DRAFT = draftCard('reply')

/** Where a surface, the last draft and the commented words are in the window. */
async function stand(page: Page, surface: Locator): Promise<{ card: Box; draft: number; words: number | undefined }> {
  await surface.evaluate((el) => Promise.allSettled(el.getAnimations().map((a) => a.finished)))
  await frames(page)
  await frames(page)
  const card = await surface.evaluate((el) => (({ left, top, right, bottom }) => ({ left, top, right, bottom }))(el.getBoundingClientRect()))
  return page.evaluate(
    ([at, last]) => ({
      card: at,
      draft: document.querySelector(last)?.getBoundingClientRect().top ?? Number.NaN,
      words: [...(CSS.highlights.get('ao-comment') ?? [])].map((r) => (r as Range).getBoundingClientRect().top)[0],
    }),
    [card, LAST_DRAFT] as const,
  )
}

const HEIGHT = 1000
const expectInside = (box: Box) => {
  expect(box.top).toBeGreaterThanOrEqual(0)
  expect(box.bottom).toBeLessThanOrEqual(HEIGHT)
}

/** Opens the review page and writes on the short draft's words, up to Send. */
async function writeOnReview(page: Page, lines: number, { width = 1400, below = 0 } = {}): Promise<Locator> {
  await page.setViewportSize({ width, height: HEIGHT })
  await publish(svc, 'moves', 'draft', 'Moves', review(lines, undefined, below))
  await pair(page, svc, '/pages/moves')
  // With a draft below it, it starts at the window's top.
  if (below > 0) await page.locator(LAST_DRAFT).evaluate((el) => el.scrollIntoView({ block: 'start', behavior: 'instant' }))
  await select(page, page.locator(LAST_DRAFT), 'before this runs at a venue:')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const box = page.locator('.comment-box')
  await page.keyboard.type('Can we relax this?')
  return box
}

/** The same, sent: its thread is open. */
async function openOnReview(page: Page, lines: number): Promise<Locator> {
  await writeOnReview(page, lines)
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toContainText('Can we relax this?')
  await expect(markers(page)).toHaveCount(1)
  return card
}

/** Publishes the review again and waits for it to be drawn. */
async function again(page: Page, lines: number, lead?: string, below = 0): Promise<void> {
  await publish(svc, 'moves', 'draft', 'Moves', review(lines, lead, below))
  await expect(page.locator(`${draftCard('one')} p`, { hasText: 'of a review comment' })).toHaveCount(lines)
  if (lead) await expect(page.locator(LAST_DRAFT)).toContainText(lead)
}

test('open_thread_stays_in_sight_when_its_words_go', async ({ page }) => {
  const problems = await watchForScript(page)
  const card = await openOnReview(page, 12)
  const before = await stand(page, card)
  expectInside(before.card)
  const [comment] = await page.evaluate(() => [...document.querySelectorAll('.comment-index [data-comment-thread]')].map((r) => r.getAttribute('data-comment-thread') ?? ''))
  // The words go, and the page above them gets much shorter.
  await again(page, 2, 'before go-live:')
  await expect(rows(page).first()).toContainText('Outdated')
  const after = await stand(page, card)
  expectInside(after.card)
  await expect(card).toContainText('Can we relax this?')
  // The reply lands where it can be read.
  await reply(svc, 'moves', comment ?? '', 'Agreed.\n\nThe page is updated.\n\nIt now says before go-live.')
  await expect(card).toContainText('It now says before go-live.')
  expectInside((await stand(page, card)).card)
  expect(await problems()).toEqual([])
})

for (const [name, from, to] of [
  ['shrinks', 12, 2],
  ['grows', 4, 40],
] as const) {
  test(`open_thread_stays_in_sight_when_the_page_above_${name}`, async ({ page }) => {
    const card = await openOnReview(page, from)
    expectInside((await stand(page, card)).card)
    await again(page, to)
    await expect(markers(page)).toHaveCount(1)
    expectInside((await stand(page, card)).card)
  })
}

test('open_thread_moves_with_its_words', async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: HEIGHT })
  const at = (lines: number) => review(lines).drafts
  await publish(svc, 'moves', 'draft', 'Moves', { drafts: at(6) })
  await pair(page, svc, '/pages/moves')
  await commentAt(page, 'moves', 1, on({ kind: 'draft', id: 'reply' }, 'text', 'before this runs', 37), 'When?')
  await expect(markers(page)).toHaveCount(1)
  await clickWords(page, page.locator(LAST_DRAFT), 'before this runs')
  const card = pinnedCard(page)
  await expect(card).toContainText('When?')
  const before = await stand(page, card)
  const beside = before.card.top - (before.words ?? Number.NaN)
  // A little shorter, so words and thread both stay in the window.
  await again(page, 5)
  const after = await stand(page, card)
  expect(after.card.top - (after.words ?? Number.NaN)).toBeCloseTo(beside, 0)
  expect(after.card.left).toBeCloseTo(before.card.left, 0)
})

test('thread_scrolled_away_stays_away_through_a_new_version', async ({ page }) => {
  const card = await openOnReview(page, 30)
  await page.evaluate(() => scrollTo({ top: 0, behavior: 'instant' }))
  const before = await stand(page, card)
  expect(before.card.top).toBeGreaterThan(HEIGHT)
  await again(page, 28, 'before go-live:')
  const after = await stand(page, card)
  expect(after.card.top).toBeGreaterThan(HEIGHT)
  // It went with its draft.
  expect(after.card.top - after.draft).toBeCloseTo(before.card.top - before.draft, 0)
  expect(await page.evaluate(() => scrollY)).toBe(0)
})

test('compose_box_stays_in_sight_when_the_page_moves', async ({ page }) => {
  const box = await writeOnReview(page, 12)
  expectInside((await stand(page, box)).card)
  await page.keyboard.press('ArrowLeft')
  await again(page, 2, 'before go-live:')
  expectInside((await stand(page, box)).card)
  const text = box.getByRole('textbox', { name: 'Comment' })
  await expect(text).toBeFocused()
  await page.keyboard.type('!')
  await expect(text).toHaveValue('Can we relax this!?')
})

test('thread_docked_by_a_wider_window_moves_with_the_page', async ({ page }) => {
  await writeOnReview(page, 12, { width: 800 })
  await page.keyboard.press('Enter')
  await expect(page.locator('.comment-sheet')).toContainText('Can we relax this?')
  // One step across the width where the sheet's thread docks.
  await page.setViewportSize({ width: 1400, height: HEIGHT })
  const card = pinnedCard(page)
  await expect(card).toContainText('Can we relax this?')
  expectInside((await stand(page, card)).card)
  await again(page, 2)
  expectInside((await stand(page, card)).card)
})

for (const surface of ['thread', 'compose_box'] as const) {
  test(`open_${surface}_holds_no_blank_page_open`, async ({ page }) => {
    await writeOnReview(page, 150, { below: 20 })
    // As in a browser that keeps no scroll anchor.
    await page.evaluate(() => document.documentElement.style.setProperty('overflow-anchor', 'none'))
    if (surface === 'thread') await page.keyboard.press('Enter')
    const open = surface === 'thread' ? pinnedCard(page) : page.locator('.comment-box')
    if (surface === 'thread') await expect(open).toContainText('Can we relax this?')
    expectInside((await stand(page, open)).card)
    await again(page, 2, 'before go-live:', 20)
    // The page is at its own end, not past it, with the surface in the window.
    await expect.poll(() => article(page).evaluate((el) => el.getBoundingClientRect().bottom)).toBeGreaterThan(HEIGHT / 2)
    expectInside((await stand(page, open)).card)
  })
}

test('comment_control_and_hover_card_move_with_their_words', async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: HEIGHT })
  await publish(svc, 'moves', 'draft', 'Moves', review(6))
  await pair(page, svc, '/pages/moves')
  await commentAt(page, 'moves', 1, on({ kind: 'draft', id: 'reply' }, 'text', 'before this runs', 37), 'When?')
  await expect(markers(page)).toHaveCount(1)
  for (const [lines, surface, open] of [
    [5, commentControl(page), () => select(page, page.locator(LAST_DRAFT), 'Questions to answer')],
    [4, page.locator('.thread-card'), () => markers(page).first().focus()],
  ] as const) {
    await open()
    await expect(surface).toBeVisible()
    const before = await stand(page, surface)
    await again(page, lines)
    await expect(surface).toBeVisible()
    const after = await stand(page, surface)
    expect(after.draft).not.toBeCloseTo(before.draft, 0)
    expect(after.card.top - after.draft).toBeCloseTo(before.card.top - before.draft, 0)
    await page.keyboard.press('Escape')
  }
})

test('hidden_item_comment_is_not_outdated', async ({ page }) => {
  await publish(svc, 'hide', 'blocks', 'Hide', {
    blocks: [
      { type: 'toggle', id: 'more', label: 'Say more', default: true },
      { type: 'text', id: 'words', body: 'The nightly run is slow.', showIf: { input: 'more', equals: true } },
      { type: 'group', id: 'fold', title: 'Details', folded: true, blocks: [{ type: 'text', id: 'inside', body: 'Kept in a fold.' }] },
    ],
  })
  await pair(page, svc, '/pages/hide')
  await expect(article(page).getByText('The nightly run is slow.')).toBeVisible()
  const words = { kind: 'block', id: 'words' }
  await commentAt(page, 'hide', 1, on(words, 'body', 'nightly run', 4), 'On its words')
  await commentAt(page, 'hide', 1, { item: words, quote: 'The nightly run is slow.' }, 'On all of it')
  await commentAt(page, 'hide', 1, { item: { kind: 'block', id: 'inside' }, quote: 'Kept in a fold.' }, 'In the fold')
  const mark = itemMarker(page, 'The nightly run is slow.')
  await expect(mark).toHaveCount(1)
  await expect.poll(() => highlighted(page)).toEqual(['nightly run'])
  const note = (text: string) => rows(page).filter({ hasText: text }).locator('.comment-index-note')
  await expect(note('On its words')).toHaveCount(0)
  await expect(note('On all of it')).toHaveCount(0)
  // In a folded group: not shown either, and no marker until the group opens.
  await expect(note('In the fold')).toHaveText('Not shown now')
  await expect(itemMarker(page, 'Kept in a fold.')).toBeHidden()
  await article(page).getByRole('button', { name: 'Details', exact: true }).click()
  await expect(itemMarker(page, 'Kept in a fold.')).toBeVisible()
  await expect(note('In the fold')).toHaveCount(0)

  await page.getByRole('checkbox', { name: 'Say more' }).click()
  await expect(article(page).getByText('The nightly run is slow.', { exact: true }).and(article(page).locator('.block-text p'))).toHaveCount(0)
  await expect(note('On its words')).toHaveText('Not shown now')
  await expect(note('On all of it')).toHaveText('Not shown now')
  await expect(mark).toHaveCount(0)
  expect(await highlighted(page)).toEqual([])

  await page.getByRole('checkbox', { name: 'Say more' }).click()
  await expect.poll(() => highlighted(page)).toEqual(['nightly run'])
  await expect(mark).toBeVisible()
  await expect(note('On its words')).toHaveCount(0)
})

test('item_marker_steps_through_its_threads', async ({ page }) => {
  await publish(svc, 'step', 'options', 'Step', CACHE)
  await pair(page, svc, '/pages/step')
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, 'step', 1, on(DISK, 'cons', 'clean-up job', 8), 'Who runs it?')
  await expect.poll(() => highlighted(page)).toEqual(['clean-up job'])
  await publish(svc, 'step', 'options', 'Step', rewritten)
  await expect(option(page, 'On Disk')).toContainText('Someone has to empty it')
  await commentAt(page, 'step', 2, on(DISK, 'name', 'Disk', 3), 'On its name')
  const whole = await commentAt(page, 'step', 2, { item: DISK, quote: 'On Disk' }, 'On all of it')

  await expect(page.locator('.item-marker')).toHaveCount(1)
  const mark = itemMarker(page, 'On Disk')
  await expect(mark).toHaveText('2')
  await expect(mark).toHaveAccessibleName('Comment: On Disk, 2 comments, Not Delivered')
  await expect(mark).toHaveCSS('border-top-style', 'solid')
  // The item's own comments come before those on its words, in the list and from the keyboard.
  await expect(rows(page).locator('.comment-index-text')).toHaveText(['On all of it', 'On its name', 'Who runs it?'])
  expect(await page.locator('.comment-layer button').evaluateAll((all) => all.map((b) => b.className.split(' ')[0]))).toEqual(['item-marker', 'comment-marker'])

  // The agent answers one: the marker says so before anything else.
  await reply(svc, 'step', whole, 'Yes, it is.')
  await expect(mark).toHaveAttribute('data-mark', 'unseen')
  await expect(mark).toHaveAccessibleName('Comment: On Disk, 2 comments, Replied, Not Delivered, new reply')
  await expect(mark.locator('.comment-dot')).toBeVisible()

  // Focus shows both; a press pins the first.
  await mark.focus()
  await expect(page.locator('[data-card="preview"] .thread-card-thread')).toHaveCount(2)
  await page.keyboard.press('Enter')
  await expect(page.locator('[data-card="preview"]')).toHaveCount(0)
  const card = pinnedCard(page)
  await expect(card).toHaveAccessibleName('Thread: On Disk')
  await expect(card).toContainText('On all of it')
  await expect(card).toContainText('1 of 2')
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  const [previous, next] = [card.getByRole('button', { name: 'Previous' }), card.getByRole('button', { name: 'Next' })]
  await expect(previous).toHaveAttribute('aria-disabled', 'true')
  await next.focus()
  await page.keyboard.press('Enter')
  await expect(card).toHaveAccessibleName('Thread: clean-up job')
  await expect(card).toContainText('2 of 2')
  await expect(next).toBeFocused()
  await expect(next).toHaveAttribute('aria-disabled', 'true')
  await page.keyboard.press('Enter')
  await expect(card).toHaveAccessibleName('Thread: clean-up job')
  await previous.focus()
  await page.keyboard.press('Enter')
  await expect(card).toHaveAccessibleName('Thread: On Disk')
  await expect(previous).toBeFocused()

  // The agent answers, and then puts the old words back, so the other comment leaves the marker: the card stays, focus too.
  await reply(svc, 'step', whole, 'It is swept nightly.')
  await expect(card).toContainText('It is swept nightly.')
  await expect(previous).toBeFocused()
  const scroll = await page.evaluate(() => scrollY)
  await publish(svc, 'step', 'options', 'Step', CACHE)
  await expect.poll(() => highlighted(page)).toEqual(['Disk', 'clean-up job'])
  await expect(mark).toHaveText('')
  await expect(card).toHaveAccessibleName('Thread: On Disk')
  await expect(previous).toBeFocused()
  expect(await page.evaluate(() => scrollY)).toBe(scroll)
  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)
  await expect(mark).toBeFocused()
  await expect(page.locator('[data-card="preview"]')).toHaveCount(0)
})

for (const width of [1280, 375, 320]) {
  test(`open_card_stays_put_when_its_item_gains_a_thread at ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await publish(svc, 'put', 'options', 'Put', CACHE)
    await pair(page, svc, '/pages/put')
    await expect(option(page, 'On Disk')).toBeVisible()
    await commentAt(page, 'put', 1, on(DISK, 'cons', 'clean-up job', 8), 'Who runs it?')
    // Asked about the whole option: on one line with its tag, its time and, soon, its version. The name is a long one.
    await page.evaluate(
      async ([item, quote]) => {
        const body = { kind: 'comment', version: 1, client_id: '01J00000000000000000000000', data: { text: 'Is it the default?', ask: true }, anchor: { item, quote } }
        const headers = { 'X-Agent-Office': '1', 'Content-Type': 'application/json' }
        const out = await fetch('/api/pages/put/answers', { method: 'POST', headers, body: JSON.stringify(body) })
        if (!out.ok) throw new Error(`${out.status} ${await out.text()}`)
      },
      [DISK, title] as const,
    )
    const mark = page.locator('.item-marker')
    await expect(mark).toHaveCount(1)
    const card = pinnedCard(page)
    const surface = width < 896 ? page.locator('.comment-sheet') : card
    const [close, replies, box] = [surface.getByRole('button', { name: /^Close/ }), card.getByRole('button', { name: 'Reply', exact: true }), card.getByRole('textbox', { name: 'Reply' })]
    const quote = card.locator('.thread-card-quote')
    const next = card.getByRole('button', { name: 'Next' })
    /** Where each part of the open card is, on the page, once it is no longer growing in. */
    const places = async (parts: Locator[]) => {
      await surface.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
      return Promise.all(parts.map((part) => part.evaluate((el) => (({ x, y, width: w, height: h }) => [x + scrollX, y + scrollY, w, h])(el.getBoundingClientRect()))))
    }

    // With Reply showing.
    await mark.click()
    await expect(card).toContainText('Is it the default?')
    await expect(next).toHaveCount(0)
    const parts = [close, replies, card.locator('.thread-card-text').first()]
    const before = await places(parts)
    const quoteHeight = (await places([quote]))[0]?.[3]
    await publish(svc, 'put', 'options', 'Put', rewritten)
    await expect(next).toBeVisible()
    await expect(card).toContainText('Made on version 1')
    expect(await places(parts)).toEqual(before)
    expect((await places([quote]))[0]?.[3]).toBe(quoteHeight)
    // Room for some words of a long name, and every control on its line.
    expect((await places([quote]))[0]?.[2]).toBeGreaterThanOrEqual(width === 320 ? 110 : 160)
    const tops = await places([close, next, card.getByRole('button', { name: 'Previous' })])
    expect(new Set(tops.map(([, y]) => y)).size).toBe(1)
    await page.keyboard.press('Escape')
    await expect(card).toHaveCount(0)

    // With a line half typed.
    await publish(svc, 'put', 'options', 'Put', CACHE)
    await expect.poll(() => highlighted(page)).toEqual(['clean-up job'])
    await mark.click()
    await expect(next).toHaveCount(0)
    await replies.click()
    await page.keyboard.type('Half a line')
    await page.keyboard.press('ArrowLeft')
    const typing = [close, box, card.getByRole('button', { name: 'Send' })]
    const typed = await places(typing)
    await publish(svc, 'put', 'options', 'Put', rewritten)
    await expect(next).toBeVisible()
    expect(await places(typing)).toEqual(typed)
    await expect(box).toBeFocused()
    await page.keyboard.type('X')
    await expect(box).toHaveValue('Half a linXe')
  })
}

/** Whether an element's text runs past its box, and so is cut with "…". */
const isCut = (l: Locator) => l.evaluate((el) => el.scrollWidth > el.clientWidth)

test('version_note_is_whole_in_a_narrow_card', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 900 })
  await publish(svc, 'note', 'options', 'Note', CACHE)
  await pair(page, svc, '/pages/note')
  await expect(option(page, 'On Disk')).toBeVisible()
  const ask = { data: { text: 'Is it the default?', ask: true }, anchor: { item: DISK, quote: 'On Disk' } }
  const yours = await page.evaluate(
    async ([body]) => {
      const headers = { 'X-Agent-Office': '1', 'Content-Type': 'application/json' }
      const out = await fetch('/api/pages/note/answers', { method: 'POST', headers, body: JSON.stringify(body) })
      return out.status
    },
    [{ kind: 'comment', version: 1, client_id: ulid(), ...ask }] as const,
  )
  expect(yours).toBeLessThan(300)
  const [dataFile, anchorFile] = [join(svc.tmp, 'ask-data.json'), join(svc.tmp, 'ask-anchor.json')]
  writeFileSync(dataFile, JSON.stringify({ text: 'Which one do you mean?', ask: true }))
  writeFileSync(anchorFile, JSON.stringify({ item: { ...DISK, id: 'memory' }, quote: 'In Memory' }))
  const out = await cli(svc, 'answer', 'note', '--kind', 'comment', '--version', '1', '--data', dataFile, '--anchor', anchorFile)
  expect(out.code).toBe(0)
  await expect(page.locator('.item-marker')).toHaveCount(2)
  await publish(svc, 'note', 'options', 'Note', rewritten)
  await expect(option(page, 'On Disk')).toContainText('Someone has to empty it')

  for (const [name, who] of [['On Disk', 'You'], ['In Memory', 'Agent']] as const) {
    await itemMarker(page, name).click()
    const entry = pinnedCard(page).locator('.thread-card-entry').first()
    await expect(entry).toContainText(who)
    await expect(entry.locator('.tag.ask')).toBeVisible()
    const note = entry.locator('.thread-card-made')
    await expect(note).toHaveText('Made on version 1')
    expect(await isCut(note), who).toBe(false)
    // All on one line, the time still there.
    const line = await entry.locator('.tag.ask, time, .thread-card-made').evaluateAll((els) => els.map((el) => el.getBoundingClientRect()).map((r) => [r.width, r.top + r.height / 2]))
    expect(line).toHaveLength(3)
    expect(Math.min(...line.map(([w]) => w ?? 0))).toBeGreaterThan(20)
    const middles = line.map(([, y]) => y ?? 0)
    expect(Math.max(...middles) - Math.min(...middles)).toBeLessThan(6)
    await page.keyboard.press('Escape')
    await expect(pinnedCard(page)).toHaveCount(0)
  }
})

for (const [width, touch] of [[1280, false], [375, true], [320, false]] as const) {
  test(`cut_quote_is_whole_on_a_press at ${width}${touch ? ' on touch' : ''}`, async ({ browser }) => {
    const words = 'It survives a restart, a power cut and a move to another rack, and nobody has to do anything about it afterwards, not even once.'
    const data = (summary: string, cons = ['Needs a clean-up job']) => ({
      questions: [{ id: 'cache', title: 'Where?', options: [{ id: 'disk', name: 'On Disk', summary, cons }] }],
    })
    await publish(svc, 'quote', 'options', 'Quote', data(words))
    const context = await browser.newContext({ viewport: { width, height: 900 }, hasTouch: touch, isMobile: touch })
    try {
      const page = await context.newPage()
      await pair(page, svc, '/pages/quote')
      await expect(option(page, 'On Disk')).toBeVisible()
      await commentAt(page, 'quote', 1, on(DISK, 'summary', words), 'Even twice?')
      await publish(svc, 'quote', 'options', 'Quote', data('Slower, but it stays.'))
      const mark = itemMarker(page, 'On Disk')
      await expect(mark).toHaveCount(1)
      const press = (l: Locator) => (touch ? l.tap() : l.click())
      await press(mark)
      const card = pinnedCard(page)
      const quote = card.locator('.thread-card-quote').getByRole('button')
      await expect(quote).toHaveAttribute('aria-expanded', 'false')
      await expect(quote).toHaveAccessibleName(`On “${words}”`)
      expect(await isCut(quote)).toBe(true)
      const surface = width < 896 ? page.locator('.comment-sheet') : card
      const close = surface.getByRole('button', { name: /^Close/ })
      const tall = async (l: Locator) => (await l.boundingBox())?.height ?? 0
      const settled = () => surface.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
      await settled()
      const before = await tall(quote)

      await press(quote)
      await expect(quote).toHaveAttribute('aria-expanded', 'true')
      await expect(quote).toBeFocused()
      expect(await isCut(quote)).toBe(false)
      expect(await tall(quote)).toBeGreaterThan(before + 20)

      // The agent answers and makes another comment Outdated there: it stays whole, and nothing in the card moves.
      const places = () =>
        Promise.all([close, quote, card.locator('.thread-card-text').first()].map(async (l) => ({ ...(await l.boundingBox()), y: 0, top: await l.evaluate((el) => el.getBoundingClientRect().top + scrollY) })))
      await commentAt(page, 'quote', 2, on(DISK, 'cons', 'clean-up job', 8), 'Who runs it?')
      await expect.poll(() => highlighted(page)).toEqual(['clean-up job'])
      const placed = await places()
      await publish(svc, 'quote', 'options', 'Quote', data('Slower, but it stays.', ['Someone has to empty it']))
      const [previous, next] = [card.getByRole('button', { name: 'Previous' }), card.getByRole('button', { name: 'Next' })]
      await expect(card).toContainText('2 of 2')
      await expect(quote).toHaveAttribute('aria-expanded', 'true')
      await expect(quote).toBeFocused()
      expect(await places()).toEqual(placed)

      // Cut again on the next press, from the keyboard too.
      await page.keyboard.press('Enter')
      await expect(quote).toHaveAttribute('aria-expanded', 'false')
      expect(await tall(quote)).toBe(before)
      await page.keyboard.press('Space')
      await expect(quote).toHaveAttribute('aria-expanded', 'true')

      // The other comment's quote fits: plain text, no button. Back again, this one starts cut.
      await press(previous)
      await expect(card.locator('.thread-card-quote')).toHaveText('On “clean-up job”')
      await expect(card.locator('.thread-card-quote').getByRole('button')).toHaveCount(0)
      await press(next)
      await expect(quote).toHaveAttribute('aria-expanded', 'false')
    } finally {
      await context.close()
    }
  })
}

test('focused_quote_stays_a_button_once_it_fits', async ({ page }) => {
  const words = 'It survives a restart, a power cut and a move to another rack.'
  await page.setViewportSize({ width: 375, height: 900 })
  await publish(svc, 'wide', 'options', 'Wide', { questions: [{ id: 'cache', title: 'Where?', options: [{ id: 'disk', name: 'On Disk', summary: words }] }] })
  await pair(page, svc, '/pages/wide')
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, 'wide', 1, on(DISK, 'summary', words), 'Even twice?')
  await expect.poll(() => highlighted(page)).toEqual([words])
  await rows(page).getByRole('button', { name: /^Show: / }).click()
  const line = pinnedCard(page).locator('.thread-card-words')
  const quote = pinnedCard(page).locator('.thread-card-quote').getByRole('button')
  await expect(quote).toBeVisible()
  await quote.focus()
  // The same sheet, under 40 rem still, now with room for all of it.
  await page.setViewportSize({ width: 620, height: 900 })
  await expect.poll(() => isCut(line)).toBe(false)
  await frames(page)
  await expect(quote).toBeFocused()
  await expect(quote).toHaveAttribute('aria-expanded', 'false')
})

test('refused_whole_item_comment_draws_no_marker', async ({ page }) => {
  await publish(svc, 'no', 'options', 'No', CACHE)
  await pair(page, svc, '/pages/no')
  await expect(option(page, 'On Disk')).toBeVisible()
  await page.route('**/api/pages/no/answers', (route) =>
    route.request().method() === 'POST'
      ? route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' })
      : route.continue(),
  )
  await option(page, 'On Disk').hover()
  await icon(page, 'Comment on On Disk').click()
  await page.keyboard.type('Refused.')
  await page.keyboard.press('Enter')
  await expect(rows(page)).toContainText('Not Sent (version_gone)')
  await frames(page)
  await expect(page.locator('.item-marker')).toHaveCount(0)
})

test('index_show_unfolds_the_group_of_a_comment', async ({ page }) => {
  const filler = Array.from({ length: 12 }, (_, i) => ({ type: 'text', body: `${wordy(`f${i}x`, 80)}` }))
  await publish(svc, 'fold', 'blocks', 'Fold', {
    blocks: [
      {
        type: 'group',
        title: 'Outer',
        folded: true,
        blocks: [
          {
            type: 'group',
            title: 'Inner',
            folded: true,
            blocks: [
              { type: 'text', id: 'deep', body: 'Kept two folds down.' },
              { type: 'choice', id: 'c', label: 'Pick One', options: [{ id: 'x', name: 'Ex' }, { id: 'y', name: 'Why' }] },
            ],
          },
        ],
      },
      { type: 'group', id: 'own', title: 'Its Own Fold', folded: true, blocks: [{ type: 'text', body: 'Nothing on this.' }] },
      ...filler,
    ],
  })
  await pair(page, svc, '/pages/fold')
  await expect(article(page).getByRole('button', { name: 'Outer', exact: true })).toBeVisible()
  await commentAt(page, 'fold', 1, on({ kind: 'block', id: 'deep' }, 'body', 'two folds', 5), 'On its words')
  await commentAt(page, 'fold', 1, { item: { kind: 'option', of: 'c', id: 'y' }, quote: 'Why' }, 'On the option')
  await commentAt(page, 'fold', 1, { item: { kind: 'block', id: 'own' }, quote: 'Its Own Fold' }, 'On the group')
  await expect(rows(page)).toHaveCount(3)
  const expanded = (name: string) => article(page).getByRole('button', { name, exact: true }).getAttribute('aria-expanded')
  const show = async (text: string) => {
    await page.evaluate(() => scrollTo(0, document.body.scrollHeight))
    await rows(page).filter({ hasText: text }).getByRole('button', { name: /^Show/ }).click()
  }

  await show('On its words')
  await expect(pinnedCard(page)).toHaveAccessibleName('Thread: two folds')
  expect(await expanded('Outer')).toBe('true')
  expect(await expanded('Inner')).toBe('true')
  expect(await expanded('Its Own Fold')).toBe('false')
  await expect(article(page).getByText('Kept two folds down.')).toBeInViewport()
  expect(await highlighted(page)).toEqual(['two folds'])
  expect(await pinnedCard(page).evaluate((el) => el.contains(document.activeElement))).toBe(true)

  // An item inside, folded again: its marker is in view, with its card under it.
  await article(page).getByRole('button', { name: 'Outer', exact: true }).click()
  await show('On the option')
  await expect(pinnedCard(page)).toHaveAccessibleName('Thread: Why')
  await expect(itemMarker(page, 'Why')).toBeInViewport()
  // By its place, not its box: it is still growing in.
  const gap = await pinnedCard(page).evaluate((card, mark) => {
    const at = document.querySelector(`.item-marker[data-item='${mark}']`)?.getBoundingClientRect()
    return (card as HTMLElement).offsetTop - scrollY - (at?.bottom ?? 0)
  }, '["option","c","y"]')
  expect(gap).toBeGreaterThanOrEqual(0)
  expect(gap).toBeLessThanOrEqual(8)

  // A comment on a group itself opens that group too.
  await show('On the group')
  await expect(pinnedCard(page)).toHaveAccessibleName('Thread: Its Own Fold')
  expect(await expanded('Its Own Fold')).toBe('true')
  await expect(itemMarker(page, 'Its Own Fold')).toBeInViewport()
})

/** Every item of the page, as the marks say: what a comment on the whole of it needs. */
const wholeItems = (page: Page): Promise<string[]> =>
  article(page).evaluate((el) =>
    [...el.querySelectorAll('[data-ao-item]')].filter((i) => i.querySelector('.comment-tools')).map((i) => i.getAttribute('data-ao-item') ?? ''),
  )

/** The item a key names (`itemKey`). */
function itemOf(key: string): Record<string, unknown> {
  const [kind, a, b] = JSON.parse(key) as [string, unknown, unknown]
  if (kind === 'summary' || kind === 'result') return { kind }
  if (kind === 'option') return { kind, of: a, id: b }
  if (kind === 'section') return { kind, index: a, heading: b }
  return b === undefined ? { kind, id: a } : { kind, type: a, path: b }
}

/**
 * Where every element of the article is, but for what the comment surface draws, the lists under the
 * form, and the pieces of a code view, whose colours may come between two readings.
 */
const articlePlaces = (page: Page): Promise<string> =>
  article(page).evaluate((el) =>
    [...el.querySelectorAll('.page-head *, .result *, .answer-form *')]
      .filter((e) => !e.closest('.comment-tools svg') && !e.parentElement?.closest('.code-view, .diff-view'))
      .map((e) => {
        const { x, y, width, height } = e.getBoundingClientRect()
        return [x + scrollX, y + scrollY, width, height].map((n) => n.toFixed(2)).join(' ')
      })
      .join('\n'),
  )

for (const [width, touch] of [[1280, false], [600, false], [375, false], [375, true], [320, false], [320, true]] as const) {
  test(`item_markers_cover_nothing_and_move_nothing at ${width}${touch ? ' on touch' : ''}`, async ({ browser }) => {
    test.setTimeout(120_000)
    const context = await browser.newContext({ viewport: { width, height: 900 }, hasTouch: touch, isMobile: touch })
    const page = await context.newPage()
    for (const [id, { type, data, state }] of Object.entries(CORNERS)) await publish(svc, id, type, `Page ${id}`, data, state)
    await pair(page, svc, '/pages/links')
    for (const id of Object.keys(CORNERS)) {
      await page.goto(`${svc.origin}/pages/${id}`)
      await expect(page.locator('.page-head h1')).toHaveText(`Page ${id}`)
      const items = await wholeItems(page)
      expect(items.length).toBeGreaterThan(0)
      const before = await articlePlaces(page)
      // Two on each, so each marker is as wide as it gets.
      for (const key of items) for (const n of [1, 2]) await commentAt(page, id, 1, { item: itemOf(key), quote: 'It' }, `${n}`)
      await expect(rows(page)).toHaveCount(items.length * 2)
      const drawn = page.locator('.item-marker:visible')
      const folded = id === 'blocks' ? 1 : 0
      await expect(drawn).toHaveCount(items.length - folded)
      await frames(page)
      expect(await underIcons(page, '.comment-tools, .item-marker'), `${id} at ${width}`).toEqual([])
      expect(await articlePlaces(page), `${id} at ${width} moved`).toBe(before)
      // Beside its icons, left of them.
      const off = await article(page).evaluate((el) =>
        [...el.querySelectorAll<HTMLElement>('.item-marker')].flatMap((m) => {
          const item = el.querySelector(`[data-ao-item="${CSS.escape(m.dataset.item ?? '')}"]`)
          const tools = item?.querySelector('.comment-tools')?.getBoundingClientRect()
          const at = m.getBoundingClientRect()
          const top = item?.getBoundingClientRect().top ?? 0
          if (at.width === 0) return []
          return tools && tools.left - at.right >= -0.5 && tools.left - at.right < 4 && Math.abs((at.top + at.bottom) / 2 - top) <= 24 ? [] : [m.ariaLabel ?? '']
        }),
      )
      expect(off, `${id} at ${width}`).toEqual([])
    }
    await context.close()
  })
}

test('two_markers_in_one_spot_are_both_reached', async ({ browser }) => {
  test.setTimeout(120_000)
  for (const [width, touch] of [[1280, false], [600, false], [375, false], [375, true]] as const) {
    const context = await browser.newContext({ viewport: { width, height: 900 }, hasTouch: touch, isMobile: touch })
    const page = await context.newPage()
    const id = `spot-${width}${touch}`
    await publish(svc, id, 'options', 'Spot', {
      summary: wordy('s'),
      questions: [{ id: 'q', title: 'Which?', options: [{ id: 'a', name: title, summary: 'One.' }, { id: 'b', name: 'B' }] }],
    })
    await pair(page, svc, `/pages/${id}`)
    const spots = [
      { item: { kind: 'summary' }, part: 'summary', text: wordy('s'), scope: article(page).locator('.summary') },
      { item: { kind: 'option', of: 'q', id: 'a' }, part: 'name', text: title, scope: article(page).locator('.option-name').first() },
    ]
    for (const { item, part, text, scope } of spots) {
      const word = await lastOfFirstLine(scope)
      // Two on the last words before the icons, and two on the item.
      for (const n of [1, 2]) await commentAt(page, id, 1, on(item, part, word, text.indexOf(word)), `Words ${n} of ${word}`)
      for (const n of [1, 2]) await commentAt(page, id, 1, { item, quote: text.slice(0, 80) }, `Item ${n}`)
    }
    const all = page.locator('.comment-layer button')
    await expect(all).toHaveCount(6)
    await frames(page)
    for (let i = 0; i < 6; i++) {
      const mark = all.nth(i)
      const name = `${await mark.getAttribute('aria-label')} at ${width}${touch ? ' on touch' : ''}`
      await mark.evaluate((el) => el.scrollIntoView({ block: 'center' }))
      const at = await mark.boundingBox()
      if (!at) throw new Error(`${name} is not drawn`)
      const [x, y] = [at.x + at.width / 2, at.y + at.height / 2]
      if (touch) await page.touchscreen.tap(x, y)
      else await page.mouse.click(x, y)
      await expect(mark, name).toHaveAttribute('aria-expanded', 'true')
      await page.keyboard.press('Escape')
      await expect(mark, name).toHaveAttribute('aria-expanded', 'false')
    }
    // From the keyboard, each in turn.
    await all.first().focus()
    for (let i = 1; i < 6; i++) {
      await page.keyboard.press('Tab')
      await expect(all.nth(i)).toBeFocused()
    }
    await context.close()
  }
})

test('code_in_a_list_starts_below_the_icons', async ({ page }) => {
  const code = '```ts\nconst a = 1\n```'
  const nested = code.replace(/\n/g, '\n  ')
  await publish(svc, 'nested', 'blocks', 'Nested', {
    summary: `- ${nested}`,
    blocks: [
      { type: 'text', body: `- ${nested}` },
      { type: 'text', body: `> ${code.replace(/\n/g, '\n> ')}` },
      { type: 'text', body: '> | A | B |\n> |---|---|\n> | 1 | 2 |' },
      { type: 'text', body: `Words first.\n\n- One\n\n  ${nested}` },
      { type: 'text', body: `Words first.\n\n${code}` },
    ],
  })
  await pair(page, svc, '/pages/nested')
  await expect(article(page).locator('.block-text')).toHaveCount(5)
  /** From an element's top to the bottom of its item's icons, and to the bottom of what comes before it. */
  const gaps = (scope: Locator) =>
    scope.evaluate((el) => {
      const item = el.closest('[data-ao-item]')
      const top = el.getBoundingClientRect().top
      const before = item?.querySelector('.md p')?.getBoundingClientRect().bottom
      return { icons: top - (item?.querySelector('.comment-tools')?.getBoundingClientRect().bottom ?? 0), before: before === undefined ? 0 : top - before }
    })
  for (const width of [1280, 375]) {
    await page.setViewportSize({ width, height: 900 })
    const blocks = article(page).locator('.block-text')
    for (const first of [article(page).locator('.summary .code-view'), blocks.nth(0).locator('.code-view'), blocks.nth(1).locator('.code-view'), blocks.nth(2).locator('table')]) {
      expect((await gaps(first)).icons, `at ${width}`).toBeGreaterThanOrEqual(-0.5)
    }
    // Later in the text, the icons move nothing.
    for (const later of [blocks.nth(3).locator('.code-view'), blocks.nth(4).locator('.code-view')]) {
      const { before } = await gaps(later)
      const icons = (display: string) =>
        page.evaluate((d) => document.querySelectorAll<HTMLElement>('.comment-tools').forEach((t) => (t.style.display = d)), display)
      await icons('none')
      expect((await gaps(later)).before, `at ${width}`).toBe(before)
      await icons('')
    }
  }
})

test('long_word_in_a_summary_wraps', async ({ page }) => {
  await publish(svc, 'word', 'options', 'Word', { ...CACHE, summary: `See ${'unbroken'.repeat(20)} for more.` })
  await pair(page, svc, '/pages/word')
  await page.setViewportSize({ width: 375, height: 900 })
  await expect(article(page).locator('.summary')).toContainText('unbroken')
  expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBeLessThanOrEqual(0)
  expect(await underIcons(page)).toEqual([])
})

test('nothing_is_repainted_while_a_selection_is_dragged', async ({ page }) => {
  await publish(svc, 'drag', 'checks', 'Drag', { summary: 'The merge checks so far.' }, {
    steps: { build: { name: 'Build', state: 'running', detail: 'Took forty seconds.' } },
  })
  await pair(page, svc, '/pages/drag')
  await expect(article(page).locator('.step-detail')).toContainText('forty')
  await commentAt(page, 'drag', 1, on({ kind: 'step', id: 'build' }, 'detail', 'forty seconds', 5), 'Why so long?')
  await expect(marker(page, 'forty seconds')).toHaveCount(1)
  const words = await boxOf(article(page).locator('.summary'), 'merge checks')
  await page.mouse.move(words.left + 1, (words.top + words.bottom) / 2)
  await page.mouse.down()
  await page.mouse.move(words.right - 1, (words.top + words.bottom) / 2, { steps: 4 })
  await patchState(svc, 'drag', { steps: { build: { detail: 'Failed at once.' } } })
  await expect(article(page).locator('.step-detail')).toHaveText('Failed at once.')
  await frames(page)
  await expect(marker(page, 'forty seconds'), 'still down').toHaveCount(1)
  expect(await selectedText(page)).toBe('merge checks')
  await page.mouse.up()
  await expect(marker(page, 'forty seconds')).toHaveCount(0)
  await expect(rows(page).locator('.comment-index-note')).toHaveText('Outdated')
  await expect(commentControl(page)).toBeVisible()
})

test('a_page_without_comments_draws_nothing_for_them', async ({ page }) => {
  await publish(svc, 'with', 'options', 'With Comments', CACHE)
  await publish(svc, 'without', 'options', 'Without Any', CACHE)
  // Reading a page's texts looks for its marks; this counts each time anything does.
  await page.addInitScript(() => {
    const w = window as unknown as { __aoReads: number }
    w.__aoReads = 0
    for (const proto of [Element.prototype, Document.prototype, DocumentFragment.prototype]) {
      const all = proto.querySelectorAll
      proto.querySelectorAll = function (this: Element, selector: string) {
        if (selector.includes('[data-ao-item]')) w.__aoReads += 1
        return all.call(this, selector)
      } as typeof proto.querySelectorAll
    }
  })
  const reads = () => page.evaluate(() => (window as unknown as { __aoReads: number }).__aoReads)
  await pair(page, svc, '/pages/without')
  await expect(option(page, 'On Disk')).toBeVisible()
  await frames(page)
  await expect(page.locator('.comment-anchor')).toHaveCount(0)
  expect(await reads(), 'its texts are not read').toBe(0)
  await page.evaluate(() => ((window as unknown as { __aoSame: boolean }).__aoSame = true))

  // To a page with a comment, and back, without a reload: its comments stay behind.
  const open = async (title: string) => {
    await page.keyboard.press('Control+K')
    await page.keyboard.type(title)
    const preview = page.getByRole('dialog', { name: 'Find a page' }).getByRole('region', { name: 'Preview' })
    await expect(preview.locator('.card-title')).toHaveText(title)
    await page.keyboard.press('Enter')
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
  }
  await commentAt(page, 'with', 1, on(DISK, 'summary', 'restart', 11), 'About it')
  await open('With Comments')
  await expect.poll(() => highlighted(page)).toEqual(['restart'])
  expect(await reads(), 'a page with a comment is read').toBeGreaterThan(0)
  await expect(marker(page, 'restart')).toHaveCount(1)
  await expect(rows(page)).toHaveCount(1)
  await open('Without Any')
  await expect(rows(page)).toHaveCount(0)
  await expect(page.locator('.comment-anchor')).toHaveCount(0)
  expect(await highlighted(page)).toEqual([])
  expect(await page.evaluate(() => (window as unknown as { __aoSame?: boolean }).__aoSame), 'no reload').toBe(true)

  // The first comment brings the layer.
  await select(page, option(page, 'On Disk').locator('.cons li'), 'clean-up')
  await send(page, 'Comment on On Disk', 'The first')
  await expect.poll(() => highlighted(page)).toEqual(['clean-up'])
  await expect(marker(page, 'clean-up')).toHaveCount(1)
})

test('preview_draws_no_comment_controls', async ({ page }) => {
  await publish(svc, 'open', 'options', 'Open Page', CACHE)
  await publish(svc, 'other', 'options', 'Other Page', CACHE)
  await pair(page, svc, '/pages/open')
  await expect(option(page, 'On Disk')).toBeVisible()
  await commentAt(page, 'open', 1, on(DISK, 'summary', 'restart', 11), 'About it')
  await expect.poll(() => highlighted(page)).toEqual(['restart'])

  await page.keyboard.press('Control+K')
  await page.keyboard.type('Other Page')
  const preview = page.getByRole('dialog', { name: 'Find a page' }).getByRole('region', { name: 'Preview' })
  await expect(preview.locator('.card-title')).toHaveText('Other Page')
  await expect(preview.locator('.preview-frame')).toContainText('Survives a restart')
  await expect(preview.locator('[data-ao-item], [data-ao-part], .comment-tools, .comment-marker, .comment-layer, .comment-surface')).toHaveCount(0)
  expect(await highlighted(page)).toEqual(['restart'])
  await page.keyboard.press('Escape')
  expect(await highlighted(page)).toEqual(['restart'])
  await expect(marker(page, 'restart')).toHaveCount(1)
})

test.describe('with a run', () => {
  /** The process groups of the fake runs this test started, as they wrote them down. */
  function fakeGroups(): number[] {
    const dir = join(svc.tmp, 'fake')
    return readdirSync(dir)
      .filter((n) => n.endsWith('.pgids'))
      .flatMap((n) => readFileSync(join(dir, n), 'utf8').split('\n').map(Number))
      .filter((pid) => Number.isInteger(pid) && pid > 1)
  }

  // The fake dialog and the fake `claude`, through the debug build's test hooks, as in unattended.spec.ts.
  test.beforeEach(async () => {
    await stopService(svc)
    svc = await startService({
      hooks: true,
      env: (tmp) => {
        mkdirSync(join(tmp, 'fake'), { recursive: true })
        return {
          AGENT_OFFICE_OSASCRIPT: FAKE_OSASCRIPT,
          AO_DIALOG_LOG: join(tmp, 'dialog.log'),
          AO_DIALOG_MODE: join(tmp, 'dialog.mode'),
          AGENT_OFFICE_RESUME_PROGRAM: FAKE_CLAUDE,
          AO_FAKE_DIR: join(tmp, 'fake'),
          AGENT_OFFICE_RUN_QUIET_MS: '300',
          AGENT_OFFICE_RUN_SETTLE_MS: '100',
          AGENT_OFFICE_RUN_GAP_MS: '2000',
          AGENT_OFFICE_RUN_CAP_MS: '60000',
          AGENT_OFFICE_RUN_GRACE_MS: '3000',
          AGENT_OFFICE_RUN_RENEW_MS: '1000',
          CLAUDE_PROJECT_DIR: '',
        }
      },
    })
  })

  test.afterEach(() => {
    for (const pgid of fakeGroups()) {
      try {
        process.kill(-pgid, 'SIGKILL')
      } catch {
        // Already gone.
      }
    }
  })

  test('markers_follow_a_banner_that_arrives', async ({ page }) => {
    const project = join(svc.tmp, 'proj')
    const config = join(svc.tmp, 'config')
    mkdirSync(project, { recursive: true })
    mkdirSync(join(config, 'projects/p'), { recursive: true })
    mkdirSync(join(config, 'sessions'), { recursive: true })
    const transcript = join(config, `projects/p/${SESSION}.jsonl`)
    writeFileSync(transcript, '{}\n')
    const old = new Date(Date.now() - 60_000)
    utimesSync(transcript, old, old)
    const who = { session: SESSION, folder: project, records_dir: config }
    expect((await socket(svc, 'POST', '/signals', { ...who, signal: 'stop_idle', path: '/usr/bin:/bin' })).status).toBe(204)
    writeFileSync(join(svc.tmp, 'fake/mode'), 'stubborn 60')
    const published = await socket(svc, 'POST', '/pages', {
      ...who,
      id: 'run-page',
      page_type: 'checks',
      title: 'Run Page',
      data: { summary: 'The merge checks so far.' },
      state: { steps: { build: { name: 'Build', state: 'pass', detail: 'Took forty seconds.' } } },
      unattended_requested: true,
    })
    expect(published.status).toBe(200)
    await pair(page, svc, '/pages/run-page')
    await expect(article(page).locator('.step-detail')).toContainText('forty')
    // Reopening is off until both comments are in, so the banner arrives after they are drawn.
    await commentAt(page, 'run-page', 1, on({ kind: 'summary' }, 'summary', 'merge checks', 4), 'Which?')
    await commentAt(page, 'run-page', 1, on({ kind: 'step', id: 'build' }, 'detail', 'forty seconds', 5), 'Why?')
    await expect(markers(page)).toHaveCount(2)
    await marker(page, 'forty seconds').click()
    await expect(page.locator('.comment-layer .comment-ring')).toHaveCount(1)

    /** How far each marker and the ring are from their words' boxes. */
    const places = () =>
      page.evaluate(() => {
        const ranges = [...(CSS.highlights.get('ao-comment') ?? [])] as Range[]
        const boxes = ranges.map((r) => r.getBoundingClientRect())
        const marks = [...document.querySelectorAll('.comment-layer .comment-marker')].map((m) => m.getBoundingClientRect())
        const ring = document.querySelector('.comment-layer .comment-ring')?.getBoundingClientRect()
        const last = boxes[1]
        if (!ring || !last) throw new Error('missing box')
        return { tops: boxes.map((b) => b.top), marks: marks.map((m, i) => m.top - (boxes[i]?.top ?? 0)), ring: ring.top - last.top }
      })
    const before = await places()
    expect((await socket(svc, 'POST', '/test-hooks/set-unattended', { on: true })).status).toBe(200)
    await page.evaluate(async () => {
      await fetch('/api/pages/run-page/answers', {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify({ version: 1, kind: 'message', client_id: 'e2e-run-1', data: { text: 'Do the thing' } }),
      })
    })
    await expect(page.locator('.run-banner')).toBeVisible({ timeout: 20_000 })
    await frames(page)
    const after = await places()
    // The banner comes under the summary and moved the step's words, and what is drawn on them moved along.
    expect(Math.abs((after.tops[1] ?? 0) - (before.tops[1] ?? 0))).toBeGreaterThan(10)
    for (const [i, off] of after.marks.entries()) expect(Math.abs(off - (before.marks[i] ?? 0))).toBeLessThanOrEqual(1)
    expect(Math.abs(after.ring - before.ring)).toBeLessThanOrEqual(1)
  })
})
