import { type Locator, type Page, type Route, expect, test } from '@playwright/test'
import { ulid } from 'ulid'
import {
  SESSION,
  type Service,
  cli,
  pair,
  patchState,
  publish,
  reply,
  selectInReport,
  startService,
  stopService,
  watchForScript,
} from './harness'

// Report comments drawn beside the report (add-comment-popover): highlight
// states, the comment layer's rings and markers, and what follows the text.
// Every test fails on any CSP violation, console error, page error or dialog.

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

interface Anchor {
  start: number
  end: number
  quote: string
}

interface Rect {
  left: number
  top: number
  right: number
  bottom: number
  width: number
  height: number
}

/** The report's text as anchors count it: its text nodes outside chart hosts and view parts. */
function anchorText(page: Page): Promise<string> {
  return page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, (node) =>
      node instanceof Element
        ? node.hasAttribute('data-ao-ui') || node.hasAttribute('data-ao-chart')
          ? NodeFilter.FILTER_REJECT
          : NodeFilter.FILTER_SKIP
        : NodeFilter.FILTER_ACCEPT,
    )
    let text = ''
    for (let node = walker.nextNode(); node; node = walker.nextNode()) text += node.nodeValue ?? ''
    return text
  })
}

/** The anchor of `from` (to the end of `to`, when given) in the report as drawn. */
async function anchorFor(page: Page, from: string, to?: string): Promise<Anchor> {
  const text = await anchorText(page)
  const start = text.indexOf(from)
  expect(start, `"${from}" in the report`).toBeGreaterThanOrEqual(0)
  const end = to === undefined ? start + from.length : text.indexOf(to, start) + to.length
  return { start, end, quote: text.slice(start, end) }
}

/** Posts a comment on version 1 from the paired page, as its browser would; returns its id and anchor. */
async function comment(page: Page, id: string, from: string, to?: string): Promise<{ id: string; anchor: Anchor }> {
  const anchor = await anchorFor(page, from, to)
  const out = await page.evaluate(
    async ([pageId, body]) => {
      const res = await fetch(`/api/pages/${encodeURIComponent(pageId)}/answers`, {
        method: 'POST',
        headers: { 'X-Agent-Office': '1', 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      })
      return { status: res.status, body: (await res.json()) as { id: string } }
    },
    [id, { kind: 'comment', version: 1, client_id: ulid(), data: { text: `About ${from}` }, anchor }] as const,
  )
  expect(out.status).toBeLessThan(300)
  return { id: out.body.id, anchor }
}

/** Takes every held answer for `SESSION`, as its agent would. */
async function takeAll(): Promise<void> {
  expect((await cli(svc, 'take', '--session', SESSION, '--max', '20')).code).toBe(0)
}

/**
 * Comments on the selected `quote` through the page's own controls. The
 * comment bar and form are what this group has; group 3 replaces them.
 */
async function commentFromSelection(page: Page, quote: string, text: string): Promise<void> {
  await selectInReport(page, quote)
  await page.getByRole('button', { name: 'Comment', exact: true }).click()
  const form = page.getByRole('form', { name: 'Comment on the Report' })
  await form.getByRole('textbox', { name: 'Comment' }).fill(text)
  await form.getByRole('button', { name: 'Send Comment' }).click()
  await expect(form).toHaveCount(0)
}

/** The ranges of a highlight, as text, in its order. */
function highlighted(page: Page, name = 'ao-comment'): Promise<string[]> {
  return page.evaluate((n) => [...(CSS.highlights.get(n) ?? [])].map((r) => r.toString()), name)
}

/** The marker of the comment on `quote`, by the start of its name. */
const marker = (page: Page, quote: string) => page.locator(`.comment-layer .comment-marker[aria-label^=${JSON.stringify(`Comment: ${quote},`)}]`)

/** What a marker draws: `awaiting` (clock), `unseen` (dot) or `idle`. */
const markOf = (page: Page, quote: string) => marker(page, quote).getAttribute('data-mark')

/** The client rects of the painted comment range whose text is `quote`, zero-width ones dropped. */
function rangeRects(page: Page, quote: string): Promise<Rect[]> {
  return page.evaluate((q) => {
    const range = [...(CSS.highlights.get('ao-comment') ?? [])].find((r) => r.toString() === q) as Range | undefined
    if (!range) throw new Error(`no painted range for ${q}`)
    return [...range.getClientRects()]
      .filter((r) => r.width > 0)
      .map((r) => ({ left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height }))
  }, quote)
}

/** The layer's rings for thread `id`, in client coordinates. */
function rings(page: Page, id: string): Promise<Rect[]> {
  return page.evaluate((thread) => {
    return [...document.querySelectorAll(`.comment-layer .comment-ring[data-thread="${CSS.escape(thread)}"]`)].map((el) => {
      const r = el.getBoundingClientRect()
      return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height }
    })
  }, id)
}

const intersects = (a: Rect, b: Rect) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom

/** Waits two animation frames: the layer places in one. */
const frames = (page: Page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))

/** The client rect of the first occurrence of `text` in one of the report's text nodes. */
function textRect(page: Page, text: string): Promise<Rect> {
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
      const r = range.getClientRects()[0]
      if (!r) break
      return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height }
    }
    throw new Error(`text not found: ${wanted}`)
  }, text)
}

/** Moves the pointer onto the middle of `text` in the report, in steps (a real move), and waits out the frame. */
async function hover(page: Page, text: string): Promise<void> {
  const r = await textRect(page, text)
  await page.mouse.move(r.left + r.width / 2, r.top + r.height / 2, { steps: 4 })
  await frames(page)
}

/** Whether `quote`'s marker sits at the end of its last line box: within 4 px across, level with its top. */
async function markerAtEnd(page: Page, quote: string, mark: Locator = marker(page, quote)): Promise<string> {
  const rects = await rangeRects(page, quote)
  const last = rects[rects.length - 1]
  const box = await mark.boundingBox()
  if (!last || !box) return `no ${last ? 'marker' : 'range'} box for ${quote}`
  const across = Math.abs(box.x - last.right)
  const above = last.top - box.y
  return across <= 4 && above >= 0 && above <= 10 ? 'at end' : `off by ${across.toFixed(1)} across, ${above.toFixed(1)} above`
}

const FILLER = Array.from({ length: 40 }, (_, i) => `Filler paragraph ${i + 1} keeps Answers and Messages far below.`).join('\n\n')

test('comment_highlights_show_their_states', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'states', 'report', 'States', {
    format: 'markdown',
    body: [
      'A held phrase waits here.',
      'A taken phrase waits here.',
      'A replied phrase is done.',
      'A late phrase gets its reply later.',
      'A pending phrase never leaves.',
      'A gap phrase is stored before it is read.',
      FILLER,
    ].join('\n\n'),
  })
  await pair(page, svc, '/pages/states')
  await expect(page.locator('.report-host')).toContainText('A held phrase')

  // Taken, Replied and the one replied to later are taken; then the held one is made.
  await comment(page, 'states', 'taken phrase')
  const replied = await comment(page, 'states', 'replied phrase')
  const late = await comment(page, 'states', 'late phrase')
  await takeAll()
  await reply(svc, 'states', replied.id, 'Done.')
  await comment(page, 'states', 'held phrase')
  await page.reload()
  await expect(marker(page, 'held phrase')).toHaveCount(1)

  // One kept in the outbox: its POST never reaches the service.
  await page.route('**/api/pages/states/answers', async (route: Route) => {
    const body = route.request().postDataJSON() as { data?: { text?: string } }
    if (body.data?.text === 'Never sent.') return
    await route.continue()
  })
  await commentFromSelection(page, 'pending phrase', 'Never sent.')

  // The agent answers the late one while its thread is out of view.
  await page.evaluate(() => window.scrollTo(0, 0))
  await reply(svc, 'states', late.id, 'Later.')
  await expect(page.getByRole('button', { name: "Show the agent's reply", exact: true })).toBeVisible()

  await expect.poll(() => markOf(page, 'held phrase')).toBe('awaiting')
  await expect.poll(() => markOf(page, 'taken phrase')).toBe('awaiting')
  await expect.poll(() => markOf(page, 'pending phrase')).toBe('awaiting')
  await expect.poll(() => markOf(page, 'replied phrase')).toBe('idle')
  await expect.poll(() => markOf(page, 'late phrase')).toBe('unseen')
  await expect(marker(page, 'held phrase')).toHaveAccessibleName('Comment: held phrase, Not Delivered')
  await expect(marker(page, 'taken phrase')).toHaveAccessibleName('Comment: taken phrase, Taken')
  await expect(marker(page, 'replied phrase')).toHaveAccessibleName('Comment: replied phrase, Replied')
  // Clock and dot are drawn; an idle marker draws nothing until focused or hovered.
  await expect(marker(page, 'held phrase').locator('svg')).toBeVisible()
  await expect(marker(page, 'late phrase').locator('.comment-dot')).toBeVisible()
  await expect(marker(page, 'replied phrase').locator('svg')).toBeHidden()
  await marker(page, 'replied phrase').focus()
  await expect(marker(page, 'replied phrase').locator('svg')).toBeVisible()
  expect((await highlighted(page)).sort()).toEqual(['held phrase', 'late phrase', 'pending phrase', 'replied phrase', 'taken phrase'])

  // A comment the service has stored but the page hasn't read back stays painted (D23).
  let release!: () => void
  const gate = new Promise<void>((resolve) => (release = resolve))
  let held = 0
  await page.route('**/api/pages/states', async (route: Route) => {
    held++
    await gate
    await route.continue()
  })
  const stored = page.waitForResponse((r) => r.url().endsWith('/api/pages/states/answers') && r.request().method() === 'POST')
  await commentFromSelection(page, 'gap phrase', 'Stored first.')
  expect((await stored).status()).toBeLessThan(300)
  // The outbox has let go of it, and the page hasn't read it back yet.
  await expect(page.locator('.comment-outbox')).not.toContainText('Stored first.')
  await expect.poll(() => held).toBeGreaterThan(0)
  await frames(page)
  expect(await highlighted(page)).toContain('gap phrase')
  await expect(marker(page, 'gap phrase')).toHaveAttribute('data-mark', 'awaiting')
  await marker(page, 'gap phrase').evaluate((el) => el.setAttribute('data-kept', 'yes'))
  release()
  await page.unroute('**/api/pages/states')
  // Read back: one highlight, under the stored comment, and the same marker all along.
  await expect.poll(() => page.locator('.comment-layer .comment-marker[data-kept="yes"]').getAttribute('data-thread')).not.toMatch(/^out:/)
  expect((await highlighted(page)).filter((q) => q === 'gap phrase')).toHaveLength(1)
  expect(await problems()).toEqual([])
})

test('hover_rings_and_pinned_underlines', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'rings', 'report', 'Rings', {
    format: 'markdown',
    body: 'The first phrase sits here.\n\nThe second phrase sits there.',
  })
  await pair(page, svc, '/pages/rings')
  await expect(page.locator('.report-host')).toContainText('The first phrase')
  const first = await comment(page, 'rings', 'first phrase')
  const second = await comment(page, 'rings', 'second phrase')
  await expect(marker(page, 'second phrase')).toHaveCount(1)

  // Pinned through its marker's Enter.
  await marker(page, 'second phrase').focus()
  await page.keyboard.press('Enter')
  await expect.poll(() => highlighted(page, 'ao-comment-pinned')).toEqual(['second phrase'])

  // The pointer rests on the first.
  await hover(page, 'first phrase')
  await expect.poll(async () => (await rings(page, first.id)).length).toBe(1)
  expect(await highlighted(page, 'ao-comment-pinned')).toEqual(['second phrase'])
  // The pinned one keeps its ring too.
  expect(await rings(page, second.id)).toHaveLength(1)
  // Each ring lies on its line box.
  for (const [id, quote] of [
    [first.id, 'first phrase'],
    [second.id, 'second phrase'],
  ] as const) {
    const [ring] = await rings(page, id)
    const [text] = await rangeRects(page, quote)
    if (!ring || !text) throw new Error('missing box')
    for (const side of ['left', 'top', 'right', 'bottom'] as const) expect(Math.abs(ring[side] - text[side]), `${quote} ${side}`).toBeLessThanOrEqual(1)
  }
  // The ring is 2 px of `waiting`, and the layer draws it beside the report, hidden from assistive technology.
  const ring = await page.evaluate(() => {
    const el = document.querySelector('.comment-layer .comment-ring')
    if (!el) throw new Error('no ring')
    const style = getComputedStyle(el)
    const probe = document.createElement('span')
    probe.style.color = 'var(--ao-waiting)'
    document.body.append(probe)
    const waiting = getComputedStyle(probe).color
    probe.remove()
    return { width: style.outlineWidth, style: style.outlineStyle, colour: style.outlineColor, waiting, hidden: el.getAttribute('aria-hidden') }
  })
  expect(ring).toEqual({ width: '2px', style: 'solid', colour: ring.waiting, waiting: ring.waiting, hidden: 'true' })

  // report.css underlines the pinned highlight in ink, 2 px, with no offset.
  const pinnedRule = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    for (const sheet of root?.adoptedStyleSheets ?? []) {
      for (const r of sheet.cssRules) {
        if (r instanceof CSSStyleRule && r.selectorText === '::highlight(ao-comment-pinned)') return r.cssText
      }
    }
    return ''
  })
  expect(pinnedRule).toMatch(/text-decoration: underline 2px var\(--ao-ink\)/)
  expect(pinnedRule).not.toMatch(/text-underline-offset/)

  // Enter on the pinned marker unpins it; leaving the report drops the hover ring.
  await marker(page, 'second phrase').focus()
  await page.keyboard.press('Enter')
  await expect.poll(() => highlighted(page, 'ao-comment-pinned')).toEqual([])
  await page.mouse.move(2, 2, { steps: 4 })
  await expect.poll(async () => (await rings(page, first.id)).length).toBe(0)
  expect(await problems()).toEqual([])
})

test('comment_layer_leaves_the_report_dom_alone', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'alone', 'report', 'Alone', {
    format: 'markdown',
    body: '# Heading\n\nOne *emphasised* phrase here.\n\n- A listed phrase\n- Another item\n\nA closing phrase at the end.',
  })
  await pair(page, svc, '/pages/alone')
  await expect(page.locator('.report-host')).toContainText('A closing phrase')
  const quotes = ['emphasised', 'listed phrase', 'closing phrase']
  for (const q of quotes) await comment(page, 'alone', q)
  for (const q of quotes) await expect(marker(page, q)).toHaveCount(1)
  await frames(page)
  const before = await anchorText(page)

  await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    if (!root) throw new Error('no shadow root')
    const seen: string[] = []
    ;(window as unknown as { __aoMutations: string[] }).__aoMutations = seen
    new MutationObserver((records) => {
      for (const r of records) seen.push(`${r.type} ${r.target.nodeName}`)
    }).observe(root, { subtree: true, childList: true, attributes: true, characterData: true })
  })
  // Drawing, hovering each highlight, and focusing and pinning each marker.
  for (const q of quotes) {
    await hover(page, q)
    await marker(page, q).focus()
    await page.keyboard.press('Enter')
    await frames(page)
  }
  await page.mouse.move(2, 2, { steps: 4 })
  await frames(page)

  expect(await page.evaluate(() => (window as unknown as { __aoMutations: string[] }).__aoMutations)).toEqual([])
  expect(await anchorText(page)).toBe(before)
  // Everything the layer draws is outside the shadow root.
  expect(
    await page.evaluate(() => document.querySelector('.report-host')?.shadowRoot?.querySelector('.comment-marker, .comment-ring, .comment-layer')),
  ).toBeNull()
  expect(await problems()).toEqual([])
})

const block = (spec: unknown) => `\`\`\`chart\n${JSON.stringify(spec, null, 2)}\n\`\`\``
const LINE_CHART = {
  id: 'loss',
  type: 'line',
  title: 'Training Loss',
  x: { label: 'Step' },
  y: { label: 'Loss' },
  series: [{ name: 'train', x: [0, 1, 2], y: [2, 1.5, 1] }],
}
const tsLines = (n: number) => Array.from({ length: n }, (_, i) => `const line${i + 1} = ${i + 1}`).join('\n')

test('markers_follow_the_text_on_resize', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(
    svc,
    'follow',
    'report',
    'Follow',
    {
      format: 'markdown',
      body: [
        `Some words to wrap ${'and more words '.repeat(12)}until the wrapping phrase ends this paragraph.`,
        `\`\`\`ts\n${tsLines(45)}\n\`\`\``,
        block(LINE_CHART),
        'The third phrase sits under the chart.',
        '```diff\n--- a/app.ts\n+++ b/app.ts\n@@ -1,2 +1,4 @@\n const kept = 1\n+const alpha = 2\n+const beta = 3\n const after = 4\n```',
      ].join('\n\n'),
    },
  )
  await pair(page, svc, '/pages/follow')
  await expect(page.locator('.report-host')).toContainText('const beta = 3')
  const quotes = ['wrapping phrase', 'const line5 = 5', 'third phrase', 'const beta = 3']
  for (const q of quotes) await comment(page, 'follow', q)
  const check = async (step: string) => {
    await frames(page)
    for (const q of quotes) await expect.poll(() => markerAtEnd(page, q), `${q} after ${step}`).toBe('at end')
    expect(await page.evaluate(() => window.scrollY), step).toBe(0)
  }
  // The chart's table is open, so more points make it taller.
  // Pressed through the DOM: Playwright's own click would scroll the page to the button first.
  const press = (button: Locator) => button.evaluate((el) => (el as HTMLElement).click())
  const chart = page.locator('.report-host').locator('figure', { hasText: 'Training Loss' })
  await press(chart.getByRole('button', { name: 'Show Table' }))
  await expect(chart.locator('table')).toBeVisible()
  await check('loading')

  await page.setViewportSize({ width: 760, height: 720 })
  await check('narrowing')

  const view = page.locator('.report-host').locator('[data-ao-code] .code-view')
  await press(view.getByRole('button', { name: 'Show all 45 lines' }))
  await expect(view.getByRole('button', { name: 'Show first 20 lines' })).toBeVisible()
  await check('opening the fold')

  // Split sets the added lines beside the old side without changing the report's height, so the
  // host's resize doesn't place the markers again: the click on the view's control does.
  const host = page.locator('.report-host')
  const before = await host.boundingBox()
  const betaBefore = await marker(page, 'const beta = 3').boundingBox()
  await press(host.locator('.diff-file').getByRole('button', { name: 'Split' }))
  await expect(host.locator('.diff-file.diff-split')).toHaveCount(1)
  await check('splitting the diff')
  expect((await host.boundingBox())?.height).toBe(before?.height)
  expect((await marker(page, 'const beta = 3').boundingBox())?.x).toBeGreaterThan((betaBefore?.x ?? 0) + 100)

  const chartBox = await chart.boundingBox()
  await patchState(svc, 'follow', {
    charts: { loss: { series: [{ name: 'train', x: [0, 1, 2, 3, 4, 5, 6, 7], y: [2, 1.8, 1.6, 1.4, 1.2, 1, 0.9, 0.8] }] } },
  })
  await expect(chart.locator('table tbody tr')).toHaveCount(8)
  expect((await chart.boundingBox())?.height).toBeGreaterThan(chartBox?.height ?? 0)
  await check('a chart redraw')
  expect(await problems()).toEqual([])
})

test('markers_clip_to_a_scrolled_code_view', async ({ page }) => {
  const problems = await watchForScript(page)
  const long = `const long = '${'x'.repeat(240)} middle of the line and its far end'`
  await publish(svc, 'clip', 'report', 'Clip', {
    format: 'markdown',
    body: `Before the code.\n\n\`\`\`ts\n${long}\nconst next = 2\n\`\`\`\n\nAfter the code.`,
  })
  await pair(page, svc, '/pages/clip')
  await expect(page.locator('.report-host')).toContainText('Before the code.')
  // From well inside the view to the line's end, which is scrolled out to the right.
  const xs = 'x'.repeat(200)
  const { id, anchor } = await comment(page, 'clip', xs, "far end'")
  const pre = page.locator('.report-host').locator('[data-ao-code] .code-pre')
  const viewBox = async (): Promise<Rect> => {
    const b = await pre.boundingBox()
    if (!b) throw new Error('no view box')
    return { left: b.x, top: b.y, right: b.x + b.width, bottom: b.y + b.height, width: b.width, height: b.height }
  }
  const quote = anchor.quote
  await expect.poll(() => highlighted(page)).toEqual([quote])
  const mark = page.locator(`.comment-layer .comment-marker[data-thread="${id}"]`)
  await expect(mark).toHaveCount(1)

  // At the view's start: the ring stays inside the view, and the marker is hidden.
  await hover(page, 'x'.repeat(10))
  await expect.poll(async () => (await rings(page, id)).length).toBeGreaterThan(0)
  const inside = (r: Rect, v: Rect) => r.left >= v.left - 0.5 && r.right <= v.right + 0.5 && r.top >= v.top - 0.5 && r.bottom <= v.bottom + 0.5
  const atStart = await viewBox()
  for (const r of await rings(page, id)) expect(inside(r, atStart), JSON.stringify(r)).toBe(true)
  await expect(mark).toBeHidden()

  // Scrolled to its end: the marker shows at the highlight's end.
  await pre.evaluate((el) => el.scrollTo({ left: el.scrollWidth }))
  await expect(mark).toBeVisible()
  // Its name holds the quote's first 80 characters only, so it is found by its thread.
  await expect.poll(() => markerAtEnd(page, quote, mark)).toBe('at end')
  const atEnd = await viewBox()
  for (const r of await rings(page, id)) expect(inside(r, atEnd), JSON.stringify(r)).toBe(true)
  expect(await problems()).toEqual([])
})

test('markers_stay_inside_the_layer', async ({ page }) => {
  // The layer clips, so a marker past its right edge or above its top would be cut off yet still
  // take focus (D17). Five comments ending on the word that ends a full line spread their markers
  // right, past the host's 24 px padding; an HTML report's first line is the nearest the top gets.
  const problems = await watchForScript(page)
  const words = Array.from({ length: 80 }, (_, i) => `w${i}`).join(' ')
  await publish(svc, 'edge', 'report', 'Edge', { format: 'html', body: `<div>Edge</div><p>${words}</p>` })
  await pair(page, svc, '/pages/edge')
  await expect(page.locator('.report-host')).toContainText('w79')
  // The index of the word that ends the paragraph's first line.
  const last = await page.evaluate(() => {
    const text = document.querySelector('.report-host')?.shadowRoot?.querySelector('p')?.firstChild as Text | undefined
    if (!text) throw new Error('no paragraph')
    const range = document.createRange()
    let found = 0
    let top: number | undefined
    let at = 0
    for (const [i, word] of text.data.split(' ').entries()) {
      range.setStart(text, at)
      range.setEnd(text, at + word.length)
      const r = range.getBoundingClientRect()
      top ??= r.top
      if (Math.abs(r.top - top) > 1) break
      found = i
      at += word.length + 1
    }
    return found
  })
  const run = (n: number) => Array.from({ length: n }, (_, i) => `w${last - n + 1 + i}`).join(' ')
  const quotes = ['Edge', ...[1, 2, 3, 4, 5].map(run)]
  for (const q of quotes) await comment(page, 'edge', q)
  const frame = await page.locator('.comment-layer').boundingBox()
  if (!frame) throw new Error('no layer')
  const boxes: { q: string; x: number; y: number; width: number; height: number }[] = []
  for (const q of quotes) {
    await expect(marker(page, q)).toBeVisible()
    const box = await marker(page, q).boundingBox()
    if (!box) throw new Error(`no marker for ${q}`)
    expect(box.x + box.width, q).toBeLessThanOrEqual(frame.x + frame.width + 0.5)
    expect(box.y, q).toBeGreaterThanOrEqual(frame.y - 0.5)
    boxes.push({ q, ...box })
  }
  // Kept inside, none covers another (D7): those that would pass the edge turn back to its left.
  for (const [i, a] of boxes.entries()) {
    for (const b of boxes.slice(i + 1)) {
      const apart = a.x + a.width <= b.x + 0.5 || b.x + b.width <= a.x + 0.5 || a.y + a.height <= b.y + 0.5 || b.y + b.height <= a.y + 0.5
      expect(apart, `${a.q} and ${b.q} overlap`).toBe(true)
    }
  }
  expect(await problems()).toEqual([])
})

test('ring_skips_a_chart_host', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'skip', 'report', 'Skip', {
    format: 'markdown',
    body: ['Words before the chart.', block(LINE_CHART), 'Words after the chart.'].join('\n\n'),
  })
  await pair(page, svc, '/pages/skip')
  const chart = page.locator('.report-host').locator('[data-ao-chart]')
  await expect(chart.locator('figure')).toBeVisible()
  await chart.getByRole('button', { name: 'Show Table' }).click()
  const { id, anchor } = await comment(page, 'skip', 'before the chart.', 'Words')
  // One range, from the first paragraph to the last, across the chart's host.
  await expect.poll(async () => (await highlighted(page)).length).toBe(1)
  expect(anchor.quote).toMatch(/^before the chart\.\s+Words$/)

  await hover(page, 'before the chart.')
  await expect.poll(async () => (await rings(page, id)).length).toBe(2)
  const host = await chart.boundingBox()
  if (!host) throw new Error('no chart box')
  const hostRect = { left: host.x, top: host.y, right: host.x + host.width, bottom: host.y + host.height, width: host.width, height: host.height }
  for (const r of await rings(page, id)) expect(intersects(r, hostRect), JSON.stringify(r)).toBe(false)
  expect(await problems()).toEqual([])
})
