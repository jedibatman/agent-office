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
  pair,
  patchState,
  publish,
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

/** Posts a comment on `version` of page `id` from the paired page, as its browser would. */
async function commentAt(page: Page, id: string, version: number, anchor: Anchor, text: string): Promise<string> {
  const out = await page.evaluate(
    async ([pageId, body]) => {
      const res = await fetch(`/api/pages/${encodeURIComponent(pageId)}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      })
      return { status: res.status, body: (await res.json()) as { id: string } }
    },
    [id, { kind: 'comment', version, client_id: ulid(), data: { text }, anchor }] as const,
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

const option = (page: Page, name: string) => article(page).locator('.option', { has: page.getByRole('radio', { name, exact: true }) })

/** An item's own icon: "Comment on" or "Ask about", and its name. */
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
 * What lies under an item's icons or their margin: every word, link, control and picture of the
 * article whose box meets a toolbar's. Pictures an image block shows are left out: icons may lie over those.
 */
const underIcons = (page: Page): Promise<string[]> =>
  article(page).evaluate((el) => {
    const all = [...el.querySelectorAll('.comment-tools')].filter((t) => t.checkVisibility())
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
    // Two pairs on one another.
    all.forEach((t, i) => {
      const a = t.getBoundingClientRect()
      for (const other of all.slice(i + 1)) {
        const b = other.getBoundingClientRect()
        if (a.left < b.right && a.right > b.left && a.top < b.bottom - 0.5 && a.bottom > b.top + 0.5) out.push(`${t.ariaLabel} on ${other.ariaLabel}`)
      }
    })
    return out
  })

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
  const ask = await icon(page, 'Ask about On Disk').boundingBox()
  if (!card || !ask) throw new Error('not drawn')
  expect(ask.y).toBeGreaterThanOrEqual(card.y)
  expect(ask.y + ask.height).toBeLessThanOrEqual(card.y + 48)
  expect(ask.x + ask.width).toBeLessThanOrEqual(card.x + card.width)
  expect(ask.x + ask.width).toBeGreaterThanOrEqual(card.x + card.width - 24)

  // The one tooltip says what the icon under the pointer does.
  await icon(page, 'Ask about On Disk').hover()
  await expect(page.locator('.comment-tip')).toHaveText('Ask')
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
  const ask = icon(page, 'Ask about On Disk')
  await option(page, 'On Disk').hover()
  await ask.hover()
  await expect(tip).toHaveText('Ask')
  // Slowly from the icon onto the tip, across the gap between them, and it stays.
  const [from, to] = [await ask.boundingBox(), await tip.boundingBox()]
  if (!from || !to) throw new Error('not drawn')
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 20 })
  await page.mouse.move(to.x + to.width / 2 + 3, to.y + to.height / 2 + 2, { steps: 3 })
  await page.waitForTimeout(400)
  await expect(tip).toHaveText('Ask')
  // Off it, it goes.
  await page.mouse.move(2, 2)
  await expect(tip).toHaveCount(0)

  // Escape hides it, and it stays away until the pointer has left the icon.
  await ask.hover()
  await expect(tip).toHaveText('Ask')
  await page.keyboard.press('Escape')
  await expect(tip).toHaveCount(0)
  await page.mouse.move(from.x + 8, from.y + 8, { steps: 4 })
  await page.waitForTimeout(400)
  await expect(tip).toHaveCount(0)
  await page.mouse.move(2, 2)
  await ask.hover()
  await expect(tip).toHaveText('Ask')
  await page.mouse.move(2, 2)
  await expect(tip).toHaveCount(0)

  // At once on keyboard focus, for the icon the arrows reach, until Escape or until focus leaves.
  await icon(page, 'Comment on Where Does the Cache Live?').focus()
  await page.keyboard.press('ArrowDown')
  await expect(icon(page, 'Comment on On Disk')).toBeFocused()
  await expect(tip).toHaveText('Comment')
  await page.keyboard.press('ArrowRight')
  await expect(tip).toHaveText('Ask')
  await page.keyboard.press('Escape')
  await expect(tip).toHaveCount(0)
  await expect(ask).toBeFocused()

  // The item under the pointer is taken away: the tip goes with it, the pointer still.
  await icon(page, 'Ask about In Memory').scrollIntoViewIfNeeded()
  await option(page, 'In Memory').hover()
  await icon(page, 'Ask about In Memory').hover()
  await expect(tip).toHaveText('Ask')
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
  await expect(icon(page, 'Ask about Pick two')).toHaveCount(1)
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
  await icon(page, 'Ask about On Disk').click()
  await expect(box).toBeVisible()
  await publish(svc, 'gone', 'plan', 'Gone', plan([[], ['cache']]))
  await expect(article(page).locator('.plan-section').nth(1).getByRole('radio', { name: 'On Disk', exact: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(box).toHaveCount(0)
  await expect(icon(page, 'Ask about On Disk')).toBeFocused()

  // The option is gone: its question's icon takes focus, on Send too.
  await icon(page, 'Ask about On Disk').click()
  await publish(svc, 'gone', 'plan', 'Gone', plan([[], ['cache']], question!.options.slice(1)))
  await expect(option(page, 'On Disk')).toHaveCount(0)
  await page.keyboard.type('Where did it go?')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(icon(page, 'Ask about Where Does the Cache Live?')).toBeFocused()

  // The question is gone too: the page's heading.
  await icon(page, 'Comment on Where Does the Cache Live?').click()
  await publish(svc, 'gone', 'plan', 'Gone', { sections: [{ heading: 'Step 1', body: 'Do it.' }], questions: [] })
  await expect(article(page).locator('.question')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(box).toHaveCount(0)
  await expect(article(page).getByRole('heading', { level: 1 })).toBeFocused()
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
      questions: [{ id: 'q', title, why: long, options: [{ id: 'a', name: title, summary: long, recommended: true, cost: title }, { id: 'b', name: 'B', summary: long }] }],
    },
    state: { result: { heading: title, text: long, rows: [{ name: title, outcome: 'ok' }] } },
  },
  plan: { type: 'plan', data: { summary: 'Short.', sections: [{ heading: title, body: long }, { heading: 'Short', body: long }], questions: [] } },
  decisions: { type: 'decisions', data: { asks: [{ id: 'a', name: title, kind: 'Kind', change: long, reason: long }] } },
  draft: {
    type: 'draft',
    data: { drafts: [{ id: 'a', target: title, name: title, why: long, text: long, markdown: true, url: 'https://example.com/d' }, { id: 'b', target: 'T', name: 'Short', text: long, editable: false }] },
  },
  checks: {
    type: 'checks',
    data: { summary: long },
    state: { order: ['a', 'b', 'c', 'd'], steps: { a: { name: title, state: 'pass', detail: long }, b: { name: 'B', state: 'pass' }, c: { name: 'C', state: 'pass' }, d: { name: 'D', state: 'fail', detail: `\`\`\`\n${long}\n\`\`\`` } } },
  },
}

test('nothing_lies_under_the_item_icons', async ({ page, context }) => {
  test.setTimeout(120_000)
  await context.route('https://example.com/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>Linked</title>' }))
  for (const [id, { type, data, state }] of Object.entries(CORNERS)) await publish(svc, id, type, `Page ${id}`, data, state)
  await pair(page, svc, '/pages/links')

  for (const width of [1280, 600, 375]) {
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
})

test('item_icons_skip_what_takes_no_comment', async ({ page }) => {
  const long = 'x'.repeat(201)
  await publish(svc, 'long', 'checks', 'Long', {}, {
    order: ['build', long],
    steps: { build: { name: 'Build', state: 'pass' }, [long]: { name: 'Too Long', state: 'pass' } },
  })
  await pair(page, svc, '/pages/long')
  await expect(article(page).locator('.step')).toHaveCount(2)
  await expect(article(page).locator('.comment-tools button')).toHaveCount(2)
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
  await icon(page, 'Ask about On Disk').hover()
  await expect(page.locator('.comment-tip')).toBeVisible()
  expect(await controls.count()).toBeGreaterThanOrEqual(6)
  await page.emulateMedia({ media: 'print' })
  await expect(controls).toHaveCount(0)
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
    await icon(page, 'Ask about On Disk').click()
    const asking = page.getByRole('form', { name: 'Ask about On Disk', exact: true })
    await expect(asking.getByRole('textbox', { name: 'Ask' })).toBeFocused()
    if (close === 'Cancel') await asking.getByRole('button', { name: 'Cancel', exact: true }).click()
    else await page.keyboard.press('Escape')
    await expect(asking).toHaveCount(0)
    await expect(icon(page, 'Ask about On Disk'), close).toBeFocused()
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
    expect(buttons).toHaveLength(8)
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

  // 4 px beside each side of the pair: nothing.
  const comment = await icon(page, 'Comment on On Disk').boundingBox()
  const ask = await icon(page, 'Ask about On Disk').boundingBox()
  if (!comment || !ask) throw new Error('not drawn')
  const middle = comment.y + comment.height / 2
  for (const [x, y] of [
    [comment.x - 4, middle],
    [ask.x + ask.width + 4, middle],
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

test('ask_sends_a_comment_that_wants_an_answer', async ({ page }) => {
  await publish(svc, 'ask', 'options', 'Ask', CACHE)
  await pair(page, svc, '/pages/ask')
  // From a selection.
  await select(page, option(page, 'On Disk').locator('.cons li'), 'clean-up job')
  await commentControl(page).getByRole('button', { name: 'Ask', exact: true }).click()
  let box = page.getByRole('form', { name: 'Ask about On Disk', exact: true })
  await expect(box.locator('.comment-box-verb')).toHaveText('Ask')
  await expect(box).toContainText('The agent answers here and changes nothing.')
  await expect(box.locator('.comment-box-quote')).toHaveText('clean-up job')
  await box.getByRole('textbox', { name: 'Ask', exact: true }).fill('Which job?')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(page.locator('.comment-status')).toHaveText('Question sent')
  // From an item's icon.
  await option(page, 'In Memory').hover()
  await icon(page, 'Ask about In Memory').click()
  box = page.getByRole('form', { name: 'Ask about In Memory', exact: true })
  await box.getByRole('textbox', { name: 'Ask', exact: true }).fill('How big?')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(rows(page)).toHaveCount(2)
  await expect(rows(page).locator('.tag.ask')).toHaveText(['Ask', 'Ask'])

  await expect(page.locator('.comment-index-state').first()).toHaveText('Not Delivered')
  const taken: Awaited<ReturnType<typeof take>> = []
  await expect.poll(async () => taken.push(...(await take()))).toBe(2)
  expect(taken.map(({ kind, data, anchor }) => ({ kind, data, anchor }))).toEqual([
    { kind: 'comment', data: { text: 'Which job?', ask: true }, anchor: on(DISK, 'cons', 'clean-up job', 8) },
    { kind: 'comment', data: { text: 'How big?', ask: true }, anchor: { item: { ...DISK, id: 'memory' }, quote: 'In Memory' } },
  ])
  for (const quote of ['clean-up job', 'In Memory']) {
    await rows(page).filter({ hasText: quote }).getByRole('button', { name: `Show: ${quote}`, exact: true }).click()
    await expect(pinnedCard(page)).toHaveAccessibleName(`Thread: ${quote}`)
    await expect(pinnedCard(page).locator('.tag.ask')).toHaveText('Ask')
  }
  await expect(page.locator('.option input:checked')).toHaveCount(0)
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
    if (/^(Comment on|Ask about) /.test(at)) stops.push(at)
    if (at === 'Submit Decisions') break
  }
  expect(stops).toEqual(['Comment on First Question', 'Comment on Second Question'])
  expect(await focusedName(page)).toBe('Submit Decisions')

  // The arrows reach all eight of the first question's, and stay inside it.
  await icon(page, 'Comment on First Question').focus()
  const seen = [await focusedName(page)]
  for (const key of ['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowDown', 'ArrowRight', 'ArrowDown', 'ArrowLeft']) {
    await page.keyboard.press(key)
    seen.push(await focusedName(page))
  }
  expect(seen).toEqual([
    'Comment on First Question',
    'Ask about First Question',
    'Ask about First A',
    'Comment on First A',
    'Comment on First B',
    'Ask about First B',
    'Ask about First C',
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
  expect(await focusedName(page)).toBe('Ask about First C')
  // Left there, the question is still one stop: Tab leaves it, and Shift and Tab come back to where it was.
  await page.keyboard.press('Tab')
  expect(await focusedName(page)).toBe('Comment on Second Question')
  await page.keyboard.press('Shift+Tab')
  expect(await focusedName(page)).toBe('Ask about First C')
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
  await expect(icon(page, 'Comment on First A')).toBeFocused()
  await expect.poll(async () => (await take()).map((a) => a.anchor)).toEqual([
    { item: { kind: 'option', of: 'first', id: 'a' }, quote: 'First A' },
  ])
  await expect(page.locator('.option input:checked')).toHaveCount(0)
})

test('tab_from_a_form_selection_reaches_comment', async ({ page }) => {
  await publish(svc, 'from', 'options', 'From', CACHE)
  await pair(page, svc, '/pages/from')
  await select(page, option(page, 'On Disk').locator('.cons li'), 'clean-up job')
  await expect(commentControl(page)).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(commentControl(page).getByRole('button', { name: 'Comment', exact: true })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(commentControl(page).getByRole('button', { name: 'Ask', exact: true })).toBeFocused()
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
      data: { asks: [{ id: 'volume', name: 'Delete the Old Volume', change: 'Delete the data claim.', risk: 'Saved data is lost.' }] },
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
