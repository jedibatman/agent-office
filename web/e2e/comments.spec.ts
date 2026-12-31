import { type Browser, type Locator, type Page, type Route, expect, test } from '@playwright/test'
import { ulid } from 'ulid'
import {
  SESSION,
  type Service,
  cli,
  commentControl,
  finishSelection,
  pair,
  patchState,
  publish,
  reply,
  selectInReport,
  startService,
  stopService,
  watchForScript,
} from './harness'

// Report comments (add-comment-popover): the Comment control and compose
// box, highlight states, the comment layer's rings and markers, and what
// follows the text.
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
  return commentAt(page, id, 1, await anchorFor(page, from, to), `About ${from}`)
}

/** Posts a comment with `anchor` on `version` of page `id`, as its browser would. */
async function commentAt(page: Page, id: string, version: number, anchor: Anchor, text: string): Promise<{ id: string; anchor: Anchor }> {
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
  expect(out.status).toBeLessThan(300)
  return { id: out.body.id, anchor }
}

/** Takes every held answer for `SESSION`, as its agent would. */
async function takeAll(): Promise<void> {
  expect((await cli(svc, 'take', '--session', SESSION, '--max', '20')).code).toBe(0)
}

/** Comments on the selected `quote` through the page's own controls: the Comment control, then the compose box's Send. */
async function commentFromSelection(page: Page, quote: string, text: string): Promise<void> {
  await selectInReport(page, quote)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  await form.getByRole('textbox', { name: 'Comment' }).fill(text)
  await form.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(form).toHaveCount(0)
}

/** The compose box a comment is written in (D3). */
const composeBox = (page: Page) => page.getByRole('form', { name: 'Comment on the Report' })

/** The ranges of a highlight, as text, in its order. */
function highlighted(page: Page, name = 'ao-comment'): Promise<string[]> {
  return page.evaluate((n) => [...(CSS.highlights.get(n) ?? [])].map((r) => r.toString()), name)
}

/** The marker of the comment on `quote`, by the start of its name. */
const marker = (page: Page, quote: string) => page.locator(`.comment-layer .comment-marker[aria-label^=${JSON.stringify(`Comment: ${quote},`)}]`)

/** The pinned thread card: a labelled non-modal dialog (D29). */
const pinnedCard = (page: Page) => page.getByRole('dialog', { name: /^Thread: / })
/** The hover card: a preview, with no role (D29). */
const previewCard = (page: Page) => page.locator('.thread-card[data-card="preview"]')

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
  // Its thread opens; closed, it covers none of the rest.
  await expect(pinnedCard(page)).toContainText('Never sent.')
  await page.keyboard.press('Escape')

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
  // The index row says it in words too, not only with the dot.
  await expect(indexRow(page, 'late phrase').locator('.comment-index-state')).toHaveText('Replied, new reply')
  await expect(indexRow(page, 'replied phrase').locator('.comment-index-state')).toHaveText('Replied')
  await expect(marker(page, 'replied phrase').locator('svg')).toBeHidden()
  await marker(page, 'replied phrase').focus()
  await expect(marker(page, 'replied phrase').locator('svg')).toBeVisible()
  expect((await highlighted(page)).sort()).toEqual(['held phrase', 'late phrase', 'pending phrase', 'replied phrase', 'taken phrase'])

  // The focused marker opens its card over the text below: close it, so the drag starts on the text.
  await marker(page, 'replied phrase').blur()
  await expect(page.locator('.thread-card')).toHaveCount(0)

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
  await expect(page.locator('.comment-index [data-comment-thread]').filter({ hasText: 'Stored first.' })).toContainText('Not Delivered')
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

  // highlight.css, in the report's own stylesheet, underlines the pinned highlight in ink, 2 px, with no offset.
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

  // The document loads the same rules, for highlighted text outside a report's body.
  const inDocument = await page.evaluate(() => {
    const found: string[] = []
    const walk = (rules: CSSRuleList) => {
      for (const r of rules) {
        if (r instanceof CSSStyleRule) found.push(r.selectorText)
        else if (r instanceof CSSImportRule && r.styleSheet) walk(r.styleSheet.cssRules)
        else if (r instanceof CSSGroupingRule) walk(r.cssRules)
      }
    }
    for (const sheet of document.styleSheets) walk(sheet.cssRules)
    return found.filter((s) => s.startsWith('::highlight('))
  })
  expect(inDocument).toEqual(expect.arrayContaining(['::highlight(ao-comment)', '::highlight(ao-comment-pinned)']))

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
  const made = []
  for (const q of quotes) made.push(await comment(page, 'alone', q))
  // The agent replies to the last, so its card offers Reply.
  await takeAll()
  await reply(svc, 'alone', made[2]?.id ?? '', 'Noted.')
  for (const q of quotes) await expect(marker(page, q)).toHaveCount(1)
  await expect(marker(page, 'closing phrase')).toHaveAccessibleName('Comment: closing phrase, Replied')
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
  // Drawing, hovering each highlight (its card shows), and focusing and pinning each marker.
  for (const q of quotes) {
    await hover(page, q)
    await expect(previewCard(page)).toBeVisible()
    await marker(page, q).focus()
    await page.keyboard.press('Enter')
    await expect(pinnedCard(page)).toHaveAccessibleName(`Thread: ${q}`)
    await frames(page)
  }
  // A reply from the last card.
  await pinnedCard(page).getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('A reply-back.')
  await page.keyboard.press('Enter')
  await expect(pinnedCard(page).locator('.thread-card-entry').filter({ hasText: 'A reply-back.' })).toHaveCount(1)
  await page.mouse.move(2, 2, { steps: 4 })
  await frames(page)

  expect(await page.evaluate(() => (window as unknown as { __aoMutations: string[] }).__aoMutations)).toEqual([])
  expect(await anchorText(page)).toBe(before)
  // Everything the layer draws is outside the shadow root.
  expect(
    await page.evaluate(
      () => document.querySelector('.report-host')?.shadowRoot?.querySelector('.comment-marker, .comment-ring, .comment-layer, .thread-card, .comment-box'),
    ),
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
  await expect.poll(async () => (await highlighted(page)).sort()).toEqual([...quotes].sort())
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

test('rings_follow_a_late_font', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'font', 'report', 'Font', { format: 'markdown', body: 'Before. The late phrase sits here. After.' })
  await pair(page, svc, '/pages/font')
  await expect(page.locator('.report-host')).toContainText('late phrase')
  const late = await comment(page, 'font', 'late phrase')
  await marker(page, 'late phrase').focus()
  await page.keyboard.press('Enter')
  await expect.poll(async () => (await rings(page, late.id)).length).toBe(1)
  const off = async () => {
    const [ring] = await rings(page, late.id)
    const [text] = await rangeRects(page, 'late phrase')
    if (!ring || !text) throw new Error('missing box')
    return Math.max(...(['left', 'top', 'right', 'bottom'] as const).map((side) => Math.abs(ring[side] - text[side])))
  }
  expect(await off()).toBeLessThanOrEqual(1)
  // The layer places itself once more just after it mounts: let that land before the text grows.
  await frames(page)
  // A web font that loads late changes the text's size and nothing else: the host's height is held,
  // so no resize places the layer, and only `loadingdone` can.
  await page.locator('.report-host').evaluate((host) => {
    const el = host as HTMLElement
    el.style.height = getComputedStyle(el).height
    el.style.fontSize = '150%'
  })
  await frames(page)
  expect(await off(), 'not placed before loadingdone').toBeGreaterThan(4)
  await page.evaluate(() => document.fonts.dispatchEvent(new Event('loadingdone')))
  await frames(page)
  expect(await off()).toBeLessThanOrEqual(1)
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
  // A marker kept at the layer's top edge shows its whole focus ring: the layer clips no closer
  // than the ring reaches.
  await page.getByRole('heading', { level: 1 }).click()
  await tabTo(page, marker(page, 'Edge'))
  const reach = await marker(page, 'Edge').evaluate((el) => {
    const s = getComputedStyle(el)
    const layer = getComputedStyle(el.closest('.comment-layer') as Element)
    return { ring: parseFloat(s.outlineWidth) + parseFloat(s.outlineOffset), margin: parseFloat(layer.overflowClipMargin) || 0 }
  })
  expect(reach.ring).toBeGreaterThan(0)
  expect(reach.margin, JSON.stringify(reach)).toBeGreaterThanOrEqual(reach.ring)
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

// The Comment control and the compose box (group 3).

interface Taken {
  id: string
  version: number
  kind: string
  data: { text?: string }
  anchor: Anchor | null
}

/** Every held answer for `SESSION`, taken as its agent would. */
async function take(): Promise<Taken[]> {
  const out = await cli(svc, 'take', '--session', SESSION, '--max', '20')
  expect(out.code).toBe(0)
  return out.stdout
    .split('\n')
    .filter((l) => l.trim() !== '')
    .map((l) => JSON.parse(l) as Taken)
}

/** The client rects of the current selection in the report, zero-width ones dropped. */
function selectionRects(page: Page): Promise<Rect[]> {
  return page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const s = root ? document.getSelection()?.getComposedRanges({ shadowRoots: [root] })[0] : undefined
    if (!s || s.collapsed) return []
    const range = document.createRange()
    range.setStart(s.startContainer, s.startOffset)
    range.setEnd(s.endContainer, s.endOffset)
    return [...range.getClientRects()]
      .filter((r) => r.width > 0)
      .map((r) => ({ left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height }))
  })
}

/** A locator's client rect, once its opening animation is done. */
async function rectOf(loc: Locator): Promise<Rect> {
  await loc.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
  const b = await loc.boundingBox()
  if (!b) throw new Error('no box')
  return { left: b.x, top: b.y, right: b.x + b.width, bottom: b.y + b.height, width: b.width, height: b.height }
}

/** Drags the mouse from `from` to `to`, in client coordinates, in `steps` moves. */
async function drag(page: Page, from: { x: number; y: number }, to: { x: number; y: number }, steps = 8): Promise<void> {
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y, { steps })
  await page.mouse.up()
}

/** The words of the report's only paragraph, with the index of the word that ends its first line. */
function firstLineEnd(page: Page): Promise<number> {
  return page.evaluate(() => {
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
}

const SENTENCE = 'The collector drops to 10% head sampling on lab-02 only.'
const WORDS = Array.from({ length: 120 }, (_, i) => `word${i}`).join(' ')

async function openReport(page: Page, body: string): Promise<void> {
  await publish(svc, 'pick', 'report', 'Pick Report', { format: 'markdown', body })
  await pair(page, svc, '/pages/pick')
  await expect(page.locator('.report-host')).toContainText(body.split('\n')[0]!.slice(0, 20))
}

test('comment_control_waits_for_the_selection_to_finish', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  const r = await textRect(page, SENTENCE)
  const from = { x: r.left + 1, y: r.top + r.height / 2 }
  const to = { x: r.right - 1, y: r.top + r.height / 2 }
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  for (let i = 1; i <= 8; i++) {
    await page.mouse.move(from.x + ((to.x - from.x) * i) / 8, to.y)
    await frames(page)
    expect(await commentControl(page).count(), `step ${i}`).toBe(0)
  }
  expect((await page.evaluate(() => document.getSelection()?.toString() ?? '')).length).toBeGreaterThan(0)
  await page.mouse.up()
  await expect(commentControl(page)).toBeVisible()
  await expect(commentControl(page).getByRole('button', { name: 'Comment', exact: true })).toBeVisible()
  expect(await problems()).toEqual([])
})

test('comment_control_sits_at_the_selection_end', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, WORDS)
  const last = await firstLineEnd(page)
  // From three words before the first line's end to two words into the second line.
  const head = `word${last - 2}`
  const tail = `word${last + 2}`
  const a = await textRect(page, `${head} `)
  const b = await textRect(page, ` ${tail}`)
  expect(b.top, 'the phrase wraps').toBeGreaterThan(a.top + 1)
  const start = { x: a.left + 1, y: a.top + a.height / 2 }
  const end = { x: b.right - 1, y: b.top + b.height / 2 }
  for (const [name, from, to] of [
    ['forwards', start, end],
    ['backwards', end, start],
  ] as const) {
    await page.getByRole('heading', { level: 1 }).click()
    await expect(commentControl(page)).toHaveCount(0)
    await drag(page, from, to)
    await expect(commentControl(page), name).toBeVisible()
    const rects = await selectionRects(page)
    const lastBox = rects[rects.length - 1]
    if (!lastBox) throw new Error('no selection')
    expect(lastBox.top, `${name}: two lines`).toBeGreaterThan(rects[0]!.top + 1)
    const box = await rectOf(commentControl(page))
    expect(box.left - lastBox.right, `${name}: left edge just after the end`).toBeGreaterThanOrEqual(0)
    expect(box.left - lastBox.right, `${name}: left edge just after the end`).toBeLessThanOrEqual(8)
    expect(box.top, `${name}: top within the line`).toBeGreaterThanOrEqual(lastBox.top - 0.5)
    expect(box.top, `${name}: top within the line`).toBeLessThanOrEqual(lastBox.bottom)
    for (const r of rects) expect(intersects(box, r), `${name}: covers ${JSON.stringify(r)}`).toBe(false)
    await expect(commentControl(page)).toHaveAttribute('data-side', 'right')
    // One icon, with no word printed.
    const button = commentControl(page).getByRole('button')
    await expect(button).toHaveCount(1)
    await expect(button).toHaveAccessibleName('Comment')
    await expect(button).toHaveText('')
    await expect(button.locator('svg')).toHaveCount(1)
  }

  // At a line's right end in a narrower window there's no room on the right: it flips to the left
  // of the end, below the line, still covering no selected text and inside the window.
  // One icon is narrow, so the line has to end close to the window's edge: the first such width from 900 px.
  let width = 896
  let edge = 0
  for (let room = Infinity; room > 52; ) {
    width += 4
    expect(width, 'a line that ends near the edge').toBeLessThan(1000)
    await page.setViewportSize({ width, height: 720 })
    edge = await firstLineEnd(page)
    room = width - (await textRect(page, ` word${edge}`)).right
  }
  await page.getByRole('heading', { level: 1 }).click()
  const v = await textRect(page, ` word${edge - 1} `)
  const w = await textRect(page, ` word${edge}`)
  await drag(page, { x: v.left + v.width / 2, y: v.top + v.height / 2 }, { x: w.right - 2, y: w.top + w.height / 2 })
  await expect(commentControl(page)).toBeVisible()
  await expect(commentControl(page)).toHaveAttribute('data-side', 'left')
  const rects = await selectionRects(page)
  const lastBox = rects[rects.length - 1]
  if (!lastBox) throw new Error('no selection')
  const box = await rectOf(commentControl(page))
  expect(box.right).toBeLessThanOrEqual(width)
  expect(lastBox.right - box.right).toBeGreaterThanOrEqual(0)
  expect(lastBox.right - box.right).toBeLessThanOrEqual(8)
  expect(box.top).toBeGreaterThanOrEqual(lastBox.bottom - 0.5)
  for (const r of rects) expect(intersects(box, r), `flipped: covers ${JSON.stringify(r)}`).toBe(false)
  expect(await problems()).toEqual([])
})

test('comment_control_follows_a_keyboard_selection', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  // Caret browsing can't be turned on here (Chrome asks first, in a prompt Playwright's Chromium
  // doesn't show), but Chromium extends an existing selection in the page with Shift and the arrow
  // keys, which is what caret browsing gives a keyboard user: so the test starts from the
  // sentence's first character, selected by script, and extends it with real key presses.
  await page.evaluate((wanted) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const walker = root ? document.createTreeWalker(root, NodeFilter.SHOW_TEXT) : undefined
    for (let node = walker?.nextNode(); node; node = walker?.nextNode()) {
      const at = (node.nodeValue ?? '').indexOf(wanted)
      if (at >= 0) return document.getSelection()?.setBaseAndExtent(node, at, node, at + 1)
    }
    throw new Error('text not found')
  }, SENTENCE)
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  await page.keyboard.down('Shift')
  for (let i = 0; i < 12; i++) await page.keyboard.press('ArrowRight')
  await page.keyboard.up('Shift')
  expect(await page.evaluate(() => document.getSelection()?.toString())).toBe(SENTENCE.slice(0, 13))
  await expect(commentControl(page)).toBeVisible()
  const rects = await selectionRects(page)
  const lastBox = rects[rects.length - 1]
  if (!lastBox) throw new Error('no selection')
  const box = await rectOf(commentControl(page))
  expect(box.left - lastBox.right).toBeGreaterThanOrEqual(0)
  expect(box.left - lastBox.right).toBeLessThanOrEqual(8)
  expect(box.top).toBeGreaterThanOrEqual(lastBox.top - 0.5)
  expect(box.top).toBeLessThanOrEqual(lastBox.bottom)
  expect(await problems()).toEqual([])
})

test('comment_control_and_box_follow_a_resize', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, WORDS)
  const phrase = 'word60 word61'
  /** The phrase's last line box, and the control's or the box's rect. */
  const measure = async (what: Locator) => {
    const r = await textRect(page, 'word61')
    return { end: r, box: await rectOf(what) }
  }
  await selectInReport(page, phrase)
  await expect(commentControl(page)).toBeVisible()
  const wide = await measure(commentControl(page))
  expect(Math.abs(wide.box.left - wide.end.right - 4)).toBeLessThanOrEqual(1)
  // Narrower, the paragraph wraps elsewhere and the phrase moves: the control follows it.
  await page.setViewportSize({ width: 700, height: 720 })
  await frames(page)
  const narrow = await measure(commentControl(page))
  expect(narrow.end.top === wide.end.top && narrow.end.right === wide.end.right, 'the phrase moved').toBe(false)
  const after = Math.abs(narrow.box.left - narrow.end.right - 4) <= 1 && Math.abs(narrow.box.top - narrow.end.top) <= 1
  const flipped = Math.abs(narrow.end.right - narrow.box.right - 4) <= 1 && narrow.box.top >= narrow.end.bottom - 0.5
  expect(after || flipped, JSON.stringify(narrow)).toBe(true)
  // The compose box follows too, back to the wider window.
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  await expect(form).toBeVisible()
  await page.setViewportSize({ width: 1280, height: 720 })
  await frames(page)
  const back = await measure(form)
  expect(back.box.top - back.end.bottom).toBeGreaterThanOrEqual(0)
  expect(back.box.top - back.end.bottom).toBeLessThanOrEqual(12)
  expect(back.box.left).toBeLessThanOrEqual(back.end.right)
  expect(back.box.right).toBeGreaterThanOrEqual(back.end.right)
  expect(await problems()).toEqual([])
})

test('long_selection_says_the_quote_limit', async ({ page }) => {
  const problems = await watchForScript(page)
  const long = 'Long paragraph text. '.repeat(26).trim()
  expect(long.length).toBeGreaterThanOrEqual(520)
  await openReport(page, `${long}\n\nAfter.`)
  await selectInReport(page, long)
  expect((await page.evaluate(() => document.getSelection()?.toString() ?? '')).length).toBeGreaterThan(500)
  await expect(commentControl(page)).toBeVisible()
  await expect(commentControl(page)).toContainText('Comments can quote at most 500 characters.')
  await expect(page.getByRole('button', { name: 'Comment', exact: true })).toHaveCount(0)
  // The polite status says the note too (D29).
  await expect(page.locator('.comment-status')).toHaveText('Comments can quote at most 500 characters.')
  const rects = await selectionRects(page)
  const lastBox = rects[rects.length - 1]
  if (!lastBox) throw new Error('no selection')
  const box = await rectOf(commentControl(page))
  // At the selection's end: just after it, or flipped left of it and below the line.
  const after = box.left >= lastBox.right - 0.5 && box.left - lastBox.right <= 8
  const flipped = lastBox.right - box.right >= 0 && lastBox.right - box.right <= 8 && box.top >= lastBox.bottom - 0.5
  expect(after || flipped, JSON.stringify({ box, lastBox })).toBe(true)
  expect(await problems()).toEqual([])
})

test('comment_control_goes_with_the_selection', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  await selectInReport(page, SENTENCE)
  await expect(commentControl(page)).toBeVisible()
  // A click elsewhere in the page clears the selection, and the control goes.
  await page.getByRole('heading', { level: 1 }).click()
  await expect(commentControl(page)).toHaveCount(0)
  // Escape closes it, and releasing the key doesn't bring it back for the same selection.
  await selectInReport(page, SENTENCE)
  await expect(commentControl(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(commentControl(page)).toHaveCount(0)
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  expect(await page.evaluate(() => document.getSelection()?.toString())).not.toBe('')
  // A changed selection is a new one: the control is offered again.
  await selectInReport(page, 'First note.')
  await expect(commentControl(page)).toBeVisible()
  expect(await problems()).toEqual([])
})

test('selection_outside_the_report_offers_no_comment', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, 'First paragraph ends here.\n\nSecond paragraph starts here.')
  await page.getByRole('heading', { level: 1, name: 'Pick Report' }).click({ clickCount: 3 })
  expect(await page.evaluate(() => document.getSelection()?.toString())).toContain('Pick Report')
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  // The white space between two paragraphs: from the first one's end to the second one's start.
  await page.evaluate(() => {
    const ps = [...(document.querySelector('.report-host')?.shadowRoot?.querySelectorAll('p') ?? [])]
    const a = ps[0]?.firstChild as Text | undefined
    const b = ps[1]?.firstChild
    if (!a || !b) throw new Error('no paragraphs')
    document.getSelection()?.setBaseAndExtent(a, a.length, b, 0)
  })
  expect(await page.evaluate(() => document.getSelection()?.isCollapsed)).toBe(false)
  await finishSelection(page)
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('compose_box_opens_in_place_and_enter_sends', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  const status = page.locator('.comment-status')
  await expect(status).toHaveAttribute('aria-live', 'polite')
  await selectInReport(page, SENTENCE)
  await expect(status).toHaveText('Comment available')
  const quote = await page.evaluate(() => document.getSelection()?.toString() ?? '')
  expect(quote.length).toBeGreaterThan(40)
  const rects = await selectionRects(page)
  const lastBox = rects[rects.length - 1]
  if (!lastBox) throw new Error('no selection')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  await expect(form).toBeVisible()
  await expect(commentControl(page)).toHaveCount(0)
  // Under the selection's end, inside the window.
  const box = await rectOf(form)
  expect(box.top - lastBox.bottom).toBeGreaterThanOrEqual(0)
  expect(box.top - lastBox.bottom).toBeLessThanOrEqual(12)
  expect(box.left).toBeLessThanOrEqual(lastBox.right)
  expect(box.right).toBeGreaterThanOrEqual(lastBox.right)
  expect(box.right).toBeLessThanOrEqual(await page.evaluate(() => document.documentElement.clientWidth))
  // "Comment", the quote on one line (whole in its title and the box's description), the hint.
  await expect(form.locator('.comment-box-title')).toHaveText('Comment')
  const line = form.locator('.comment-box-quote')
  await expect(line).toHaveText(quote)
  await expect(line).toHaveAttribute('title', quote)
  expect(await line.evaluate((el) => getComputedStyle(el).textOverflow)).toBe('ellipsis')
  await expect(form).toHaveAccessibleDescription(quote)
  const textbox = form.getByRole('textbox', { name: 'Comment' })
  await expect(textbox).toBeFocused()
  await expect(textbox).toHaveAccessibleDescription('Enter to send, Shift with Enter for a new line')
  await expect(form).toContainText('0 / 4,000')
  await page.keyboard.type('One')
  await page.keyboard.press('Shift+Enter')
  await page.keyboard.type('two')
  await expect(form).toContainText('7 / 4,000')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await expect(status).toHaveText('Comment sent')
  await expect.poll(() => highlighted(page)).toEqual([quote])
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.kind).toBe('comment')
  expect(taken[0]?.data).toEqual({ text: 'One\ntwo' })
  expect(taken[0]?.anchor).toEqual(await anchorFor(page, quote))
  expect(await problems()).toEqual([])
})

test('compose_box_cancel_and_escape_send_nothing', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  const posts: string[] = []
  page.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/answers')) posts.push(r.url())
  })
  // Focus is on the page's Message button when Comment is pressed (pressing it moves no focus),
  // and comes back to it.
  const message = page.getByRole('button', { name: 'Message', exact: true })
  for (const close of ['Cancel', 'Escape'] as const) {
    // A press on words still selected would drag them.
    await page.getByRole('heading', { level: 1 }).click()
    await selectInReport(page, SENTENCE)
    await message.focus()
    await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
    const form = composeBox(page)
    await form.getByRole('textbox', { name: 'Comment' }).fill(`Not this (${close}).`)
    if (close === 'Cancel') await form.getByRole('button', { name: 'Cancel' }).click()
    else await page.keyboard.press('Escape')
    await expect(form, close).toHaveCount(0)
    await expect(message, close).toBeFocused()
  }
  // From the keyboard: Tab from the selection reaches Comment, and Enter presses it. The control
  // goes with the box, so Escape brings back the selection and the control, with focus on Comment,
  // rather than leaving focus on the page's body; a further Escape closes the control (D28).
  await page.getByRole('heading', { level: 1 }).click()
  await selectInReport(page, SENTENCE)
  const quote = await page.evaluate(() => document.getSelection()?.toString() ?? '')
  const verb = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  await expect(verb).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(verb).toBeFocused()
  await page.keyboard.press('Enter')
  const form = composeBox(page)
  await expect(form.getByRole('textbox', { name: 'Comment' })).toBeFocused()
  await page.keyboard.type('Not this (keyboard).')
  await page.keyboard.press('Escape')
  await expect(form).toHaveCount(0)
  await expect(verb).toBeFocused()
  expect(await page.evaluate(() => document.getSelection()?.toString())).toBe(quote)
  await page.keyboard.press('Escape')
  await expect(commentControl(page)).toHaveCount(0)
  expect(await page.evaluate(() => document.getSelection()?.toString())).toBe(quote)
  await page.waitForTimeout(300)
  expect(posts).toEqual([])
  expect(await take()).toEqual([])
  expect(await problems()).toEqual([])
})

test('keyboard_comment_leaves_the_caret_at_the_quote_end', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  await selectInReport(page, SENTENCE)
  const quote = await page.evaluate(() => document.getSelection()?.toString() ?? '')
  const verb = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  await expect(verb).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(verb).toBeFocused()
  await page.keyboard.press('Enter')
  const form = composeBox(page)
  await page.keyboard.type('Sent from the keyboard.')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await expect.poll(() => highlighted(page)).toEqual([quote])
  // Its thread is pinned, and takes no focus (rewriting-state-and-sent-threads D7).
  await expect(pinnedCard(page)).toContainText('Sent from the keyboard.')
  expect(await pinnedCard(page).evaluate((el) => el.contains(document.activeElement))).toBe(false)
  // Sent: a caret at the quote's end, so caret browsing goes on from there; no control.
  const caret = await page.evaluate(() => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const s = root ? document.getSelection()?.getComposedRanges({ shadowRoots: [root] })[0] : undefined
    if (!s) return undefined
    const before = document.createRange()
    before.setStart(s.startContainer, 0)
    before.setEnd(s.startContainer, s.startOffset)
    return { collapsed: s.collapsed, before: before.toString() }
  })
  expect(caret?.collapsed).toBe(true)
  expect(caret?.before.endsWith(quote)).toBe(true)
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  expect(await take()).toHaveLength(1)
  expect(await problems()).toEqual([])
})

test('cancel_after_a_click_brings_the_selection_back', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  const verb = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  const form = composeBox(page)
  const selected = () => page.evaluate(() => document.getSelection()?.toString() ?? '')
  const message = page.getByRole('button', { name: 'Message', exact: true })
  for (const [close, from] of [['Cancel', 'the page'], ['Escape', 'the page'], ['Cancel', 'Message'], ['Escape', 'Message']] as const) {
    const how = `${close}, from ${from}`
    await page.getByRole('heading', { level: 1 }).click()
    await selectInReport(page, SENTENCE)
    if (from === 'Message') await message.focus()
    await expect(verb).toBeVisible()
    const [quote, placed] = [await selected(), await rectOf(commentControl(page))]
    await verb.click()
    await form.getByRole('textbox', { name: 'Comment' }).fill('Not this.')
    if (close === 'Cancel') await form.getByRole('button', { name: 'Cancel' }).click()
    else await page.keyboard.press('Escape')
    await expect(form, how).toHaveCount(0)
    await expect(verb, how).toBeVisible()
    expect(await selected(), how).toBe(quote)
    expect(await rectOf(commentControl(page)), how).toEqual(placed)
    // Focus is where it was before the click, not on Comment.
    if (from === 'Message') await expect(message, how).toBeFocused()
    else await expect(verb, how).not.toBeFocused()
    // One more Escape closes the control.
    await page.keyboard.press('Escape')
    await expect(commentControl(page), how).toHaveCount(0)
  }
  // Sent: no control, and the words aren't selected again.
  await page.getByRole('heading', { level: 1 }).click()
  await selectInReport(page, SENTENCE)
  await verb.click()
  await form.getByRole('textbox', { name: 'Comment' }).fill('This one.')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await frames(page)
  await expect(commentControl(page)).toHaveCount(0)
  expect(await selected()).toBe('')
  expect(await take()).toHaveLength(1)
  expect(await problems()).toEqual([])
})

test('cancel_gives_a_text_box_its_focus_back_to_type_in', async ({ page }) => {
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  await page.getByRole('button', { name: 'Message', exact: true }).click()
  const box = page.getByRole('textbox', { name: 'Message' })
  await box.fill('Half a')
  await selectInReport(page, SENTENCE)
  // Focus in the box with the report's words selected, as a script or an extension can leave it.
  await box.evaluate((el) => {
    const s = document.getSelection()!
    const root = document.querySelector('.report-host')!.shadowRoot!
    const at = s.getComposedRanges({ shadowRoots: [root] })[0]!
    ;(el as HTMLTextAreaElement).focus()
    s.setBaseAndExtent(at.startContainer, at.startOffset, at.endContainer, at.endOffset)
  })
  await finishSelection(page)
  await expect(box).toBeFocused()
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await composeBox(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(composeBox(page)).toHaveCount(0)
  await frames(page)
  await page.keyboard.type(' message')
  await expect(box).toHaveValue('Half a message')
})

test('keyboard_comment_leaves_a_newer_selection', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  await selectInReport(page, SENTENCE)
  const verb = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  await expect(verb).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(verb).toBeFocused()
  await page.keyboard.press('Enter')
  const form = composeBox(page)
  await page.keyboard.type('A draft.')
  // A newer selection, made with the mouse while the box is open, offers its own control.
  await selectInReport(page, 'Last note.')
  const newer = await page.evaluate(() => document.getSelection()?.toString() ?? '')
  expect(newer).toContain('Last note')
  await expect(commentControl(page)).toBeVisible()
  const control = await rectOf(commentControl(page))
  // Escape, focus no longer in the box, closes the box and leaves that selection, its control and focus alone.
  await page.keyboard.press('Escape')
  await expect(form).toHaveCount(0)
  await frames(page)
  expect(await page.evaluate(() => document.getSelection()?.toString())).toBe(newer)
  await expect(commentControl(page)).toBeVisible()
  expect(await rectOf(commentControl(page))).toEqual(control)
  await expect(verb).not.toBeFocused()
  expect(await take()).toEqual([])
  expect(await problems()).toEqual([])
})

test('comment_on_a_newer_selection_keeps_the_draft_text', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'carry', 'report', 'Carry', { format: 'markdown', body: `First note. ${SENTENCE} Last note.\n\nThe replied phrase has an answer.` })
  await pair(page, svc, '/pages/carry')
  await expect(page.locator('.report-host')).toContainText('replied phrase')
  const c = await comment(page, 'carry', 'replied phrase')
  await takeAll()
  await reply(svc, 'carry', c.id, 'Answered.')
  await expect(marker(page, 'replied phrase')).toHaveAccessibleName(/^Comment: replied phrase, Replied/)

  // A draft, then a newer selection's Comment: a re-selection to widen or narrow the quote keeps
  // what was typed, with the new quote.
  await selectInReport(page, SENTENCE)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  const textbox = form.getByRole('textbox', { name: 'Comment' })
  await expect(textbox).toBeFocused()
  await page.keyboard.type('A draft.')
  await selectInReport(page, 'Last note.')
  const newer = await page.evaluate(() => document.getSelection()?.toString() ?? '')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(form.locator('.comment-box-quote')).toHaveText(newer)
  await expect(textbox).toHaveValue('A draft.')
  await expect(textbox).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.data).toEqual({ text: 'A draft.' })
  expect(taken[0]?.anchor).toEqual(await anchorFor(page, newer))

  // Under 40 rem, Comment takes the sheet from a pinned thread: a half-written reply there comes
  // back with the thread.
  await page.setViewportSize({ width: 375, height: 812 })
  await page.evaluate(() => window.scrollTo(0, 0))
  await frames(page)
  await clickText(page, 'replied phrase')
  await expect(sheet(page)).toBeVisible()
  await sheet(page).getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('Half a reply')
  await selectInReport(page, 'First note.')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(sheet(page).locator('.comment-box')).toHaveCount(1)
  await composeBox(page).getByRole('button', { name: 'Cancel', exact: true }).click()
  await expect(sheet(page)).toHaveCount(0)
  await clickText(page, 'replied phrase')
  await expect(sheet(page).getByRole('textbox', { name: 'Reply' })).toHaveValue('Half a reply')
  expect(await problems()).toEqual([])
})

test('keyboard_comment_reaches_comment_past_markers', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'order', 'report', 'Order', {
    format: 'markdown',
    body: `An alpha phrase, a beta phrase and a gamma phrase.\n\nFirst note. ${SENTENCE} Last note.`,
  })
  await pair(page, svc, '/pages/order')
  await expect(page.locator('.report-host')).toContainText('gamma phrase')
  for (const q of ['alpha phrase', 'beta phrase', 'gamma phrase']) await comment(page, 'order', q)
  await expect(page.locator('.comment-layer .comment-marker')).toHaveCount(3)
  // The first Tab from a finished selection lands on Comment, ahead of the markers (WCAG 2.4.3).
  await selectInReport(page, SENTENCE)
  const verb = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
  await expect(verb).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(verb).toBeFocused()
  // And from the compose box the next Tab stays in it.
  await page.keyboard.press('Enter')
  const form = composeBox(page)
  await expect(form.getByRole('textbox', { name: 'Comment' })).toBeFocused()
  await page.keyboard.press('Tab')
  expect(await form.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  expect(await problems()).toEqual([])
})

test('selection_from_just_after_a_highlight_finishes', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, 'The marked words end here and plenty more words follow them.')
  const c = await comment(page, 'pick', 'The marked')
  await takeAll()
  await reply(svc, 'pick', c.id, 'Answered.')
  // Replied and seen (its index row is in view): idle.
  await expect(marker(page, 'The marked')).toHaveAttribute('data-mark', 'idle')
  await page.mouse.move(5, 5)
  await frames(page)
  // From the middle of the first letter after the highlight: its idle marker sits over that
  // letter's top, drawn nothing, and must not take the press.
  const w = await textRect(page, 'words end')
  const h = await textRect(page, 'here')
  await drag(page, { x: w.left + 3, y: w.top + w.height / 2 }, { x: h.right - 1, y: h.top + h.height / 2 })
  await expect(commentControl(page)).toBeVisible()
  expect(await page.evaluate(() => document.getSelection()?.toString())).toMatch(/ords end here$/)
  await expect(pinnedCard(page)).toHaveCount(0)
  // Pinned, the marker shows, raised clear of the middle of that letter: the press still selects.
  await page.getByRole('heading', { level: 1 }).click()
  await clickText(page, 'marked')
  await expect(pinnedCard(page)).toBeVisible()
  await expect(marker(page, 'The marked')).toHaveClass(/\blit\b/)
  await drag(page, { x: w.left + 3, y: w.top + w.height / 2 }, { x: h.right - 1, y: h.top + h.height / 2 })
  await expect(commentControl(page)).toBeVisible()
  expect(await page.evaluate(() => document.getSelection()?.toString())).toMatch(/ords end here$/)
  expect(await problems()).toEqual([])
})

test('compose_box_refuses_blank_and_overlong_text', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  const posts: string[] = []
  page.on('request', (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/answers')) posts.push(r.url())
  })
  await selectInReport(page, SENTENCE)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  const textbox = form.getByRole('textbox', { name: 'Comment' })
  const send = form.getByRole('button', { name: 'Send', exact: true })
  const counter = form.locator('.counter')
  await textbox.fill('   ')
  await expect(send).toBeDisabled()
  await textbox.press('Enter')
  await expect(form).toBeVisible()
  await expect(textbox).toHaveValue('   ')
  await expect(counter).not.toHaveClass(/over/)
  await textbox.fill('x'.repeat(4_001))
  await expect(send).toBeDisabled()
  await expect(counter).toHaveClass(/over/)
  await expect(counter).toHaveText('4,001 / 4,000')
  await textbox.press('End')
  await textbox.press('Enter')
  await expect(form).toBeVisible()
  await expect(textbox).toHaveValue('x'.repeat(4_001))
  await page.waitForTimeout(300)
  expect(posts).toEqual([])
  expect(await problems()).toEqual([])
})

test('compose_box_survives_a_new_version', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  await selectInReport(page, SENTENCE)
  const quote = await page.evaluate(() => document.getSelection()?.toString() ?? '')
  const anchor = await anchorFor(page, quote)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  const textbox = form.getByRole('textbox', { name: 'Comment' })
  await page.keyboard.type('Still here')
  const before = await rectOf(form)
  // The agent publishes a version without the quote while you type.
  await publish(svc, 'pick', 'report', 'Pick Report', { format: 'markdown', body: 'Entirely new text.\n\nNothing quoted is left.' })
  await expect(page.locator('.report-host')).toContainText('Entirely new text.')
  await frames(page)
  await expect(textbox).toBeFocused()
  await expect(textbox).toHaveValue('Still here')
  expect(await rectOf(form)).toEqual(before)
  await page.keyboard.type('.')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.version).toBe(1)
  expect(taken[0]?.anchor).toEqual(anchor)
  expect(taken[0]?.data).toEqual({ text: 'Still here.' })
  expect(await problems()).toEqual([])
})

// Thread cards (group 4): hover and pinned cards, replying in them, Escape and screen readers.


/** Clicks the middle of `text` in the report, as a person would: the pointer moves there first. */
async function clickText(page: Page, text: string): Promise<void> {
  const r = await textRect(page, text)
  await page.mouse.move(r.left + r.width / 2, r.top + r.height / 2, { steps: 4 })
  await page.mouse.down()
  await page.mouse.up()
}

/** Presses Tab until `target` has focus. */
async function tabTo(page: Page, target: Locator, max = 40): Promise<void> {
  for (let i = 0; i < max; i++) {
    if (await target.evaluate((el) => el === document.activeElement)) return
    await page.keyboard.press('Tab')
  }
  throw new Error('Tab never reached the target')
}

const inside = (p: { x: number; y: number }, r: Rect) => p.x >= r.left && p.x <= r.right && p.y >= r.top && p.y <= r.bottom

/** What the comment status says, its no-break space dropped. */
const said = (page: Page) => page.locator('.comment-status').evaluate((el) => (el.textContent ?? '').trim())

test('hovering_a_highlight_shows_its_thread', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'hov', 'report', 'Hover', {
    format: 'markdown',
    body: `A first line sits here.\n\nThe hovered phrase sits in this sentence.\n\n${FILLER}`,
  })
  await pair(page, svc, '/pages/hov')
  await expect(page.locator('.report-host')).toContainText('hovered phrase')
  const c = await comment(page, 'hov', 'hovered phrase')
  await takeAll()
  await reply(svc, 'hov', c.id, 'The **agent** answer.')
  // Out of view and unread, the reply is in the marker's name (D29).
  await expect(marker(page, 'hovered phrase')).toHaveAccessibleName('Comment: hovered phrase, Replied, new reply')

  // Timed in the page, so a slow machine's round trips don't count: from the pointer's last
  // move to the card's showing, and from its first move off the card to the card's going.
  await page.evaluate(() => {
    const times: { rest?: number; gone?: number } = {}
    ;(window as unknown as { __aoCard: typeof times }).__aoCard = times
    let moved = 0
    let at = ''
    let left: number | undefined
    let shown = false
    document.addEventListener(
      'pointermove',
      (e) => {
        // The browser also sends a move when the layout shifts under a still pointer, which the app ignores.
        if (at === `${e.screenX},${e.screenY}`) return
        at = `${e.screenX},${e.screenY}`
        moved = performance.now()
        if (e.target instanceof Element && e.target.closest('.thread-card')) left = undefined
        else left ??= moved
      },
      true,
    )
    new MutationObserver(() => {
      const now = document.querySelector('.thread-card[data-card="preview"]') !== null
      if (now && !shown) times.rest ??= performance.now() - moved
      if (!now && shown && left !== undefined) times.gone = performance.now() - left
      shown = now
    }).observe(document, { subtree: true, childList: true })
  })
  const cardTimes = () => page.evaluate(() => (window as unknown as { __aoCard: { rest?: number; gone?: number } }).__aoCard)

  await hover(page, 'hovered phrase')
  const card = previewCard(page)
  await expect(card).toBeVisible()
  // Not at once: after a rest.
  expect((await cardTimes()).rest).toBeGreaterThanOrEqual(290)
  expect(await card.getAttribute('role')).toBeNull()
  await expect(card.locator('.thread-card-quote')).toHaveText('On “hovered phrase”')
  await expect(card.locator('.thread-card-entry').first()).toContainText('About hovered phrase')
  await expect(card.locator('[data-reply-id]')).toContainText('The agent answer.')
  await expect(card.locator('[data-reply-id] strong')).toHaveText('agent')
  await expect(card.locator('[data-reply-id] .thread-agent')).toHaveText('Agent')
  await expect(card.getByRole('button', { name: 'Reply', exact: true })).toBeVisible()
  await expect(card.getByRole('button', { name: 'Pin thread', exact: true })).toBeVisible()
  // The quote line comes first, the reply after the comment.
  const ys = await card.locator('.thread-card-quote, .thread-card-entry').evaluateAll((els) => els.map((el) => el.getBoundingClientRect().top))
  expect(ys).toEqual([...ys].sort((a, b) => a - b))
  const box = await rectOf(card)
  for (const r of await rangeRects(page, 'hovered phrase')) expect(intersects(r, box), JSON.stringify(r)).toBe(false)

  // It stays while the pointer is on it.
  await page.mouse.move(box.left + box.width / 2, box.top + 12, { steps: 6 })
  await page.waitForTimeout(500)
  await expect(card).toBeVisible()
  // Gone 250 ms after the pointer leaves both.
  await page.mouse.move(2, 2, { steps: 2 })
  await expect(card).toHaveCount(0)
  const { gone } = await cardTimes()
  expect(gone).toBeGreaterThanOrEqual(240)
  expect(gone).toBeLessThan(1500)
  expect(await problems()).toEqual([])
})

test('passing_pointer_opens_no_card', async ({ page }) => {
  const problems = await watchForScript(page)
  const words = Array.from({ length: 40 }, (_, i) => `word${i}`).join(' ')
  await publish(svc, 'pass', 'report', 'Pass', { format: 'markdown', body: `${words} crossed phrase ${words}` })
  await pair(page, svc, '/pages/pass')
  await expect(page.locator('.report-host')).toContainText('crossed phrase')
  await comment(page, 'pass', 'crossed phrase')
  await expect(marker(page, 'crossed phrase')).toHaveCount(1)
  await frames(page)

  // Crossing the highlight without stopping, to rest on plain text past it.
  const [r] = await rangeRects(page, 'crossed phrase')
  if (!r) throw new Error('no range')
  const y = r.top + r.height / 2
  const end = { x: r.right + 60, y }
  for (const rect of await rangeRects(page, 'crossed phrase')) expect(inside(end, rect)).toBe(false)
  await page.mouse.move(r.left - 60, y)
  await page.mouse.move(end.x, end.y, { steps: 10 })
  await page.waitForTimeout(700)
  await expect(previewCard(page)).toHaveCount(0)

  // A highlight sliding under a still pointer as the text rewraps.
  const wide = page.viewportSize()
  if (!wide) throw new Error('no viewport')
  await page.setViewportSize({ width: 760, height: wide.height })
  await frames(page)
  const [narrow] = await rangeRects(page, 'crossed phrase')
  if (!narrow) throw new Error('no range')
  const at = { x: narrow.left + narrow.width / 2, y: narrow.top + narrow.height / 2 }
  await page.setViewportSize(wide)
  await frames(page)
  for (const rect of await rangeRects(page, 'crossed phrase')) expect(inside(at, rect)).toBe(false)
  await page.mouse.move(at.x, at.y, { steps: 4 })
  await page.waitForTimeout(500)
  await expect(previewCard(page)).toHaveCount(0)
  await page.setViewportSize({ width: 760, height: wide.height })
  await page.waitForTimeout(700)
  expect((await rangeRects(page, 'crossed phrase')).some((rect) => inside(at, rect))).toBe(true)
  await expect(previewCard(page)).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('clicking_a_highlight_pins_its_card', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'click', 'report', 'Click', {
    format: 'markdown',
    body: `The clicked phrase starts this paragraph and runs on for a while.\n\n${FILLER}`,
  })
  await pair(page, svc, '/pages/click')
  await expect(page.locator('.report-host')).toContainText('clicked phrase')
  await comment(page, 'click', 'clicked phrase')
  await expect(marker(page, 'clicked phrase')).toHaveCount(1)
  await frames(page)

  await clickText(page, 'clicked phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await expect(card).toHaveAccessibleName('Thread: clicked phrase')
  // A click leaves focus where it was.
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true)
  // Docked at the column's right edge (less `md`), level with the highlight's first line.
  const host = await rectOf(page.locator('.report-host'))
  const placed = await rectOf(card)
  const [line] = await rangeRects(page, 'clicked phrase')
  if (!line) throw new Error('no range')
  expect(Math.abs(placed.right - (host.right - 12))).toBeLessThanOrEqual(2)
  expect(Math.abs(placed.top - line.top)).toBeLessThanOrEqual(2)
  // It scrolls with the page.
  await page.evaluate(() => window.scrollBy(0, 200))
  await frames(page)
  const moved = await rectOf(card)
  const [later] = await rangeRects(page, 'clicked phrase')
  if (!later) throw new Error('no range')
  expect(later.top).toBeLessThan(line.top - 100)
  expect(Math.abs(moved.top - later.top - (placed.top - line.top))).toBeLessThanOrEqual(1)

  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)
  // Back to the top, clear of the top bar.
  await page.evaluate(() => window.scrollTo(0, 0))
  await clickText(page, 'clicked phrase')
  await expect(card).toBeVisible()
  await page.waitForTimeout(1000)
  await clickText(page, 'clicked phrase')
  await expect(card).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('marker_enter_pins_and_returns_focus', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'keyed', 'report', 'Keyed', { format: 'markdown', body: 'The keyed phrase is read from the keyboard.' })
  await pair(page, svc, '/pages/keyed')
  await expect(page.locator('.report-host')).toContainText('keyed phrase')
  await comment(page, 'keyed', 'keyed phrase')
  await expect(marker(page, 'keyed phrase')).toHaveCount(1)

  await page.getByRole('heading', { level: 1 }).click()
  await tabTo(page, marker(page, 'keyed phrase'))
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)
  await expect(marker(page, 'keyed phrase')).toBeFocused()
  // Focus put back opens no hover card.
  await page.waitForTimeout(400)
  await expect(previewCard(page)).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('pinned_card_stays_through_a_reply', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'stay', 'report', 'Stay', { format: 'markdown', body: `The stay phrase waits for its reply.\n\n${FILLER}` })
  await pair(page, svc, '/pages/stay')
  await expect(page.locator('.report-host')).toContainText('stay phrase')
  const c = await comment(page, 'stay', 'stay phrase')
  await takeAll()
  await expect(marker(page, 'stay phrase')).toHaveAccessibleName('Comment: stay phrase, Taken')
  await clickText(page, 'stay phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await expect(card.locator('.thread-card-state')).toHaveText('Taken')
  await page.evaluate(() => window.scrollBy(0, 40))
  const before = await rectOf(card)
  const scroll = await page.evaluate(() => window.scrollY)

  await reply(svc, 'stay', c.id, 'Replied while pinned.')
  await expect(card.locator('[data-reply-id]')).toContainText('Replied while pinned.')
  await expect(card.getByRole('button', { name: 'Reply', exact: true })).toBeVisible()
  const after = await rectOf(card)
  expect(after.top).toBe(before.top)
  expect(after.left).toBe(before.left)
  expect(await page.evaluate(() => window.scrollY)).toBe(scroll)
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true)
  expect(await problems()).toEqual([])
})

test('reply_from_the_thread_card_reaches_the_agent', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'rb', 'report', 'Reply Back', { format: 'markdown', body: 'The answered phrase asks something.' })
  await pair(page, svc, '/pages/rb')
  await expect(page.locator('.report-host')).toContainText('answered phrase')
  const c = await comment(page, 'rb', 'answered phrase')
  await takeAll()
  await reply(svc, 'rb', c.id, 'Use the new one.')
  await expect(marker(page, 'answered phrase')).toHaveAccessibleName('Comment: answered phrase, Replied')

  // The reply-back's POST is held, so it stays in the outbox a while.
  let release!: () => void
  const gate = new Promise<void>((resolve) => (release = resolve))
  await page.route('**/api/pages/rb/answers', async (route: Route) => {
    if (route.request().method() === 'POST') await gate
    await route.continue()
  })
  await clickText(page, 'answered phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  const replyButton = card.getByRole('button', { name: 'Reply', exact: true })
  await replyButton.click()
  const box = card.getByRole('textbox', { name: 'Reply' })
  await expect(box).toBeFocused()
  await expect(box).toHaveAccessibleDescription('Enter to send, Shift with Enter for a new line')
  await expect(card.locator('.counter')).toHaveText('0 / 4,000')
  await page.keyboard.type('Thanks, done.')
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(replyButton).toBeFocused()
  await expect.poll(() => said(page)).toBe('Comment sent')

  // In the card with its state, never a time it doesn't have yet; not in the message box's outbox list.
  const back = card.locator('.thread-card-entry').filter({ hasText: 'Thanks, done.' })
  await expect(back).toHaveCount(1)
  await expect(back.locator('.thread-card-state')).toHaveText('Not Delivered')
  await expect(back).not.toContainText(/Infinity|Invalid Date|NaN/)
  await expect(page.locator('.message-outbox')).toHaveCount(0)

  const posted = page.waitForResponse((r) => r.url().endsWith('/api/pages/rb/answers') && r.request().method() === 'POST')
  release()
  expect((await posted).status()).toBeLessThan(300)
  await page.unroute('**/api/pages/rb/answers')
  const taken = await take()
  expect(taken).toHaveLength(1)
  expect(taken[0]?.kind).toBe('message')
  expect(taken[0]?.data).toEqual({ text: 'Thanks, done.', thread: c.id })
  await expect(back.locator('.thread-card-state')).toHaveText('Taken')
  await expect(back).toHaveCount(1)
  await expect(page.locator('.message-outbox')).toHaveCount(0)
  // Stored, the reply-back is not in Answers and Messages either: only its card holds it.
  const section = page.getByRole('region', { name: 'Answers and Messages' })
  await expect(section.locator('.comment-index')).toContainText('About answered phrase')
  await expect(section).not.toContainText('Thanks, done.')
  expect(await problems()).toEqual([])
})

test('thread_card_offers_reply_before_the_agent_replies', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'early', 'report', 'Early', { format: 'markdown', body: 'The waiting phrase has no reply yet.' })
  await pair(page, svc, '/pages/early')
  await expect(page.locator('.report-host')).toContainText('waiting phrase')

  // The comment's send is held back: nothing is stored to reply to.
  let release!: () => void
  const gate = new Promise<void>((resolve) => (release = resolve))
  await page.route('**/api/pages/early/answers', async (route: Route) => {
    if (route.request().method() === 'POST') await gate
    await route.continue()
  })
  await commentFromSelection(page, 'waiting phrase', 'About waiting phrase')
  await page.getByRole('heading', { level: 1 }).click()
  await clickText(page, 'waiting phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await expect(card).toContainText('About waiting phrase')
  await expect(card.locator('.thread-card-state')).toHaveText('Not Delivered')
  const replyButton = card.getByRole('button', { name: 'Reply', exact: true })
  await expect(replyButton).toHaveCount(0)

  // Let through and stored: Reply, before the agent has taken anything, beside the comment's state.
  release()
  await expect(replyButton).toBeVisible()
  await expect(card.locator('.thread-card-state')).toHaveText('Not Delivered')
  await replyButton.click()
  await expect(card.getByRole('textbox', { name: 'Reply' })).toBeFocused()
  const posted = page.waitForResponse((r) => r.url().endsWith('/api/pages/early/answers') && r.request().method() === 'POST')
  await page.keyboard.type('And one more thing.')
  await page.keyboard.press('Enter')
  await expect(replyButton).toBeFocused()
  expect((await posted).status()).toBeLessThan(300)

  const taken = await take()
  expect(taken.map((t) => t.kind)).toEqual(['comment', 'message'])
  expect(taken[0]?.data).toEqual({ text: 'About waiting phrase' })
  expect(taken[1]?.data).toEqual({ text: 'And one more thing.', thread: taken[0]?.id })
  expect(await problems()).toEqual([])
})

test('agent_reply_opens_no_thread_card', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'quiet', 'report', 'Quiet', {
    format: 'markdown',
    body: `A first phrase gets a reply.\n\nA pinned phrase stays open.\n\nA typed sentence is commented on.\n\n${FILLER}`,
  })
  await pair(page, svc, '/pages/quiet')
  await expect(page.locator('.report-host')).toContainText('typed sentence')
  const first = await comment(page, 'quiet', 'first phrase')
  await comment(page, 'quiet', 'pinned phrase')
  await takeAll()
  await expect(marker(page, 'pinned phrase')).toHaveAccessibleName('Comment: pinned phrase, Taken')

  await clickText(page, 'pinned phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await selectInReport(page, 'typed sentence')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  const textbox = form.getByRole('textbox', { name: 'Comment' })
  await expect(textbox).toBeFocused()
  await page.keyboard.type('Half a thought')
  await page.keyboard.press('ArrowLeft')
  await frames(page)
  const cardAt = await rectOf(card)
  const formAt = await rectOf(form)
  const scroll = await page.evaluate(() => window.scrollY)
  const caret = await textbox.evaluate((el) => (el as HTMLTextAreaElement).selectionStart)

  await reply(svc, 'quiet', first.id, 'An answer.')
  await expect(marker(page, 'first phrase')).toHaveAccessibleName('Comment: first phrase, Replied, new reply')
  await publish(svc, 'quiet', 'report', 'Quiet', { format: 'markdown', body: `Entirely new text now.\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('Entirely new text now.')
  await page.waitForTimeout(400)

  await expect(previewCard(page)).toHaveCount(0)
  await expect(page.locator('.thread-card')).toHaveCount(1)
  await expect(page.getByRole('dialog')).toHaveCount(1)
  expect(await rectOf(card)).toEqual(cardAt)
  expect(await rectOf(form)).toEqual(formAt)
  await expect(textbox).toBeFocused()
  await expect(textbox).toHaveValue('Half a thought')
  expect(await textbox.evaluate((el) => (el as HTMLTextAreaElement).selectionStart)).toBe(caret)
  expect(await page.evaluate(() => window.scrollY)).toBe(scroll)
  expect(await problems()).toEqual([])
})

test('double_click_or_link_in_a_highlight_pins_nothing', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.context().route('https://example.com/**', (route) => route.fulfill({ status: 200, contentType: 'text/plain', body: 'ok' }))
  await publish(svc, 'dbl', 'report', 'Double', {
    format: 'markdown',
    body: 'Some doubled words live here.\n\nSee [the linked words](https://example.com/linked) now.',
  })
  await pair(page, svc, '/pages/dbl')
  await expect(page.locator('.report-host')).toContainText('doubled words')
  await comment(page, 'dbl', 'doubled words')
  await comment(page, 'dbl', 'the linked words')
  await expect(marker(page, 'the linked words')).toHaveCount(1)
  await frames(page)

  const r = await textRect(page, 'doubled')
  await page.mouse.move(r.left + r.width / 2, r.top + r.height / 2, { steps: 4 })
  await page.mouse.dblclick(r.left + r.width / 2, r.top + r.height / 2)
  await page.waitForTimeout(300)
  expect(await page.evaluate(() => document.getSelection()?.toString())).toMatch(/^doubled\s?$/)
  await expect(pinnedCard(page)).toHaveCount(0)
  expect(await highlighted(page, 'ao-comment-pinned')).toEqual([])

  await page.evaluate(() => {
    const seen: boolean[] = []
    ;(window as unknown as { __aoPrevented: boolean[] }).__aoPrevented = seen
    window.addEventListener('click', (e) => setTimeout(() => seen.push(e.defaultPrevented)), true)
  })
  const popup = page.waitForEvent('popup')
  await clickText(page, 'linked words')
  await (await popup).close()
  await page.waitForTimeout(300)
  expect(await page.evaluate(() => (window as unknown as { __aoPrevented: boolean[] }).__aoPrevented)).toEqual([false])
  await expect(pinnedCard(page)).toHaveCount(0)
  expect(page.url()).toBe(`${svc.origin}/pages/dbl`)
  expect(await problems()).toEqual([])
})

for (const counted of [false, true])
  test(`pinned_reply_survives_clicks_on_its_highlight${counted ? ' (WebKit counts presses)' : ''}`, async ({ page }) => {
    const problems = await watchForScript(page)
    // WebKit gives a press the number of its click; Chromium gives it 0.
    if (counted) {
      await page.addInitScript(() => {
        let last = { at: 0, x: 0, y: 0, count: 0 }
        window.addEventListener(
          'pointerdown',
          (e) => {
            const again = e.timeStamp - last.at < 400 && Math.hypot(e.clientX - last.x, e.clientY - last.y) < 4
            last = { at: e.timeStamp, x: e.clientX, y: e.clientY, count: again ? last.count + 1 : 1 }
            Object.defineProperty(e, 'detail', { value: last.count })
          },
          true,
        )
      })
    }
    await publish(svc, 'keep', 'report', 'Keep', { format: 'markdown', body: `The kept words have an answer.\n\n${FILLER}` })
    await pair(page, svc, '/pages/keep')
    await expect(page.locator('.report-host')).toContainText('kept words')
    const c = await comment(page, 'keep', 'kept words')
    await takeAll()
    await reply(svc, 'keep', c.id, 'Answered.')
    await expect(marker(page, 'kept words')).toHaveAccessibleName(/^Comment: kept words, Replied/)
    await frames(page)
    await clickText(page, 'kept words')
    const card = pinnedCard(page)
    await rectOf(card)
    await card.getByRole('button', { name: 'Reply', exact: true }).click()
    const box = card.getByRole('textbox', { name: 'Reply' })
    await page.keyboard.type('Half a reply')

    // A double-click on a word in the pinned highlight: its first click closes the card, its second
    // puts the pin back, reply and all.
    const r = await textRect(page, 'kept')
    await page.mouse.move(r.left + r.width / 2, r.top + r.height / 2, { steps: 4 })
    await page.mouse.dblclick(r.left + r.width / 2, r.top + r.height / 2)
    await expect(card).toBeVisible()
    await expect(box).toHaveValue('Half a reply')
    await page.waitForTimeout(600)
    // So does a triple-click, which selects the paragraph.
    await page.mouse.click(r.left + r.width / 2, r.top + r.height / 2, { clickCount: 3 })
    await frames(page)
    await expect(card).toBeVisible()
    await expect(box).toHaveValue('Half a reply')
    await page.waitForTimeout(600)
    // A click outside closes the card, and so does one on its highlight; pinned again after each,
    // the reply is still there, and focus left alone.
    await page.getByRole('heading', { level: 1 }).click()
    await expect(card).toHaveCount(0)
    for (const again of [true, false]) {
      await clickText(page, 'kept words')
      await expect(box).toHaveValue('Half a reply')
      expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true)
      if (!again) break
      // Two clicks, not one double-click.
      await page.waitForTimeout(500)
      await clickText(page, 'kept words')
      await expect(card).toHaveCount(0)
      await page.waitForTimeout(500)
    }
    expect(await problems()).toEqual([])
  })

test('lit_marker_takes_a_click', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'litm', 'report', 'Lit Marker', { format: 'markdown', body: 'The alpha words have an answer, and more words follow.' })
  await pair(page, svc, '/pages/litm')
  await expect(page.locator('.report-host')).toContainText('alpha words')
  const c = await comment(page, 'litm', 'alpha words')
  await takeAll()
  await reply(svc, 'litm', c.id, 'Answered.')
  const m = marker(page, 'alpha words')
  await expect(m).toHaveAttribute('data-mark', 'idle')
  await frames(page)
  // The pointer on the highlight lights its marker; moving on to the marker keeps it lit, its icon
  // shown, and a click there pins the thread.
  await hover(page, 'alpha words')
  await expect(m).toHaveClass(/\blit\b/)
  const box = await m.boundingBox()
  if (!box) throw new Error('no marker box')
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 4 })
  await frames(page)
  await expect(m).toHaveClass(/\blit\b/)
  await expect(m.locator('svg')).toBeVisible()
  await page.mouse.down()
  await page.mouse.up()
  await expect(pinnedCard(page)).toHaveAccessibleName('Thread: alpha words')
  // Leaving the marker for somewhere outside the report puts it out.
  await page.mouse.move(5, 5, { steps: 4 })
  await frames(page)
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page)).toHaveCount(0)
  await expect(m).not.toHaveClass(/\blit\b/)
  expect(await problems()).toEqual([])
})

test('empty_reply_box_closes_when_another_thread_is_pinned', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'swap', 'report', 'Swap', { format: 'markdown', body: `The first thread is here.\n\nThe second thread is here.\n\n${FILLER}` })
  await pair(page, svc, '/pages/swap')
  await expect(page.locator('.report-host')).toContainText('second thread')
  const a = await comment(page, 'swap', 'first thread')
  const b = await comment(page, 'swap', 'second thread')
  await takeAll()
  await reply(svc, 'swap', a.id, 'First answer.')
  await reply(svc, 'swap', b.id, 'Second answer.')
  await expect(marker(page, 'second thread')).toHaveAccessibleName(/^Comment: second thread, Replied/)
  await frames(page)
  const card = pinnedCard(page)
  await clickText(page, 'first thread')
  await rectOf(card)
  await card.getByRole('button', { name: 'Reply', exact: true }).click()
  await expect(card.getByRole('textbox', { name: 'Reply' })).toBeFocused()
  // Another thread pinned closes the empty reply box with its card; it isn't open when A comes back.
  await clickText(page, 'second thread')
  await expect(card).toHaveAccessibleName('Thread: second thread')
  await clickText(page, 'first thread')
  await expect(card).toHaveAccessibleName('Thread: first thread')
  await expect(card.getByRole('textbox', { name: 'Reply' })).toHaveCount(0)
  await expect(card.getByRole('button', { name: 'Reply', exact: true })).toBeVisible()
  expect(await problems()).toEqual([])
})

test('comment_popovers_scroll_with_the_page', async ({ page }) => {
  const problems = await watchForScript(page)
  const before = Array.from({ length: 18 }, (_, i) => `Opening paragraph ${i + 1} pushes the text down.`).join('\n\n')
  await publish(svc, 'scroll', 'report', 'Scroll', {
    format: 'markdown',
    body: `${before}\n\nThe scrolled sentence is far down the page.\n\nThe pinned target sits here too.\n\n${FILLER}`,
  })
  await pair(page, svc, '/pages/scroll')
  await expect(page.locator('.report-host')).toContainText('pinned target')
  await comment(page, 'scroll', 'pinned target')
  await expect(marker(page, 'pinned target')).toHaveCount(1)

  /** The compose box's offset from the selection's end: its left from the end, its top from the line's bottom. */
  const boxOffset = async () => {
    const box = await rectOf(composeBox(page))
    const text = await textRect(page, 'scrolled sentence')
    return { x: box.left - text.right, y: box.top - text.bottom }
  }
  await page.evaluate(() => window.scrollTo(0, 600))
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(600)
  await selectInReport(page, 'scrolled sentence')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(composeBox(page)).toBeVisible()
  expect(await page.evaluate(() => window.scrollY)).toBe(600)
  for (const step of ['opened', 'scrolled'] as const) {
    const off = await boxOffset()
    expect(Math.abs(off.x), step).toBeLessThanOrEqual(2)
    expect(Math.abs(off.y - 4), step).toBeLessThanOrEqual(2)
    if (step === 'opened') {
      await page.evaluate(() => window.scrollBy(0, 200))
      await frames(page)
    }
  }
  await page.keyboard.press('Escape')
  await expect(composeBox(page)).toHaveCount(0)

  await page.evaluate(() => window.scrollTo(0, 600))
  await clickText(page, 'pinned target')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  for (const step of ['pinned', 'scrolled'] as const) {
    const placed = await rectOf(card)
    const [line] = await rangeRects(page, 'pinned target')
    if (!line) throw new Error('no range')
    expect(Math.abs(placed.top - line.top), step).toBeLessThanOrEqual(2)
    if (step === 'pinned') {
      await page.evaluate(() => window.scrollBy(0, 200))
      await frames(page)
    }
  }
  expect(await problems()).toEqual([])
})

test('overlapping_highlights_list_every_thread', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'overlap', 'report', 'Overlap', {
    format: 'markdown',
    body: 'The shared sentence is quoted twice. More words follow it.\n\nAnother paragraph.',
  })
  await pair(page, svc, '/pages/overlap')
  await expect(page.locator('.report-host')).toContainText('shared sentence')
  await comment(page, 'overlap', 'shared sentence is quoted twice')
  await comment(page, 'overlap', 'shared sentence is quoted twice')
  const markers = page.locator('.comment-layer .comment-marker')
  await expect(markers).toHaveCount(2)

  await hover(page, 'shared sentence')
  const card = previewCard(page)
  await expect(card).toBeVisible()
  await expect(card.locator('.thread-card-thread')).toHaveCount(2)
  await expect(card.getByRole('button', { name: 'Pin thread', exact: true })).toHaveCount(2)
  await frames(page)
  const [a, b] = await markers.evaluateAll((els) =>
    els.map((el) => {
      const r = el.getBoundingClientRect()
      return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height }
    }),
  )
  if (!a || !b) throw new Error('no markers')
  expect(intersects(a, b)).toBe(false)

  // A click where a longer comment overlaps pins the shortest quote.
  await comment(page, 'overlap', 'The shared sentence is quoted twice. More words')
  await expect(markers).toHaveCount(3)
  await frames(page)
  await clickText(page, 'shared sentence')
  await expect(pinnedCard(page)).toHaveAccessibleName('Thread: shared sentence is quoted twice')
  expect(await highlighted(page, 'ao-comment-pinned')).toEqual(['shared sentence is quoted twice'])
  expect(await problems()).toEqual([])
})

test('escape_closes_one_surface_at_a_time', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'esc', 'report', 'Escape', {
    format: 'markdown',
    body: 'The replied phrase is here.\n\nA hovered phrase waits.\n\nA fresh sentence to comment on.\n\nA later sentence to select last.',
  })
  await pair(page, svc, '/pages/esc')
  await expect(page.locator('.report-host')).toContainText('replied phrase')
  const c = await comment(page, 'esc', 'replied phrase')
  await comment(page, 'esc', 'hovered phrase')
  await takeAll()
  await reply(svc, 'esc', c.id, 'Answered.')
  await expect(marker(page, 'replied phrase')).toHaveAccessibleName('Comment: replied phrase, Replied')

  // A pinned card with its reply box open.
  await clickText(page, 'replied phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  // Its opening animation done first: a click mid-animation has Playwright scroll the page.
  await rectOf(card)
  await card.getByRole('button', { name: 'Reply', exact: true }).click()
  const box = card.getByRole('textbox', { name: 'Reply' })
  await expect(box).toBeFocused()
  await page.keyboard.type('Not this.')
  // A compose box.
  await selectInReport(page, 'fresh sentence')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  await expect(form).toBeVisible()
  await page.keyboard.type('Nor this.')
  // A newer selection with its Comment control.
  await selectInReport(page, 'later sentence')
  await expect(commentControl(page)).toBeVisible()
  // A hover card.
  await hover(page, 'hovered phrase')
  await expect(previewCard(page)).toBeVisible()
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true)

  // One per press: the hover card, the compose box, the reply box, the pinned card, the control.
  await page.keyboard.press('Escape')
  await expect(previewCard(page)).toHaveCount(0)
  await expect(form).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(form).toHaveCount(0)
  await expect(box).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(box).toHaveCount(0)
  await expect(card).toBeVisible()
  await expect(commentControl(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)
  await expect(commentControl(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(commentControl(page)).toHaveCount(0)
  await page.waitForTimeout(300)
  expect(await take()).toEqual([])
  expect(await problems()).toEqual([])
})

test('escape_in_a_hover_card_returns_to_its_marker', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'escm', 'report', 'Escape Marker', { format: 'markdown', body: 'The marked phrase has a card.' })
  await pair(page, svc, '/pages/escm')
  await expect(page.locator('.report-host')).toContainText('marked phrase')
  await comment(page, 'escm', 'marked phrase')
  await expect(marker(page, 'marked phrase')).toHaveCount(1)
  await hover(page, 'marked phrase')
  const preview = previewCard(page)
  await expect(preview).toBeVisible()
  await preview.getByRole('button', { name: 'Pin thread', exact: true }).focus()
  await page.keyboard.press('Escape')
  await expect(preview).toHaveCount(0)
  await expect(marker(page, 'marked phrase')).toBeFocused()
  expect(await problems()).toEqual([])
})

test('hover_card_pin_and_reply_pin_the_thread', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'hpin', 'report', 'Hover Pin', {
    format: 'markdown',
    body: 'The pinned phrase is first.\n\nThe replied phrase is second.',
  })
  await pair(page, svc, '/pages/hpin')
  await expect(page.locator('.report-host')).toContainText('replied phrase')
  await comment(page, 'hpin', 'pinned phrase')
  const replied = await comment(page, 'hpin', 'replied phrase')
  await takeAll()
  await reply(svc, 'hpin', replied.id, 'Answered.')
  await expect(marker(page, 'replied phrase')).toHaveAccessibleName('Comment: replied phrase, Replied')

  // "Pin thread" in a hover card pins that thread; the hover card goes.
  await hover(page, 'pinned phrase')
  const preview = previewCard(page)
  await expect(preview).toBeVisible()
  await preview.getByRole('button', { name: 'Pin thread', exact: true }).click()
  const card = pinnedCard(page)
  await expect(card).toHaveAccessibleName('Thread: pinned phrase')
  await expect(preview).toHaveCount(0)
  expect(await highlighted(page, 'ao-comment-pinned')).toEqual(['pinned phrase'])

  // Reply in a hover card pins its thread and opens the reply box there.
  await hover(page, 'replied phrase')
  await expect(preview).toBeVisible()
  await preview.getByRole('button', { name: 'Reply', exact: true }).click()
  await expect(card).toHaveAccessibleName('Thread: replied phrase')
  await expect(preview).toHaveCount(0)
  await expect(card.getByRole('textbox', { name: 'Reply' })).toBeFocused()
  expect(await problems()).toEqual([])
})

test('refused_card_reply_can_be_dismissed', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'refuse', 'report', 'Refuse', { format: 'markdown', body: 'The refused phrase gets a reply.' })
  await pair(page, svc, '/pages/refuse')
  await expect(page.locator('.report-host')).toContainText('refused phrase')
  const c = await comment(page, 'refuse', 'refused phrase')
  await takeAll()
  await reply(svc, 'refuse', c.id, 'Answered.')
  await expect(marker(page, 'refused phrase')).toHaveAccessibleName('Comment: refused phrase, Replied')

  await page.route('**/api/pages/refuse/answers', (route) =>
    route.request().method() === 'POST'
      ? route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' })
      : route.continue(),
  )
  await clickText(page, 'refused phrase')
  const card = pinnedCard(page)
  await card.getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('Refused reply.')
  await page.keyboard.press('Enter')
  const back = card.locator('.thread-card-entry').filter({ hasText: 'Refused reply.' })
  await expect(back.locator('.thread-card-state')).toHaveText('Not Sent (version_gone)')
  await expect(page.locator('.message-outbox')).toHaveCount(0)
  // The refusal was the reply-back's: the stored comment keeps its highlight, its underline and its
  // marker, and its index row stays with the report's comments, with no note.
  await frames(page)
  expect(await highlighted(page)).toEqual(['refused phrase'])
  expect(await highlighted(page, 'ao-comment-pinned')).toEqual(['refused phrase'])
  await expect(marker(page, 'refused phrase')).toHaveCount(1)
  await expect(indexRow(page, 'refused phrase').locator('.comment-index-note')).toHaveCount(0)
  await back.getByRole('button', { name: 'Dismiss', exact: true }).click()
  await expect(back).toHaveCount(0)
  await expect(card).toBeVisible()
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  expect(await highlighted(page)).toEqual(['refused phrase'])
  // The browser logs the refused request; nothing else is wrong.
  expect((await problems()).filter((p) => !p.includes('409'))).toEqual([])
})

test('hover_card_above_its_highlight_grows_upward', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'low', 'report', 'Low', { format: 'markdown', body: `${FILLER}\n\nThe low phrase sits near the bottom.\n\n${FILLER}` })
  await pair(page, svc, '/pages/low')
  await expect(page.locator('.report-host')).toContainText('low phrase')
  const c = await comment(page, 'low', 'low phrase')
  await takeAll()
  await expect(marker(page, 'low phrase')).toHaveAccessibleName('Comment: low phrase, Taken')
  // The highlight near the window's bottom, so the card goes above it.
  const at = await textRect(page, 'low phrase')
  await page.evaluate((dy) => window.scrollBy(0, dy), at.top - (720 - 80))
  await frames(page)
  await hover(page, 'low phrase')
  const card = previewCard(page)
  await expect(card).toBeVisible()
  const before = await rectOf(card)
  const [line] = await rangeRects(page, 'low phrase')
  if (!line) throw new Error('no range')
  expect(before.bottom).toBeLessThanOrEqual(line.top)

  // A long reply lands while it shows: it grows upward, never over the highlight.
  const long = Array.from({ length: 12 }, (_, i) => `Line ${i + 1} of a long reply that wraps in the card.`).join('\n\n')
  await reply(svc, 'low', c.id, long)
  await expect(card.locator('[data-reply-id]')).toContainText('Line 12')
  const after = await rectOf(card)
  expect(after.height).toBeGreaterThan(before.height)
  expect(Math.abs(after.bottom - before.bottom)).toBeLessThanOrEqual(1)
  for (const r of await rangeRects(page, 'low phrase')) expect(intersects(r, after), JSON.stringify({ r, after })).toBe(false)
  expect(await problems()).toEqual([])
})

test('escape_leaves_other_dialogs_alone', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'other', 'report', 'Other', { format: 'markdown', body: 'The kept phrase stays pinned.' })
  await pair(page, svc, '/pages/other')
  await expect(page.locator('.report-host')).toContainText('kept phrase')
  await comment(page, 'other', 'kept phrase')
  await expect(marker(page, 'kept phrase')).toHaveCount(1)
  await frames(page)
  await clickText(page, 'kept phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()

  // From the keyboard: a click there, outside the card, would close it.
  await page.locator('.page-head').getByRole('button', { name: 'Delete', exact: true }).press('Enter')
  const confirm = page.getByRole('alertdialog', { name: 'Delete this page?' })
  await expect(confirm).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(confirm).toHaveCount(0)
  await expect(card).toBeVisible()

  // Focus in a popover that leaves Escape to the page, as a page card's button would: the pinned
  // card still stays, so the popover can close itself.
  await page.evaluate(() => {
    const pop = document.createElement('div')
    pop.className = 'test-popover'
    pop.setAttribute('popover', 'manual')
    const button = document.createElement('button')
    button.type = 'button'
    button.textContent = 'Inside'
    pop.append(button)
    document.body.append(pop)
    pop.showPopover()
    button.focus()
  })
  await expect(page.getByRole('button', { name: 'Inside', exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await frames(page)
  await expect(card).toBeVisible()
  expect(await problems()).toEqual([])
})

test('comment_surfaces_tell_screen_readers', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  await selectInReport(page, SENTENCE)
  const quote = await page.evaluate(() => document.getSelection()?.toString() ?? '')
  await expect(commentControl(page)).toBeVisible()
  await expect.poll(() => said(page)).toBe('Comment available')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await page.keyboard.type('Read this.')
  await page.keyboard.press('Enter')
  await expect.poll(() => said(page)).toBe('Comment sent')

  // A focused marker shows its thread as a preview the marker names, with no dialog role.
  const m = marker(page, quote)
  await expect(m).toHaveCount(1)
  await page.getByRole('heading', { level: 1 }).click()
  await tabTo(page, m)
  const preview = previewCard(page)
  await expect(preview).toBeVisible()
  expect(await preview.getAttribute('role')).toBeNull()
  const previewId = await preview.getAttribute('id')
  expect(previewId).toBeTruthy()
  await expect(m).toHaveAttribute('aria-describedby', previewId ?? '')
  await expect(m).toHaveAttribute('aria-expanded', 'false')

  // Pinned, it is a dialog the marker controls.
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  const cardId = await card.getAttribute('id')
  expect(cardId).toBeTruthy()
  await expect(m).toHaveAttribute('aria-expanded', 'true')
  await expect(m).toHaveAttribute('aria-controls', cardId ?? '')
  // Nothing was said for focusing or pinning.
  expect(await said(page)).toBe('Comment sent')
  expect(await problems()).toEqual([])
})

// The Comments index and the reply pill (group 5).

/** Answers and Messages. */
const answersSection = (page: Page) => page.getByRole('region', { name: 'Answers and Messages' })
/** The index row of the comment whose text or quote holds `text`. */
const indexRow = (page: Page, text: string) => page.locator('.comment-index [data-comment-thread]').filter({ hasText: text })
const pill = (page: Page) => page.locator('.reply-pill')
const pillShow = (page: Page) => page.getByRole('button', { name: "Show the agent's reply", exact: true })

/** Whether any part of the painted range for `quote` is in the window. */
async function rangeInView(page: Page, quote: string): Promise<boolean> {
  const rects = await rangeRects(page, quote)
  const height = await page.evaluate(() => window.innerHeight)
  return rects.length > 0 && rects.every((r) => r.top >= 0 && r.bottom <= height)
}

/** Records, from now on, whether the pill ever showed. */
async function watchPill(page: Page): Promise<() => Promise<boolean>> {
  await page.evaluate(() => {
    const w = window as unknown as { __aoPill: boolean }
    w.__aoPill = false
    new MutationObserver(() => {
      if (document.querySelector('.reply-pill')) w.__aoPill = true
    }).observe(document.body, { childList: true, subtree: true })
  })
  return () => page.evaluate(() => (window as unknown as { __aoPill: boolean }).__aoPill)
}

test('comments_index_lists_every_comment', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'idx', 'report', 'Index', { format: 'markdown', body: 'An old phrase lives in the first version only.' })
  await pair(page, svc, '/pages/idx')
  await expect(page.locator('.report-host')).toContainText('old phrase')
  await comment(page, 'idx', 'old phrase')
  await publish(svc, 'idx', 'report', 'Index', { format: 'markdown', body: 'A replied phrase is here.\n\nA taken phrase is here.' })
  await expect(page.locator('.report-host')).toContainText('taken phrase')
  const replied = await commentAt(page, 'idx', 2, await anchorFor(page, 'replied phrase'), 'About replied phrase')
  await commentAt(page, 'idx', 2, await anchorFor(page, 'taken phrase'), 'About taken phrase')
  await takeAll()
  await reply(svc, 'idx', replied.id, 'Done.')
  await page.getByRole('textbox', { name: 'Message', exact: true }).fill('A plain message.')
  await page.getByRole('button', { name: 'Send Message', exact: true }).click()

  const section = answersSection(page)
  await expect(section.getByRole('heading', { name: 'Comments (3)', exact: true })).toBeVisible()
  const rows = page.locator('.comment-index [data-comment-thread]')
  await expect(rows).toHaveCount(3)
  // Report order, then the older version.
  await expect(rows.nth(0)).toContainText('replied phrase')
  await expect(rows.nth(0)).toContainText('About replied phrase')
  await expect(rows.nth(0).locator('.comment-index-state')).toHaveText('Replied')
  await expect(rows.nth(1)).toContainText('taken phrase')
  await expect(rows.nth(1).locator('.comment-index-state')).toHaveText('Taken')
  await expect(rows.nth(2)).toContainText('old phrase')
  await expect(rows.nth(2).locator('.comment-index-state')).toHaveText('Taken')
  await expect(rows.nth(2).locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')
  for (let i = 0; i < 3; i++) await expect(rows.nth(i).getByRole('button', { name: /^Show: / })).toBeVisible()

  // Under Messages, the message alone: no comment, and no agent reply to one.
  await expect(section.getByRole('heading', { name: 'Messages', exact: true })).toBeVisible()
  const messages = section.locator('.answer-rows > li')
  await expect(messages).toHaveCount(1)
  await expect(messages).toContainText('A plain message.')
  await expect(section.locator('.answer-rows')).not.toContainText('About')
  await expect(section.locator('.answer-rows [data-reply-id]')).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('index_show_pins_the_thread_at_its_highlight', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'ishow', 'report', 'Index Show', { format: 'markdown', body: `The shown phrase opens the report.\n\n${FILLER}` })
  await pair(page, svc, '/pages/ishow')
  await expect(page.locator('.report-host')).toContainText('shown phrase')
  await comment(page, 'ishow', 'shown phrase')
  const row = indexRow(page, 'shown phrase')
  await expect(row).toHaveCount(1)
  await row.scrollIntoViewIfNeeded()
  expect(await rangeInView(page, 'shown phrase')).toBe(false)

  await row.getByRole('button', { name: 'Show: shown phrase', exact: true }).click()
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await expect(card).toHaveAccessibleName('Thread: shown phrase')
  expect(await rangeInView(page, 'shown phrase')).toBe(true)
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  // Pinned at its highlight: docked at the column's right edge, level with the first line.
  const host = await rectOf(page.locator('.report-host'))
  const placed = await rectOf(card)
  const [line] = await rangeRects(page, 'shown phrase')
  if (!line) throw new Error('no range')
  expect(Math.abs(placed.right - (host.right - 12))).toBeLessThanOrEqual(2)
  expect(Math.abs(placed.top - line.top)).toBeLessThanOrEqual(2)
  expect(await problems()).toEqual([])
})

test('show_scrolls_sideways_to_the_words', async ({ page }) => {
  // The words are past the right edge of a long line of code, and of a wide table.
  const cells = Array.from({ length: 14 }, (_, i) => `ConfigurationSetting${i}`)
  const body = ['```ts', `const long = '${'x'.repeat(260)}' // far words`, `const pair = '${'x'.repeat(260)}'.concat(alpha, 42, beta)`, '```', '', `| ${cells.join(' | ')} |`, `|${'---|'.repeat(14)}`, `| ${cells.map((_, i) => `cell ${i}`).join(' | ')} |`].join('\n')
  await publish(svc, 'wide', 'report', 'Wide Report', { format: 'markdown', body })
  await pair(page, svc, '/pages/wide')
  await expect(page.locator('.report-host')).toContainText('far words')
  for (const words of ['far words', 'cell 13', 'concat(alpha, 42, beta)']) {
    await comment(page, 'wide', words)
    // The last is several coloured pieces: only the first shows, at the code's right edge.
    if (words.startsWith('concat')) {
      await expect.poll(() => highlighted(page)).toContain(words)
      await page.evaluate((text) => {
        const range = [...CSS.highlights.get('ao-comment')!].find((r) => r.toString() === text) as Range
        const pre = range.startContainer.parentElement!.closest('pre')!
        pre.scrollLeft += range.getBoundingClientRect().left - pre.getBoundingClientRect().right + 60
      }, words)
    }
    const row = page.locator('.comment-index [data-comment-thread]').filter({ hasText: `About ${words}` })
    await row.getByRole('button', { name: /^Show/ }).click()
    await expect(pinnedCard(page)).toBeVisible()
    const seen = await page.evaluate((text) => {
      const range = [...CSS.highlights.get('ao-comment')!].find((r) => r.toString() === text) as Range
      const r = range.getBoundingClientRect()
      for (let el = range.startContainer.parentElement; el; el = el.parentElement) {
        const box = el.getBoundingClientRect()
        if (el.scrollWidth > el.clientWidth && getComputedStyle(el).overflowX !== 'visible' && (r.left < box.left || r.right > box.right)) return false
      }
      return r.width > 0
    }, words)
    expect(seen, words).toBe(true)
    await page.keyboard.press('Escape')
  }
  expect(await page.evaluate(() => window.scrollX)).toBe(0)
})

test('refused_comment_shows_in_the_index_until_dismissed', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  let refuse!: () => void
  const gate = new Promise<void>((resolve) => (refuse = resolve))
  await page.route('**/api/pages/pick/answers', async (route) => {
    await gate
    await route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' })
  })
  await commentFromSelection(page, 'First note.', 'Refused one')
  // Listed the whole way: on its way first, then refused.
  const row = indexRow(page, 'Refused one')
  await expect(row.locator('.comment-index-state')).toHaveText('Not Delivered')
  refuse()
  await expect(row.locator('.comment-index-state')).toHaveText('Not Sent (version_gone)')
  await expect(answersSection(page).getByRole('heading', { name: 'Comments (1)', exact: true })).toBeVisible()
  // Refused, it is not painted.
  await frames(page)
  expect(await highlighted(page)).toEqual([])
  await expect(page.locator('.comment-layer .comment-marker')).toHaveCount(0)
  // Named for its comment, as Show is.
  await row.getByRole('button', { name: 'Dismiss: First note.', exact: true }).click()
  await expect(row).toHaveCount(0)
  await expect(page.locator('.comment-index')).toHaveCount(0)
  await expect(page.locator('.comment-outbox')).toHaveCount(0)
  expect((await problems()).filter((p) => !p.includes('409'))).toEqual([])
})

test('index_rows_gone_from_the_page_are_not_watched', async ({ page }) => {
  const problems = await watchForScript(page)
  // Every element the page's observers watch, less those they stop watching.
  await page.addInitScript(() => {
    const watched = new Set<Element>()
    ;(window as unknown as { __aoWatched: typeof watched }).__aoWatched = watched
    const { observe, unobserve, disconnect } = IntersectionObserver.prototype
    IntersectionObserver.prototype.observe = function (this: IntersectionObserver, el: Element) {
      watched.add(el)
      observe.call(this, el)
    }
    IntersectionObserver.prototype.unobserve = function (this: IntersectionObserver, el: Element) {
      watched.delete(el)
      unobserve.call(this, el)
    }
    IntersectionObserver.prototype.disconnect = function (this: IntersectionObserver) {
      watched.clear()
      disconnect.call(this)
    }
  })
  const detached = () =>
    page.evaluate(() => [...(window as unknown as { __aoWatched: Set<Element> }).__aoWatched].filter((el) => !el.isConnected && el.matches('[data-comment-thread], [data-reply-id]')).length)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  // A comment's row is keyed by its outbox id until the page lists it, then by its stored id: the
  // first row goes from the page, and the observer lets it go.
  await commentFromSelection(page, 'First note.', 'Watched once.')
  await expect.poll(() => indexRow(page, 'Watched once.').getAttribute('data-comment-thread')).not.toMatch(/^out:/)
  await frames(page)
  expect(await detached()).toBe(0)
  expect(await problems()).toEqual([])
})

test('comments_index_follows_the_report_then_older_versions', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'order', 'report', 'Order', { format: 'markdown', body: 'Alpha words of version one.' })
  await publish(svc, 'order', 'report', 'Order', { format: 'markdown', body: 'Beta words of version two.' })
  await publish(svc, 'order', 'report', 'Order', { format: 'markdown', body: 'The first paragraph opens.\n\nThe last paragraph closes.' })
  await pair(page, svc, '/pages/order')
  await expect(page.locator('.report-host')).toContainText('last paragraph')
  const quote = (q: string): Anchor => ({ start: 0, end: q.length, quote: q })
  await commentAt(page, 'order', 3, await anchorFor(page, 'last paragraph'), 'On the last')
  await commentAt(page, 'order', 1, quote('Alpha words'), 'On version one')
  await commentAt(page, 'order', 3, await anchorFor(page, 'first paragraph'), 'On the first')
  await commentAt(page, 'order', 2, quote('Beta words'), 'On version two')

  const rows = page.locator('.comment-index [data-comment-thread]')
  await expect(rows).toHaveCount(4)
  await expect(rows.locator('.comment-index-text')).toHaveText(['On the first', 'On the last', 'On version two', 'On version one'])
  await expect(rows.nth(2).locator('.comment-index-note')).toHaveText('Made on version 2 · Outdated')
  await expect(rows.nth(3).locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')
  expect(await problems()).toEqual([])
})

test('older_version_comment_is_listed_not_highlighted', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'older', 'report', 'Older', { format: 'markdown', body: `The vanishing phrase is here.\n\n${FILLER}` })
  await pair(page, svc, '/pages/older')
  await expect(page.locator('.report-host')).toContainText('vanishing phrase')
  const c = await comment(page, 'older', 'vanishing phrase')
  await takeAll()
  await reply(svc, 'older', c.id, 'Seen it.')
  await expect(marker(page, 'vanishing phrase')).toHaveCount(1)
  await publish(svc, 'older', 'report', 'Older', { format: 'markdown', body: `Something else entirely.\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('Something else entirely.')

  const row = indexRow(page, 'vanishing phrase')
  await expect(row.locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')
  await expect(page.locator('.comment-layer .comment-marker')).toHaveCount(0)
  expect(await highlighted(page)).toEqual([])

  await row.scrollIntoViewIfNeeded()
  await row.getByRole('button', { name: /^Show: / }).click()
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await expect(card).toContainText('About vanishing phrase')
  await expect(card.locator('[data-reply-id]')).toContainText('Seen it.')
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  // Beside its row: level with it, docked at the column's right edge.
  const host = await rectOf(page.locator('.report-host'))
  const placed = await rectOf(card)
  const at = await rectOf(row)
  expect(Math.abs(placed.top - at.top)).toBeLessThanOrEqual(2)
  expect(Math.abs(placed.right - (host.right - 12))).toBeLessThanOrEqual(2)
  expect(await problems()).toEqual([])
})

test('comment_reply_out_of_view_raises_the_pill', async ({ page }) => {
  const problems = await watchForScript(page)
  // Every element the page asks an IntersectionObserver to watch, and whether it was a reply row
  // inside a thread card when it was asked: a card's copy is never the reply's place (D22).
  await page.addInitScript(() => {
    const seen: { el: Element; inCard: boolean }[] = []
    ;(window as unknown as { __aoObserved: typeof seen }).__aoObserved = seen
    const observe = IntersectionObserver.prototype.observe
    IntersectionObserver.prototype.observe = function (this: IntersectionObserver, el: Element) {
      seen.push({ el, inCard: el.matches('.thread-card [data-reply-id]') })
      observe.call(this, el)
    }
  })
  const cardRowsObserved = () =>
    page.evaluate(() =>
      (window as unknown as { __aoObserved: { el: Element; inCard: boolean }[] }).__aoObserved.filter(
        (o) => o.inCard || o.el.matches('.thread-card [data-reply-id]'),
      ).length,
    )
  await publish(svc, 'cpill', 'report', 'Comment Pill', {
    format: 'markdown',
    body: `The first phrase waits.\n\nThe second phrase is pinned.\n\nThe third phrase comes last.\n\n${FILLER}`,
  })
  await pair(page, svc, '/pages/cpill')
  await expect(page.locator('.report-host')).toContainText('third phrase')
  const first = await comment(page, 'cpill', 'first phrase')
  const second = await comment(page, 'cpill', 'second phrase')
  const third = await comment(page, 'cpill', 'third phrase')
  await takeAll()
  await expect(page.locator('.comment-index [data-comment-thread]')).toHaveCount(3)

  // The second comment's card pinned, then scrolled away with the index: neither is on screen.
  await clickText(page, 'second phrase')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  await page.evaluate(() => window.scrollTo(0, 900))
  await frames(page)
  await expect(card).not.toBeInViewport()
  await expect(page.locator('.comment-index')).not.toBeInViewport()
  await page.getByRole('textbox', { name: 'Message', exact: true }).evaluate((el) => el.focus({ preventScroll: true }))
  const focused = () => page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? '')
  const before = await focused()
  expect(before).toBe('Message')
  const scroll = await page.evaluate(() => window.scrollY)

  // A reply to the first, out of view: the pill.
  await reply(svc, 'cpill', first.id, 'First answer.')
  await expect(pill(page)).toContainText('The agent replied')
  // A reply in the pinned card, off screen too: the card shows it (a second copy of a reply row),
  // but nobody can read it there, so the pill names both threads (rewriting-state-and-sent-threads D8).
  await reply(svc, 'cpill', second.id, 'Second answer.')
  await expect(card.locator('[data-reply-id]')).toContainText('Second answer.')
  await expect(pill(page)).toContainText('The agent replied in 2 threads')
  await page.waitForTimeout(700)
  await expect(pill(page)).toContainText('The agent replied in 2 threads')
  expect(await cardRowsObserved(), 'reply rows inside a thread card watched for the pill').toBe(0)
  expect(await page.evaluate(() => window.scrollY)).toBe(scroll)

  // Scrolling both comments' index rows into view clears it; focus stays.
  await indexRow(page, 'first phrase').evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await expect(indexRow(page, 'second phrase')).toBeInViewport()
  await expect(pill(page)).toHaveCount(0)
  expect(await focused()).toBe(before)

  // A reply to the third while the index is in view raises no pill.
  await expect(indexRow(page, 'third phrase')).toBeInViewport()
  const shown = await watchPill(page)
  await reply(svc, 'cpill', third.id, 'Third answer.')
  await expect(marker(page, 'third phrase')).toHaveAccessibleName('Comment: third phrase, Replied')
  await page.waitForTimeout(500)
  expect(await shown()).toBe(false)
  await expect(pill(page)).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('show_pins_the_comment_thread_at_its_highlight', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'cshow', 'report', 'Comment Show', {
    format: 'markdown',
    body: `The earlier phrase has an answer.\n\n${FILLER}\n\nThe later phrase is far down.\n\n${FILLER}`,
  })
  await pair(page, svc, '/pages/cshow')
  await expect(page.locator('.report-host')).toContainText('later phrase')
  const earlier = await comment(page, 'cshow', 'earlier phrase')
  const later = await comment(page, 'cshow', 'later phrase')
  await takeAll()
  await reply(svc, 'cshow', earlier.id, 'An earlier answer.')
  await expect(marker(page, 'earlier phrase')).toHaveAccessibleName('Comment: earlier phrase, Replied, new reply')
  // Its index row is far below and no card is open: the reply waits, though its highlight shows.
  await expect(pill(page)).toContainText('The agent replied')

  // Another thread's card pinned, its reply row a copy inside the card: Show never follows a
  // row inside a card, and the later reply has no row outside one but its index row.
  await clickText(page, 'earlier phrase')
  await expect(pinnedCard(page).locator('[data-reply-id]')).toContainText('An earlier answer.')
  // Read in its card, it is seen once the card has stayed open a moment.
  await expect(pill(page)).toHaveCount(0)
  await page.evaluate(() => window.scrollTo(0, 0))
  await frames(page)
  expect(await rangeInView(page, 'later phrase')).toBe(false)

  await reply(svc, 'cshow', later.id, 'The later answer.')
  await expect(pill(page)).toContainText('The agent replied')
  await pillShow(page).click()
  const card = pinnedCard(page)
  await expect(card).toHaveAccessibleName('Thread: later phrase')
  await expect(card.locator('[data-reply-id]')).toContainText('The later answer.')
  expect(await rangeInView(page, 'later phrase')).toBe(true)
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  await expect(pill(page)).toHaveCount(0)
  // Focus stays in the card once the pill has gone.
  await page.waitForTimeout(200)
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  expect(await problems()).toEqual([])
})

test('reply_in_a_card_scrolled_away_raises_the_pill', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `The sent phrase is here.\n\n${FILLER}`)
  await commentFromSelection(page, 'sent phrase', 'Is it?')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  const [sent] = await take()
  if (!sent) throw new Error('nothing taken')
  await expect(card.locator('.thread-card-state')).toHaveText('Taken')
  // Open still, but neither it nor its index row is on screen.
  await page.evaluate(() => window.scrollTo(0, 900))
  await frames(page)
  await expect(card).not.toBeInViewport()
  await expect(page.locator('.comment-index')).not.toBeInViewport()
  await reply(svc, 'pick', sent.id, 'It is.')
  await expect(card.locator('[data-reply-id]')).toContainText('It is.')
  await expect(pill(page)).toContainText('The agent replied')
  await page.waitForTimeout(700)
  await expect(pill(page)).toContainText('The agent replied')
  // Back in sight, it is read where it is.
  await page.evaluate(() => window.scrollTo(0, 0))
  await expect(card.locator('[data-reply-id]')).toBeInViewport({ ratio: 1 })
  await expect(page.locator('.comment-index')).not.toBeInViewport()
  await expect(pill(page)).toHaveCount(0)
  // One that comes while the card is in sight raises nothing.
  const shown = await watchPill(page)
  await reply(svc, 'pick', sent.id, 'It still is.')
  await expect(card.locator('[data-reply-id]')).toHaveCount(2)
  await page.waitForTimeout(700)
  expect(await shown()).toBe(false)
  expect(await problems()).toEqual([])
})

test('show_scrolls_to_the_reply_in_a_long_thread', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `The long phrase is here.\n\n${FILLER}`)
  const c = await comment(page, 'pick', 'long phrase')
  await takeAll()
  // An answer longer than a card, there from the first read, then one after it.
  await reply(svc, 'pick', c.id, FILLER)
  await expect(marker(page, 'long phrase')).toHaveAccessibleName(/Replied/)
  await page.reload()
  await expect(marker(page, 'long phrase')).toHaveAccessibleName('Comment: long phrase, Replied')
  await page.evaluate(() => window.scrollTo(0, 900))
  await frames(page)
  await reply(svc, 'pick', c.id, 'The last words.')
  await expect(pill(page)).toContainText('The agent replied')
  await pillShow(page).click()
  const card = pinnedCard(page)
  const last = card.locator('[data-reply-id]').last()
  await expect(last).toContainText('The last words.')
  await expect(last).toBeInViewport({ ratio: 1 })
  const [box, row] = [await rectOf(card), await rectOf(last)]
  expect(row.top).toBeGreaterThanOrEqual(box.top)
  expect(row.bottom).toBeLessThanOrEqual(box.bottom)
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  await expect(pill(page)).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('flashed_card_does_not_count_as_read', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  await openReport(page, `${FILLER}\n\nThe early phrase and the late phrase.\n\n${'A line below them.\n\n'.repeat(5)}`)
  await comment(page, 'pick', 'early phrase')
  const late = await comment(page, 'pick', 'late phrase')
  await takeAll()
  await expect(marker(page, 'late phrase')).toHaveAccessibleName('Comment: late phrase, Taken')
  await reply(svc, 'pick', late.id, 'Read me.')
  await expect(pill(page)).toContainText('The agent replied')
  // The first index row shows, and the second, which would count as reading, is just below the window.
  await page.evaluate((y) => window.scrollBy(0, y), (await rectOf(indexRow(page, 'late phrase'))).top - 724)
  await frames(page)
  await expect(indexRow(page, 'early phrase')).toBeInViewport({ ratio: 0.5 })
  await expect(indexRow(page, 'late phrase')).not.toBeInViewport()
  /** Opens the card, moves the page so that the first row is reported on, and closes the card, all in a few frames. */
  const flash = await page.evaluate(async () => {
    const frame = () => new Promise((r) => requestAnimationFrame(r))
    const mark = [...document.querySelectorAll<HTMLElement>('.comment-marker')].find((m) => m.getAttribute('aria-label')?.includes('late phrase'))
    let reports = 0
    const seen = new IntersectionObserver(() => reports++, { threshold: Array.from({ length: 21 }, (_, i) => i / 20) })
    seen.observe(document.querySelector('.comment-index [data-comment-thread]')!)
    await frame()
    await frame()
    reports = 0
    const from = performance.now()
    mark?.click()
    await frame()
    await frame()
    const row = document.querySelector('.thread-card [data-reply-id]')?.getBoundingClientRect()
    window.scrollBy(0, -30)
    for (let i = 0; i < 4; i++) await frame()
    mark?.click()
    await frame()
    return { ms: performance.now() - from, reports, inWindow: !!row && row.top > 30 && row.bottom < innerHeight - 30 }
  })
  expect(flash.ms).toBeLessThan(500)
  expect(flash.reports, 'the first row reported on').toBeGreaterThan(0)
  expect(flash.inWindow, 'the reply in sight').toBe(true)
  await expect(pinnedCard(page)).toHaveCount(0)
  await page.waitForTimeout(700)
  await expect(pill(page)).toContainText('The agent replied')
  // Left open, it is read.
  await marker(page, 'late phrase').evaluate((el) => (el as HTMLElement).click())
  await expect(pinnedCard(page)).toBeVisible()
  await expect(pill(page)).toHaveCount(0)
})

test('closing_a_card_whose_quote_went_returns_to_its_row', async ({ page }) => {
  const problems = await watchForScript(page)
  await publish(svc, 'gone', 'report', 'Gone', { format: 'markdown', body: `The going phrase will be cut.\n\n${FILLER}` })
  await pair(page, svc, '/pages/gone')
  await expect(page.locator('.report-host')).toContainText('going phrase')
  await comment(page, 'gone', 'going phrase')
  await expect(marker(page, 'going phrase')).toHaveCount(1)
  await page.getByRole('heading', { level: 1 }).click()
  await tabTo(page, marker(page, 'going phrase'))
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toBeVisible()
  expect(await card.evaluate((el) => el.contains(document.activeElement))).toBe(true)

  await publish(svc, 'gone', 'report', 'Gone', { format: 'markdown', body: `Different words now.\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('Different words now.')
  await expect(indexRow(page, 'going phrase').locator('.comment-index-note')).toHaveText('Made on version 1 · Outdated')
  await expect(card).toBeVisible()
  await expect(page.locator('.comment-layer .comment-marker')).toHaveCount(0)

  await page.keyboard.press('Escape')
  await expect(card).toHaveCount(0)
  await expect(indexRow(page, 'going phrase')).toBeFocused()
  expect(await problems()).toEqual([])
})

// Narrow windows and touch (group 6, D2, D15).

/** A paired page in its own touch context, `width` × `height`, watched for script problems. */
async function touchPage(
  browser: Browser,
  width: number,
  height: number,
): Promise<{ page: Page; problems: () => Promise<string[]>; close: () => Promise<void> }> {
  const context = await browser.newContext({ hasTouch: true, viewport: { width, height } })
  const page = await context.newPage()
  const problems = await watchForScript(page)
  return { page, problems, close: () => context.close() }
}

/** Taps the middle of `text` in the report. */
async function tapText(page: Page, text: string): Promise<void> {
  const r = await textRect(page, text)
  await page.touchscreen.tap(r.left + r.width / 2, r.top + r.height / 2)
}

/** The bottom sheet. */
const sheet = (page: Page) => page.locator('.comment-sheet')

/** Checks the sheet lies across the window's bottom edge, at most 70% of its height. */
async function atTheBottom(page: Page): Promise<void> {
  const view = page.viewportSize()
  if (!view) throw new Error('no viewport')
  const box = await rectOf(sheet(page))
  expect(Math.abs(box.left), 'left edge').toBeLessThanOrEqual(1)
  expect(Math.abs(box.right - view.width), 'right edge').toBeLessThanOrEqual(1)
  expect(Math.abs(box.bottom - view.height), 'bottom edge').toBeLessThanOrEqual(1)
  expect(box.height, 'height').toBeLessThanOrEqual(view.height * 0.7 + 1)
}

/**
 * Makes a selection over `text` as a touch would (D2): a tap on its first
 * word, then the selection grown by script in four steps 100 ms apart, as a
 * handle drag changes it with no pointer events.
 */
async function touchSelect(page: Page, text: string): Promise<void> {
  await tapText(page, text.split(' ')[0] ?? text)
  for (let step = 1; step <= 4; step++) {
    await page.evaluate(
      ([wanted, upTo]) => {
        const root = document.querySelector('.report-host')?.shadowRoot
        const walker = root ? document.createTreeWalker(root, NodeFilter.SHOW_TEXT) : undefined
        for (let node = walker?.nextNode(); node; node = walker?.nextNode()) {
          const at = (node.nodeValue ?? '').indexOf(wanted)
          if (at >= 0) return document.getSelection()?.setBaseAndExtent(node, at, node, at + upTo)
        }
        throw new Error('text not found')
      },
      [text, Math.ceil((text.length * step) / 4)] as const,
    )
    if (step < 4) await page.waitForTimeout(100)
  }
}

test('touch_selection_finishes_when_quiet', async ({ browser }) => {
  const { page, problems, close } = await touchPage(browser, 375, 812)
  expect(await page.evaluate(() => matchMedia('(pointer: coarse)').matches), 'a coarse pointer').toBe(true)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  // Timed in the page, so a slow machine's round trips don't count: how long the
  // selection had been unchanged each time the control appeared.
  await page.evaluate((selector) => {
    const quiet: number[] = []
    ;(window as unknown as { __aoQuiet: number[] }).__aoQuiet = quiet
    let changed = performance.now()
    let shown = false
    document.addEventListener('selectionchange', () => (changed = performance.now()), true)
    new MutationObserver(() => {
      const now = document.querySelector(selector) !== null
      if (now && !shown) quiet.push(performance.now() - changed)
      shown = now
    }).observe(document, { subtree: true, childList: true })
  }, '.comment-control')
  await touchSelect(page, SENTENCE)
  expect(await page.evaluate(() => document.getSelection()?.toString())).toBe(SENTENCE)
  await expect(commentControl(page)).toBeVisible()
  const quiet = await page.evaluate(() => (window as unknown as { __aoQuiet: number[] }).__aoQuiet)
  expect(quiet.length).toBeGreaterThan(0)
  for (const ms of quiet) expect(ms, 'quiet before the control shows').toBeGreaterThanOrEqual(390)
  // Below the selection's last line, clear of the system's selection menu.
  const rects = await selectionRects(page)
  const lastBox = rects[rects.length - 1]
  if (!lastBox) throw new Error('no selection')
  const box = await rectOf(commentControl(page))
  expect(box.top).toBeGreaterThanOrEqual(lastBox.bottom - 0.5)
  for (const r of rects) expect(intersects(box, r), JSON.stringify(r)).toBe(false)
  expect(await problems()).toEqual([])
  await close()
})

test('narrow_selection_leaves_the_system_menu_alone', async ({ browser }) => {
  const { page, problems, close } = await touchPage(browser, 375, 812)
  await openReport(page, `First note. ${SENTENCE} Last note.`)
  // Listening last, on the window, after the page's own listeners: what reached the end of the event's path.
  await page.evaluate(() => {
    const seen: { type: string; prevented: boolean }[] = []
    ;(window as unknown as { __aoDefaults: typeof seen }).__aoDefaults = seen
    for (const type of ['contextmenu', 'selectstart']) window.addEventListener(type, (e) => seen.push({ type, prevented: e.defaultPrevented }))
  })
  await touchSelect(page, SENTENCE)
  await expect(commentControl(page)).toBeVisible()
  // The system's menu: a long press's `contextmenu` and a selection's `selectstart`, on the selected text.
  await page.evaluate((wanted) => {
    const root = document.querySelector('.report-host')?.shadowRoot
    const p = [...(root?.querySelectorAll('p') ?? [])].find((el) => el.textContent?.includes(wanted))
    if (!p) throw new Error('no paragraph')
    p.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, composed: true }))
    p.dispatchEvent(new Event('selectstart', { bubbles: true, cancelable: true, composed: true }))
  }, SENTENCE)
  const r = await textRect(page, SENTENCE.slice(4, 13))
  await page.mouse.click(r.left + r.width / 2, r.top + r.height / 2, { button: 'right' })
  const seen = await page.evaluate(() => (window as unknown as { __aoDefaults: { type: string; prevented: boolean }[] }).__aoDefaults)
  expect(seen.filter((e) => e.type === 'contextmenu').length).toBeGreaterThanOrEqual(2)
  expect(seen.filter((e) => e.type === 'selectstart').length).toBeGreaterThanOrEqual(1)
  expect(seen.filter((e) => e.prevented)).toEqual([])
  expect(await problems()).toEqual([])
  await close()
})

test('narrow_tap_opens_the_thread_sheet', async ({ browser }) => {
  const { page, problems, close } = await touchPage(browser, 375, 812)
  await publish(svc, 'tap', 'report', 'Tap', { format: 'markdown', body: `The tapped phrase has an answer.\n\n${SENTENCE}\n\n${FILLER}` })
  await pair(page, svc, '/pages/tap')
  await expect(page.locator('.report-host')).toContainText('tapped phrase')
  const c = await comment(page, 'tap', 'tapped phrase')
  await takeAll()
  await reply(svc, 'tap', c.id, 'The tapped answer.')
  await expect(marker(page, 'tapped phrase')).toHaveAccessibleName(/^Comment: tapped phrase, Replied/)
  await frames(page)

  // A tap on the highlight: the thread in the sheet at the bottom edge, with Reply, and focus in it.
  await tapText(page, 'tapped phrase')
  const thread = page.getByRole('dialog', { name: 'Thread: tapped phrase', exact: true })
  await expect(thread).toBeVisible()
  await expect(thread).toHaveClass(/comment-sheet/)
  await atTheBottom(page)
  await expect(thread.locator('[data-reply-id]')).toContainText('The tapped answer.')
  await expect(thread.getByRole('button', { name: 'Reply', exact: true })).toBeVisible()
  expect(await thread.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  // No card docked beside the text, and no hover card.
  await expect(page.locator('.thread-card[popover]')).toHaveCount(0)

  await thread.getByRole('button', { name: 'Close', exact: true }).tap()
  await expect(sheet(page)).toHaveCount(0)

  // A sentence selected by touch, then Comment: the compose box opens in the sheet.
  await touchSelect(page, SENTENCE)
  await expect(commentControl(page)).toBeVisible()
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).tap()
  const form = composeBox(page)
  await expect(form).toBeVisible()
  await expect(sheet(page)).toHaveCount(1)
  await expect(sheet(page).locator('.comment-box')).toHaveCount(1)
  await atTheBottom(page)
  await expect(form.getByRole('textbox', { name: 'Comment' })).toBeFocused()
  await page.keyboard.type('From the sheet.')
  await page.keyboard.press('Enter')
  // Its thread takes the box's place in the sheet (rewriting-state-and-sent-threads D7).
  await expect(form).toHaveCount(0)
  await expect(pinnedCard(page)).toHaveClass(/comment-sheet/)
  await expect(pinnedCard(page)).toContainText('From the sheet.')
  await atTheBottom(page)
  await expect(indexRow(page, 'From the sheet.')).toHaveCount(1)
  expect(await problems()).toEqual([])
  await close()
})

test('narrow_tap_leaves_the_compose_box_in_the_sheet', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.setViewportSize({ width: 375, height: 812 })
  await publish(svc, 'held', 'report', 'Held', { format: 'markdown', body: `First note. ${SENTENCE}\n\nThe tapped phrase has a thread.\n\n${FILLER}` })
  await pair(page, svc, '/pages/held')
  await expect(page.locator('.report-host')).toContainText('tapped phrase')
  await comment(page, 'held', 'tapped phrase')
  await expect(marker(page, 'tapped phrase')).toHaveCount(1)
  await frames(page)
  await selectInReport(page, 'First note.')
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(sheet(page).locator('.comment-box')).toHaveCount(1)
  await page.keyboard.type('Being written.')
  // While the compose box holds the sheet, a tap on a highlight pins nothing behind it.
  await clickText(page, 'tapped phrase')
  await frames(page)
  await expect(marker(page, 'tapped phrase')).toHaveAttribute('aria-expanded', 'false')
  await expect(composeBox(page).getByRole('textbox', { name: 'Comment' })).toHaveValue('Being written.')
  await composeBox(page).getByRole('button', { name: 'Cancel', exact: true }).click()
  await expect(sheet(page)).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('medium_window_pins_into_the_sheet', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.setViewportSize({ width: 800, height: 900 })
  await publish(svc, 'medium', 'report', 'Medium', { format: 'markdown', body: `The medium phrase sits in this sentence.\n\n${FILLER}` })
  await pair(page, svc, '/pages/medium')
  await expect(page.locator('.report-host')).toContainText('medium phrase')
  await comment(page, 'medium', 'medium phrase')
  await expect(marker(page, 'medium phrase')).toHaveCount(1)
  await frames(page)

  // From 40 rem up the hover card still shows, beside the highlight.
  await hover(page, 'medium phrase')
  await expect(previewCard(page)).toBeVisible()
  const preview = await rectOf(previewCard(page))
  for (const r of await rangeRects(page, 'medium phrase')) expect(intersects(r, preview), JSON.stringify(r)).toBe(false)

  // Under 56 rem the click pins it into the sheet, not docked.
  await clickText(page, 'medium phrase')
  const thread = pinnedCard(page)
  await expect(thread).toBeVisible()
  await expect(thread).toHaveAccessibleName('Thread: medium phrase')
  await expect(thread).toHaveClass(/comment-sheet/)
  await atTheBottom(page)
  await expect(page.locator('.thread-card[popover]')).toHaveCount(0)
  await expect(marker(page, 'medium phrase')).toHaveAttribute('aria-expanded', 'true')
  expect(await thread.evaluate((el) => el.contains(document.activeElement))).toBe(true)
  // Escape closes it, focus back on the marker.
  await page.keyboard.press('Escape')
  await expect(sheet(page)).toHaveCount(0)
  await expect(marker(page, 'medium phrase')).toBeFocused()
  expect(await problems()).toEqual([])
})


test('comment_surfaces_keep_text_and_focus_across_widths', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.setViewportSize({ width: 1280, height: 900 })
  await publish(svc, 'widths', 'report', 'Widths', { format: 'markdown', body: `The width phrase has an answer.\n\n${SENTENCE}\n\n${FILLER}` })
  await pair(page, svc, '/pages/widths')
  await expect(page.locator('.report-host')).toContainText('width phrase')
  const c = await comment(page, 'widths', 'width phrase')
  await takeAll()
  await reply(svc, 'widths', c.id, 'The width answer.')
  await expect(marker(page, 'width phrase')).toHaveAccessibleName(/^Comment: width phrase, Replied/)
  await frames(page)

  /** Where the caret is in the focused text box. */
  const caret = () => page.evaluate(() => (document.activeElement as HTMLTextAreaElement).selectionStart)

  // A half-written reply in the docked card, across 56 rem and back: same text, focus and caret.
  await clickText(page, 'width phrase')
  await pinnedCard(page).getByRole('button', { name: 'Reply', exact: true }).click()
  const replyBox = pinnedCard(page).getByRole('textbox', { name: 'Reply' })
  await expect(replyBox).toBeFocused()
  await page.keyboard.type('Half a reply')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowLeft')
  for (const [width, inSheet] of [
    [800, true],
    [1280, false],
  ] as const) {
    await page.setViewportSize({ width, height: 900 })
    await expect(sheet(page), `${width}: in the sheet`).toHaveCount(inSheet ? 1 : 0)
    await expect(replyBox, `${width}`).toHaveValue('Half a reply')
    await expect(replyBox, `${width}`).toBeFocused()
    expect(await caret(), `${width}: caret`).toBe(10)
  }
  // Focus on the card's Reply button comes back to Reply.
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page).getByRole('button', { name: 'Reply', exact: true })).toBeFocused()
  await page.setViewportSize({ width: 800, height: 900 })
  await expect(sheet(page)).toHaveCount(1)
  await expect(pinnedCard(page).getByRole('button', { name: 'Reply', exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(pinnedCard(page)).toHaveCount(0)

  // A half-written comment in its box, across 40 rem and back.
  await page.setViewportSize({ width: 700, height: 900 })
  await page.evaluate(() => window.scrollTo(0, 0))
  await selectInReport(page, SENTENCE)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const commentBox = composeBox(page).getByRole('textbox', { name: 'Comment' })
  await expect(commentBox).toBeFocused()
  await page.keyboard.type('Half a comment')
  await page.keyboard.press('ArrowLeft')
  for (const [width, inSheet] of [
    [600, true],
    [700, false],
  ] as const) {
    await page.setViewportSize({ width, height: 900 })
    await expect(sheet(page), `${width}: in the sheet`).toHaveCount(inSheet ? 1 : 0)
    await expect(commentBox, `${width}`).toHaveValue('Half a comment')
    await expect(commentBox, `${width}`).toBeFocused()
    expect(await caret(), `${width}: caret`).toBe(13)
  }
  // With focus elsewhere, a box moved into the sheet leaves it there.
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  await page.setViewportSize({ width: 600, height: 900 })
  await expect(sheet(page)).toHaveCount(1)
  await expect(commentBox).toHaveValue('Half a comment')
  await frames(page)
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true)
  expect(await problems()).toEqual([])
})

test('sheet_keeps_the_pill_toasts_and_focus_clear', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.setViewportSize({ width: 375, height: 812 })
  await publish(svc, 'clear', 'report', 'Clear', { format: 'markdown', body: `The sheet phrase is pinned.\n\nThe far phrase waits.\n\n${FILLER}` })
  await pair(page, svc, '/pages/clear')
  await expect(page.locator('.report-host')).toContainText('far phrase')
  await comment(page, 'clear', 'sheet phrase')
  const far = await comment(page, 'clear', 'far phrase')
  await takeAll()
  await expect(marker(page, 'sheet phrase')).toHaveCount(1)
  await frames(page)

  await clickText(page, 'sheet phrase')
  await expect(sheet(page)).toBeVisible()
  /** The sheet's top edge, in client coordinates. */
  const sheetTop = async () => (await rectOf(sheet(page))).top

  // The pill and a toast rise above the sheet.
  await reply(svc, 'clear', far.id, 'The far answer.')
  await expect(pill(page)).toContainText('The agent replied')
  await publish(svc, 'other', 'options', 'Other Question', {
    questions: [{ id: 'db', title: 'Database', options: [{ id: 'pg', name: 'Postgres' }, { id: 'my', name: 'MySQL' }] }],
  })
  const toast = page.locator('.toast').filter({ hasText: 'Other Question' })
  await expect(toast).toBeVisible()
  const top = await sheetTop()
  expect((await rectOf(pill(page))).bottom, 'the pill').toBeLessThanOrEqual(top)
  expect((await rectOf(toast)).bottom, 'the toast').toBeLessThanOrEqual(top)

  // Everything Tab reaches outside the sheet is clear of it. Backwards first, from the sheet to
  // the pill's Show at the end of the page (going forwards, the index rows come into view first,
  // and the reply is seen there), then forwards round the whole page.
  /** Presses `key` and says where focus went, unless it is in the sheet or draws nothing. */
  const press = async (key: string) => {
    await page.keyboard.press(key)
    const at = await page.evaluate(() => {
      const el = document.activeElement
      if (!el || el === document.body) return undefined
      const r = el.getBoundingClientRect()
      return { name: el.getAttribute('aria-label') ?? el.textContent?.trim().slice(0, 40) ?? '', inSheet: !!el.closest('.comment-sheet'), bottom: r.bottom, height: r.height }
    })
    if (!at || at.inSheet || at.height === 0) return undefined
    expect(at.bottom, `${at.name} clear of the sheet`).toBeLessThanOrEqual((await sheetTop()) + 0.5)
    return at.name
  }
  let reachedShow = false
  for (let i = 0; i < 30 && !reachedShow; i++) reachedShow = (await press('Shift+Tab')) === "Show the agent's reply"
  expect(reachedShow, "Shift+Tab reached the pill's Show").toBe(true)
  for (let i = 0; i < 30; i++) await press('Tab')

  // Scrolled to the very bottom, Send Message clears the sheet.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
  const send = await rectOf(page.getByRole('button', { name: 'Send Message', exact: true }))
  expect(send.bottom).toBeLessThanOrEqual(await sheetTop())
  expect(await problems()).toEqual([])
})

test('index_says_outdated_only_once_the_page_is_drawn', async ({ page }) => {
  const problems = await watchForScript(page)
  // Whether a row ever said "Outdated", from the very first paint.
  await page.addInitScript(() => {
    const w = window as unknown as { __aoOutdated: boolean }
    w.__aoOutdated = false
    new MutationObserver(() => {
      for (const el of document.querySelectorAll('.comment-index-note')) if (el.textContent?.includes('Outdated')) w.__aoOutdated = true
    }).observe(document, { childList: true, subtree: true, characterData: true })
  })
  // A report with code is drawn only once its colours are ready: held back here, the index lists
  // the comment while nothing is located yet.
  await publish(svc, 'found', 'report', 'Found', {
    format: 'markdown',
    body: 'The found phrase is here.\n\n```python\ndef greet(name):\n    return name\n```\n',
  })
  await pair(page, svc, '/')
  await commentAt(page, 'found', 1, { start: 4, end: 16, quote: 'found phrase' }, 'About found phrase')
  let release!: () => void
  const gate = new Promise<void>((resolve) => (release = resolve))
  await page.route('**/assets/shiki-*.js', async (route: Route) => {
    await gate
    await route.continue()
  })
  await page.goto(`${svc.origin}/pages/found`)
  await expect(indexRow(page, 'found phrase')).toHaveCount(1)
  await expect
    .poll(() => page.locator('.report-host').evaluate((el) => !!el.shadowRoot?.querySelector('[data-ao-colour="pending"]')))
    .toBe(true)
  await page.waitForTimeout(300)
  expect(await page.evaluate(() => (window as unknown as { __aoOutdated: boolean }).__aoOutdated), 'before the report was drawn').toBe(false)
  release()
  await expect(marker(page, 'found phrase')).toHaveCount(1, { timeout: 15_000 })
  await frames(page)
  expect(await page.evaluate(() => (window as unknown as { __aoOutdated: boolean }).__aoOutdated)).toBe(false)
  await expect(indexRow(page, 'found phrase').locator('.comment-index-note')).toHaveCount(0)
  expect(await problems()).toEqual([])
})

// A thread's top line, its width, and a click outside it (simplify-comment-threads).

const PARAGRAPHS = Array.from({ length: 30 }, (_, i) => `Paragraph ${i + 1} of the answer, with a [link ${i + 1}](https://example.com/${i + 1}) in it.`).join('\n\n')
/** Long enough that its whole quote is higher than a card lets it be. */
const LONG_QUOTE = `Opening ${WORDS.slice(0, 470)} closing.`

/** The scrolling box a thread is in: its docked card, or the bottom sheet. */
const threadBox = (page: Page) => page.locator('.comment-sheet, .thread-card[popover]')

/**
 * What a thread's top line leaves open: any spot of the band from the box's top down to the line's
 * bottom, right across, where something other than the line or the sheet's close button is on top.
 */
const throughTheLine = (page: Page): Promise<string[]> =>
  threadBox(page).evaluate((box) => {
    const b = box.getBoundingClientRect()
    const head = box.querySelector('.thread-card-head')!.getBoundingClientRect()
    const out: string[] = []
    if (head.top < b.top - 1 || head.top > b.top + 9) out.push(`line at ${head.top}, box at ${b.top}`)
    for (let y = b.top + 2; y < head.bottom - 1; y += 3)
      for (let x = b.left + 12; x < b.left + box.clientWidth - 6; x += 7) {
        const el = document.elementFromPoint(x, y)
        if (!el?.closest('.thread-card-head, .comment-sheet-close')) out.push(`${el?.className || el?.tagName} at ${x - b.left}, ${y - b.top}`)
      }
    return out
  })

/** Publishes a report whose long paragraph has a comment with a long answer, and opens it. */
async function longThread(page: Page, id: string): Promise<void> {
  await publish(svc, id, 'report', 'Long', { format: 'markdown', body: `A first line.\n\n${LONG_QUOTE}\n\n${FILLER}` })
  await pair(page, svc, `/pages/${id}`)
  await expect(page.locator('.report-host')).toContainText('closing.')
  const c = await comment(page, id, LONG_QUOTE)
  await takeAll()
  await reply(svc, id, c.id, PARAGRAPHS)
  await expect(marker(page, 'Opening')).toHaveCount(0)
  await expect(page.locator('.comment-layer .comment-marker')).toHaveAccessibleName(/Replied/)
  await frames(page)
}

test('long_thread_keeps_its_top_line_in_view', async ({ page }) => {
  const problems = await watchForScript(page)
  await longThread(page, 'tall')
  for (const [width, height] of [[1280, 900], [375, 812]] as const) {
    await page.setViewportSize({ width, height })
    await page.evaluate(() => scrollTo(0, 0))
    await frames(page)
    await clickText(page, 'Opening')
    const box = threadBox(page)
    await rectOf(box)
    const close = box.getByRole('button', { name: /^Close/ })
    const quote = box.locator('.thread-card-quote').getByRole('button')
    const atTheEnd = async (what: string) => {
      await box.evaluate((el) => el.scrollTo(0, el.scrollHeight))
      expect(await box.evaluate((el) => el.scrollTop), what).toBeGreaterThan(200)
      await expect(close, what).toBeInViewport({ ratio: 1 })
      await expect(quote, what).toBeInViewport({ ratio: 0.9 })
      expect(await throughTheLine(page), what).toEqual([])
    }
    await atTheEnd(`cut at ${width}`)
    await quote.click()
    await expect(quote).toHaveAttribute('aria-expanded', 'true')
    await atTheEnd(`whole at ${width}`)
    // At most eight lines of the quote under "On", and the rest scrolls inside.
    const whole = await box.locator('.whole > .thread-card-words').evaluate((el) => [el.clientHeight, el.scrollHeight] as const)
    expect(whole[0]).toBeLessThanOrEqual(192)
    expect(whole[1]).toBeGreaterThan(whole[0])
    await close.click()
    await expect(box).toHaveCount(0)
  }
  expect(await problems()).toEqual([])
})

test('focus_in_a_long_thread_stays_clear_of_its_top_line', async ({ page }) => {
  await longThread(page, 'links')
  for (const [width, height] of [[1280, 900], [375, 812]] as const) {
    await page.setViewportSize({ width, height })
    await page.evaluate(() => scrollTo(0, 0))
    await frames(page)
    await clickText(page, 'Opening')
    const box = threadBox(page)
    await rectOf(box)
    for (const whole of [false, true]) {
      if (whole) await box.locator('.thread-card-quote').getByRole('button').click()
      await box.evaluate((el) => el.scrollTo(0, el.scrollHeight))
      await box.getByRole('button', { name: 'Reply', exact: true }).focus()
      let links = 0
      for (; links < 40; links++) {
        await page.keyboard.press('Shift+Tab')
        const at = await box.evaluate((el) => {
          const link = document.activeElement
          if (!link?.closest('.thread-card-entries')) return undefined
          const [l, h, b] = [link, el.querySelector('.thread-card-head')!, el].map((x) => x.getBoundingClientRect())
          return { name: link.textContent, below: l!.top - h!.bottom, above: b!.bottom - l!.bottom }
        })
        if (!at) break
        expect(at.below, `${at.name} at ${width}, whole ${whole}`).toBeGreaterThanOrEqual(-0.5)
        expect(at.above, `${at.name} at ${width}, whole ${whole}`).toBeGreaterThanOrEqual(-0.5)
      }
      expect(links).toBe(30)
    }
    await page.keyboard.press('Escape')
    await expect(box).toHaveCount(0)
  }
})

test('hover_card_keeps_each_threads_line', async ({ page }) => {
  await publish(svc, 'two', 'report', 'Two', { format: 'markdown', body: 'The shared sentence is quoted twice. More words follow it.\n\nAnother paragraph.' })
  await pair(page, svc, '/pages/two')
  await expect(page.locator('.report-host')).toContainText('shared sentence')
  const quotes = ['shared sentence is quoted', 'shared sentence is quoted twice. More words']
  for (const quote of quotes) {
    const c = await comment(page, 'two', quote)
    await takeAll()
    await reply(svc, 'two', c.id, PARAGRAPHS)
    await expect(marker(page, quote)).toHaveAccessibleName(/Replied/)
  }
  await frames(page)
  await hover(page, 'shared sentence')
  const card = previewCard(page)
  await expect(card.locator('.thread-card-thread')).toHaveCount(2)
  const box = await rectOf(card)
  await page.mouse.move((box.left + box.right) / 2, (box.top + box.bottom) / 2, { steps: 10 })
  // Both quotes are there, and the lines the loop finds at the top are theirs.
  const shown = await card.locator('.thread-card-quote').allTextContents()
  expect([...shown].sort()).toEqual(quotes.map((q) => `On “${q}”`).sort())
  for (const i of [0, 1]) {
    const section = card.locator('.thread-card-thread').nth(i)
    await section.evaluate((el) => {
      const scroller = el.closest('.thread-card')!
      scroller.scrollTop += el.getBoundingClientRect().top + el.clientHeight / 2 - scroller.getBoundingClientRect().top
    })
    const head = await rectOf(section.locator('.thread-card-head'))
    expect(Math.abs(head.top - box.top), `thread ${i}`).toBeLessThanOrEqual(1.5)
    await expect(section.locator('.thread-card-quote')).toBeInViewport({ ratio: 0.9 })
  }
  // The pin at the top now is the second thread's.
  const second = card.locator('.thread-card-thread').nth(1)
  const words = (await second.locator('.thread-card-quote').textContent()) ?? ''
  await second.getByRole('button', { name: 'Pin thread', exact: true }).click()
  await expect(pinnedCard(page)).toHaveAccessibleName(`Thread: ${words.replace(/^On “|”$/g, '')}`)
})

test('whole_quote_leaves_room_in_a_short_window', async ({ page }) => {
  const quote = Array.from({ length: 70 }, (_, i) => `quoted${i}`).join(' ').slice(0, 490).trim()
  await publish(svc, 'short', 'report', 'Short', { format: 'markdown', body: `Opening words. ${quote}\n\n${FILLER}` })
  await pair(page, svc, '/pages/short')
  await expect(page.locator('.report-host')).toContainText('Opening words')
  const c = await comment(page, 'short', quote)
  await takeAll()
  await reply(svc, 'short', c.id, PARAGRAPHS)
  for (const [width, height] of [[1280, 340], [320, 256]] as const) {
    await page.setViewportSize({ width, height })
    await frames(page)
    await page.locator('.comment-layer .comment-marker').press('Enter')
    const box = threadBox(page)
    await box.locator('.thread-card-quote').getByRole('button').click()
    await expect(box.locator('.whole')).toHaveCount(1)
    await box.evaluate((el) => el.scrollTo(0, 400))
    const [card, head] = [await rectOf(box), await rectOf(box.locator('.thread-card-head'))]
    expect(card.bottom - head.bottom, `${width} by ${height}`).toBeGreaterThan((card.bottom - card.top) / 3)
    await page.keyboard.press('Escape')
    await expect(box).toHaveCount(0)
  }
})

test('thread_card_widens_with_the_window', async ({ page }) => {
  await publish(svc, 'widths', 'report', 'Widths', { format: 'markdown', body: `The measured phrase is here.\n\n${FILLER}` })
  await pair(page, svc, '/pages/widths')
  await expect(page.locator('.report-host')).toContainText('measured phrase')
  await comment(page, 'widths', 'measured phrase')
  await expect(marker(page, 'measured phrase')).toHaveCount(1)
  for (const [width, wide] of [[1000, 416], [1440, 704], [1920, 832]] as const) {
    await page.setViewportSize({ width, height: 900 })
    await page.mouse.move(2, 400)
    await frames(page)
    await hover(page, 'measured phrase')
    await expect(previewCard(page)).toBeVisible()
    expect((await rectOf(previewCard(page))).width, `hover card at ${width}`).toBeCloseTo(wide, 0)
    await clickText(page, 'measured phrase')
    await expect(pinnedCard(page)).toBeVisible()
    const box = await rectOf(pinnedCard(page))
    expect(box.width, `pinned card at ${width}`).toBeCloseTo(wide, 0)
    expect(box.left).toBeGreaterThanOrEqual(0)
    expect(box.right).toBeLessThanOrEqual(width)
    await page.keyboard.press('Escape')
    await expect(pinnedCard(page)).toHaveCount(0)
  }
})

test('click_outside_closes_the_sheet', async ({ browser }) => {
  const { page, problems, close } = await touchPage(browser, 375, 812)
  await publish(svc, 'above', 'report', 'Above', { format: 'markdown', body: `The tapped phrase has a thread.\n\n${FILLER}` })
  await pair(page, svc, '/pages/above')
  await expect(page.locator('.report-host')).toContainText('tapped phrase')
  await comment(page, 'above', 'tapped phrase')
  await expect(marker(page, 'tapped phrase')).toHaveCount(1)
  await frames(page)
  await tapText(page, 'tapped phrase')
  await expect(sheet(page)).toHaveCount(1)
  const box = await rectOf(sheet(page))
  // In the sheet, nothing closes it.
  await page.touchscreen.tap(20, box.top + 60)
  await frames(page)
  await expect(sheet(page)).toHaveCount(1)
  // On the page above it.
  await tapText(page, 'Filler paragraph 1 ')
  await expect(sheet(page)).toHaveCount(0)
  await expect(marker(page, 'tapped phrase')).not.toBeFocused()
  expect(await problems()).toEqual([])
  await close()
})

test('blank_box_gives_way_to_a_highlight', async ({ browser }) => {
  await publish(svc, 'blank', 'report', 'Blank', { format: 'markdown', body: `The tapped phrase has a thread.\n\nFirst note here.\n\n${FILLER}` })
  for (const touch of [false, true]) {
    const { page, problems, close } = touch
      ? await touchPage(browser, 375, 812)
      : await (async () => {
          const context = await browser.newContext({ viewport: { width: 1280, height: 900 } })
          const page = await context.newPage()
          return { page, problems: await watchForScript(page), close: () => context.close() }
        })()
    await pair(page, svc, '/pages/blank')
    await expect(page.locator('.report-host')).toContainText('tapped phrase')
    if (!touch) await comment(page, 'blank', 'tapped phrase')
    await expect(marker(page, 'tapped phrase')).toHaveCount(1)
    await frames(page)
    if (touch) await touchSelect(page, 'First note')
    else await selectInReport(page, 'First note')
    const button = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
    await (touch ? button.tap() : button.click())
    await expect(composeBox(page)).toBeVisible()
    await (touch ? tapText : clickText)(page, 'tapped phrase')
    await expect(composeBox(page)).toHaveCount(0)
    await expect(pinnedCard(page)).toHaveAccessibleName('Thread: tapped phrase')
    expect(await problems()).toEqual([])
    await close()
  }
})

// The thread that stays open after Send (rewriting-state-and-sent-threads D1, D2, D6, D7).

const scrolled = (page: Page) => page.evaluate(() => window.scrollY)
/** Whether focus is in `loc`. */
const holdsFocus = (loc: Locator) => loc.evaluate((el) => el.contains(document.activeElement))

/** Selects `quote`, opens its compose box with the mouse and types `text`, unsent. */
async function writeOn(page: Page, quote: string, text: string): Promise<Locator> {
  await selectInReport(page, quote)
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  const form = composeBox(page)
  await expect(form.getByRole('textbox', { name: 'Comment' })).toBeFocused()
  await page.keyboard.type(text)
  return form
}

/** Clicks the button `name` in `surface` with the mouse where it is, `count` times: a locator's own click scrolls the page first. */
async function pressIn(page: Page, surface: Locator, name: string, count = 1): Promise<void> {
  await rectOf(surface)
  const at = await rectOf(surface.getByRole('button', { name, exact: true }))
  await page.mouse.click((at.left + at.right) / 2, (at.top + at.bottom) / 2, { clickCount: count })
}

/** Answers every comment posted to page `id` with a refusal. */
const refuseAnswers = (page: Page, id: string) =>
  page.route(`**/api/pages/${id}/answers`, (route) =>
    route.request().method() === 'POST'
      ? route.fulfill({ status: 409, contentType: 'application/json', body: '{"code":"version_gone","detail":"gone"}' })
      : route.continue(),
  )

test('sending_a_comment_shows_its_thread', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.\n\n${FILLER}`)
  // Held on its way, so the thread is seen before the comment is stored.
  let release!: () => void
  const gate = new Promise<void>((resolve) => (release = resolve))
  await page.route('**/api/pages/pick/answers', async (route) => {
    await gate
    await route.continue()
  })
  const form = await writeOn(page, SENTENCE, 'Why only there?')
  const scroll = await scrolled(page)
  await pressIn(page, form, 'Send')
  await expect(form).toHaveCount(0)
  const card = pinnedCard(page)
  await expect(card).toContainText('Why only there?')
  await expect(card.locator('.thread-card-state')).toHaveText('Not Delivered')
  // Docked level with its words, which it leaves uncovered, and it takes no focus.
  const quote = (await highlighted(page, 'ao-comment-pinned'))[0] ?? ''
  expect(quote).toContain('10% head sampling')
  const at = await rectOf(card)
  for (const r of await rangeRects(page, quote)) expect(intersects(r, at), JSON.stringify({ r, at })).toBe(false)
  expect(await holdsFocus(card)).toBe(false)
  await card.evaluate((el) => el.setAttribute('data-kept', 'yes'))
  // Stored, taken and replied to, it is the same card in the same place.
  release()
  await expect(indexRow(page, 'Why only there?')).not.toHaveAttribute('data-comment-thread', /^out:/)
  const [sent] = await take()
  if (!sent) throw new Error('nothing taken')
  await expect(card.locator('.thread-card-state')).toHaveText('Taken')
  await reply(svc, 'pick', sent.id, 'It is a trial.')
  await expect(card.locator('[data-reply-id]')).toContainText('It is a trial.')
  await expect(card).toHaveAttribute('data-kept', 'yes')
  expect((await rectOf(card)).top).toBe(at.top)
  // A new version leaves it open too.
  await publish(svc, 'pick', 'report', 'Pick Report', { format: 'markdown', body: `A new line.\n\n${SENTENCE}\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('A new line.')
  await frames(page)
  await expect(card).toHaveAttribute('data-kept', 'yes')
  expect(await holdsFocus(card)).toBe(false)
  expect(await scrolled(page)).toBe(scroll)
  await page.mouse.click(12, 500)
  await expect(card).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('sent_thread_opens_where_the_box_was_when_its_words_go', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.setViewportSize({ width: 1280, height: 900 })
  await openReport(page, `First note. ${SENTENCE} Last note.\n\n${FILLER}`)
  const form = await writeOn(page, SENTENCE, 'Still wanted.')
  await publish(svc, 'pick', 'report', 'Pick Report', { format: 'markdown', body: `Entirely new text.\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('Entirely new text.')
  await frames(page)
  const box = await rectOf(form)
  const scroll = await scrolled(page)
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  const card = pinnedCard(page)
  await expect(card).toContainText('Still wanted.')
  const at = await rectOf(card)
  expect(Math.abs(at.top - box.top)).toBeLessThanOrEqual(1)
  expect(at.left).toBeLessThanOrEqual(box.left + 1)
  expect(at.right).toBeGreaterThan(box.left)
  expect(at.right).toBeLessThanOrEqual(1280)
  await expect(page.locator('.comment-index')).not.toBeInViewport()
  expect(await scrolled(page)).toBe(scroll)
  // Smaller, then as it was: in the window each time, and not at its index row.
  for (const [width, height] of [[1000, 320], [1280, 900]] as const) {
    await page.setViewportSize({ width, height })
    await frames(page)
    const now = await rectOf(card)
    expect(now.top, `top at ${width}`).toBeGreaterThanOrEqual(0)
    expect(now.bottom, `bottom at ${width}`).toBeLessThanOrEqual(height)
    expect(now.right, `right at ${width}`).toBeLessThanOrEqual(width)
  }
  expect(Math.abs((await rectOf(card)).top - box.top)).toBeLessThanOrEqual(1)
  expect(await problems()).toEqual([])
})

/** The lower edge of the pinned top bar, where the window starts for a card. */
const barBottom = async (page: Page) => (await rectOf(page.getByRole('banner'))).bottom

test('sent_thread_near_the_bottom_opens_inside_the_window', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.setViewportSize({ width: 1280, height: 720 })
  // The first phrase is left of where a card docks; the others are under it.
  const before = 'These words run on so that what comes after them is well along the line, where a card docks:'
  await openReport(
    page,
    [`${FILLER}`, 'The left phrase starts its line.', FILLER, `${before} the low phrase.`, FILLER, `${before} the middle phrase.`, FILLER].join('\n\n'),
  )
  const answer = Array.from({ length: 6 }, (_, i) => `Line ${i + 1} of the answer.`).join('\n\n')
  for (const [quote, bottom] of [
    ['left phrase', 716],
    ['low phrase', 716],
    // Low enough for more room above it, below the top bar, than under it.
    ['middle phrase', 410],
  ] as const) {
    /** Scrolls the words so that they end `bottom` px down the window. */
    const settle = async () => {
      const r = await textRect(page, quote)
      await page.evaluate((dy) => window.scrollBy(0, dy), r.bottom - bottom)
      await frames(page)
    }
    await page.evaluate((y) => window.scrollBy(0, y), (await textRect(page, quote)).top - 300)
    const form = await writeOn(page, quote, `About the ${quote}.`)
    await settle()
    const scroll = await scrolled(page)
    await page.keyboard.press('Enter')
    await expect(form).toHaveCount(0)
    const card = pinnedCard(page)
    await expect(card).toContainText(`About the ${quote}.`)
    const check = async (what: string) => {
      const at = await rectOf(card)
      expect(at.top, `${quote}, ${what}: top`).toBeGreaterThanOrEqual(await barBottom(page))
      expect(at.bottom, `${quote}, ${what}: bottom`).toBeLessThanOrEqual(720)
      for (const r of await rangeRects(page, quote)) expect(intersects(r, at), `${quote}, ${what}: ${JSON.stringify({ r, at })}`).toBe(false)
      expect(await scrolled(page), `${quote}, ${what}: scroll`).toBe(scroll)
      return at
    }
    const short = await check('sent')
    const [sent] = await take()
    if (!sent) throw new Error('nothing taken')
    await reply(svc, 'pick', sent.id, answer)
    await expect(card.locator('[data-reply-id]')).toContainText('Line 6')
    const grown = await check('replied to')
    // Held by its bottom edge.
    expect(grown.height, quote).toBeGreaterThan(short.height)
    expect(Math.abs(grown.bottom - short.bottom), quote).toBeLessThanOrEqual(1)
    await expect(card.locator('[data-reply-id]'), quote).toBeInViewport({ ratio: 0.99 })
    await page.keyboard.press('Escape')
    await expect(card).toHaveCount(0)
  }
  expect(await problems()).toEqual([])
})

test('sent_thread_opens_inside_the_window_when_its_words_scrolled_away', async ({ page }) => {
  const problems = await watchForScript(page)
  await page.setViewportSize({ width: 1280, height: 720 })
  const before = 'These words run on so that what comes after them is well along the line, where a card docks:'
  await openReport(page, [FILLER, 'The left phrase starts its line.', FILLER, `${before} the low phrase.`, FILLER].join('\n\n'))
  const answer = Array.from({ length: 6 }, (_, i) => `Line ${i + 1} of the answer.`).join('\n\n')
  // Left of where a card docks, and under it; off the top, just off it, and off the bottom.
  for (const quote of ['left phrase', 'low phrase']) {
    for (const top of [-300, -30, 1000]) {
      const what = `${quote} at ${top}`
      await page.evaluate((y) => window.scrollBy(0, y), (await textRect(page, quote)).top - 300)
      const form = await writeOn(page, quote, `Sent from ${top}.`)
      await page.evaluate((y) => window.scrollBy(0, y), (await textRect(page, quote)).top - top)
      await frames(page)
      const scroll = await scrolled(page)
      await page.keyboard.press('Enter')
      await expect(form).toHaveCount(0)
      const card = pinnedCard(page)
      await expect(card).toContainText(`Sent from ${top}.`)
      const check = async () => {
        const at = await rectOf(card)
        expect(at.top, what).toBeGreaterThanOrEqual(await barBottom(page))
        expect(at.bottom, what).toBeLessThanOrEqual(720)
        expect(await scrolled(page), what).toBe(scroll)
        return at
      }
      const short = await check()
      const [sent] = await take()
      if (!sent) throw new Error('nothing taken')
      await reply(svc, 'pick', sent.id, answer)
      await expect(card.locator('[data-reply-id]')).toContainText('Line 6')
      // It grows away from the edge it is held at.
      const grown = await check()
      const edge = top < 0 ? 'top' : 'bottom'
      expect(grown.height, what).toBeGreaterThan(short.height)
      expect(Math.abs(grown[edge] - short[edge]), what).toBeLessThanOrEqual(1)
      await page.keyboard.press('Escape')
      await expect(card).toHaveCount(0)
    }
  }
  expect(await problems()).toEqual([])
})

test('resize_leaves_a_sent_thread_scrolled_away', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  const before = 'These words run on so that what comes after them is well along the line, where a card docks:'
  const body = (words: string) => `${FILLER}\n\n${words}\n\n${FILLER}`
  const card = pinnedCard(page)
  await openReport(page, body(`${before} the kept phrase.`))
  for (const [what, y, on, size] of [
    ['words above', 200, 900, { width: 1270, height: 720 }],
    // Held by its bottom edge, which a new height moves until the card is placed again.
    ['held by its bottom', 366, 600, { width: 1280, height: 1240 }],
    ['words below', 200, -900, { width: 1270, height: 720 }],
    ['words gone', 600, 900, { width: 1270, height: 720 }],
  ] as const) {
    await page.setViewportSize({ width: 1280, height: 720 })
    await frames(page)
    await page.evaluate((dy) => window.scrollBy(0, dy), (await textRect(page, 'kept phrase')).top - 300)
    const form = await writeOn(page, 'kept phrase', `${what}.`)
    await page.evaluate((dy) => window.scrollBy(0, dy), (await textRect(page, 'kept phrase')).top - y)
    if (what === 'words gone') {
      await publish(svc, 'pick', 'report', 'Pick Report', { format: 'markdown', body: body('Something else.') })
      await expect(page.locator('.report-host')).toContainText('Something else.')
    }
    await frames(page)
    await page.keyboard.press('Enter')
    await expect(form).toHaveCount(0)
    await expect(card).toContainText(`${what}.`)
    const onPage = async () => (await rectOf(card)).top + (await scrolled(page))
    const top = await onPage()
    await page.evaluate((dy) => window.scrollBy(0, dy), on)
    await frames(page)
    await expect(card, what).not.toBeInViewport()
    await page.setViewportSize(size)
    await frames(page)
    await expect(card, what).not.toBeInViewport()
    if (what === 'words gone') expect(Math.abs((await onPage()) - top), what).toBeLessThanOrEqual(1)
    else {
      const [at, words] = [await rectOf(card), await textRect(page, 'kept phrase')]
      expect(Math.abs(at.top - words.bottom), what).toBeLessThanOrEqual(10)
    }
    await page.keyboard.press('Escape')
    await expect(card).toHaveCount(0)
  }
})

test('resize_that_rewraps_the_page_keeps_a_sent_thread_in_sight', async ({ page }) => {
  test.skip(process.platform !== 'darwin', "needs text that rewraps at an exact width, as it does in the Mac's font")
  // Text that takes fewer lines in a wider window: the browser moves the scroll to keep the page still.
  const long = Array.from({ length: 30 }, (_, i) => `Part ${i + 1}. ${WORDS.slice(0, 400)}`).join('\n\n')
  await page.setViewportSize({ width: 910, height: 720 })
  // Added before the page's own listeners, so that they can be told of the new scroll before the new size.
  await page.addInitScript(() => {
    window.addEventListener('resize', () => {
      if (document.documentElement.hasAttribute('data-scroll-first')) document.dispatchEvent(new Event('scroll', { bubbles: true }))
    })
  })
  // What shows above the words is short, so they stay low in the window, where their usual place has no room.
  await openReport(page, `${long}\n\n${FILLER}\n\nThe kept phrase.\n\n${FILLER}`)
  const card = pinnedCard(page)
  for (const first of ['the resize', 'the scroll']) {
    await page.evaluate((on) => document.documentElement.toggleAttribute('data-scroll-first', on), first === 'the scroll')
    await page.setViewportSize({ width: 910, height: 720 })
    await frames(page)
    await page.evaluate((dy) => window.scrollBy(0, dy), (await textRect(page, 'kept phrase')).top - 300)
    const form = await writeOn(page, 'kept phrase', `Told of ${first} first.`)
    await page.evaluate((dy) => window.scrollBy(0, dy), (await textRect(page, 'kept phrase')).top - 640)
    await frames(page)
    await page.keyboard.press('Enter')
    await expect(form).toHaveCount(0)
    await expect(card).toContainText(`Told of ${first} first.`)
    await expect(card, first).toBeInViewport({ ratio: 1 })
    const scroll = await scrolled(page)
    await page.setViewportSize({ width: 1280, height: 720 })
    await frames(page)
    expect(scroll - (await scrolled(page)), 'the browser moved the scroll').toBeGreaterThan(200)
    await expect(card, first).toBeInViewport({ ratio: 1 })
    await page.keyboard.press('Escape')
    await expect(card).toHaveCount(0)
  }
})

test('held_enter_opens_no_second_reply_box', async ({ page }) => {
  await openReport(page, `First note. ${SENTENCE}`)
  await comment(page, 'pick', 'First note.')
  await clickText(page, 'First note.')
  const card = pinnedCard(page)
  const replyButton = card.getByRole('button', { name: 'Reply', exact: true })
  const box = card.getByRole('textbox', { name: 'Reply' })
  await replyButton.press('Enter')
  await expect(box).toBeFocused()
  // Held inside the box, the keys write as ever.
  await page.keyboard.type('One')
  for (let i = 0; i < 3; i++) await page.keyboard.down('Space')
  await page.keyboard.up('Space')
  await page.keyboard.down('Shift')
  for (let i = 0; i < 2; i++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await page.keyboard.up('Shift')
  await page.keyboard.type('two.')
  await expect(box).toHaveValue('One   \n\ntwo.')
  // Held to send, the first press sends, and the rest reach Reply, which has focus again.
  await page.keyboard.down('Enter')
  await expect(replyButton).toBeFocused()
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await frames(page)
  await expect(box).toHaveCount(0)
  await expect(card.locator('.thread-card-entry').filter({ hasText: 'two.' })).toHaveCount(1)
  await page.keyboard.press('Enter')
  await expect(box).toBeFocused()
})

test('held_enter_on_close_keeps_the_thread_closed', async ({ page }) => {
  await openReport(page, `First note. ${SENTENCE}`)
  await comment(page, 'pick', 'First note.')
  const marker = page.locator('.comment-marker')
  await marker.press('Enter')
  const card = pinnedCard(page)
  await card.getByRole('button', { name: 'Close thread' }).focus()
  // The first press closes, and the rest reach the marker, which has focus again.
  await page.keyboard.down('Enter')
  await expect(marker).toBeFocused()
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await frames(page)
  await expect(card).toHaveCount(0)
  await page.keyboard.press('Enter')
  await expect(card).toBeVisible()
})

test('held_enter_on_dismiss_sends_no_message', async ({ page }) => {
  await openReport(page, `First note. ${SENTENCE}\n\n${FILLER}`)
  const message = page.getByRole('textbox', { name: 'Message', exact: true })
  await message.fill('Half a message')
  await page.evaluate(() => window.scrollTo(0, 0))
  await refuseAnswers(page, 'pick')
  await writeOn(page, 'First note.', 'Refused.')
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card.locator('.thread-card-state')).toHaveText('Not Sent (version_gone)')
  await page.unroute('**/api/pages/pick/answers')
  await card.getByRole('button', { name: 'Dismiss', exact: true }).focus()
  // The first press dismisses; the rest reach the message box, which has focus by then.
  await page.keyboard.down('Enter')
  await expect(message).toBeFocused()
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await frames(page)
  await expect(message).toHaveValue('Half a message')
  // A new press sends it.
  await page.keyboard.press('Enter')
  await expect(message).toHaveValue('')
  expect((await take()).map((a) => a.data.text)).toEqual(['Half a message'])
})

test('held_enter_on_reply_sends_no_kept_reply', async ({ page }) => {
  await openReport(page, `First note. ${SENTENCE}\n\n${FILLER}`)
  await comment(page, 'pick', 'First note.')
  await clickText(page, 'First note.')
  const card = pinnedCard(page)
  const box = card.getByRole('textbox', { name: 'Reply' })
  await card.getByRole('button', { name: 'Reply', exact: true }).click()
  await page.keyboard.type('Half a reply')
  await marker(page, 'First note.').evaluate((el) => (el as HTMLElement).click())
  await expect(card).toHaveCount(0)
  // From the hover card, Reply pins the thread with the kept text in its box, and focus there.
  await page.getByRole('textbox', { name: 'Message', exact: true }).focus()
  await marker(page, 'First note.').focus()
  const hover = page.locator('[data-card="preview"]')
  await hover.getByRole('button', { name: 'Reply', exact: true }).focus()
  await page.keyboard.down('Enter')
  await expect(box).toBeFocused()
  for (let i = 0; i < 3; i++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await frames(page)
  await expect(box).toHaveValue('Half a reply')
  await expect(card.locator('.thread-card-entry')).toHaveCount(1)
  await page.keyboard.press('Enter')
  await expect(box).toHaveCount(0)
  await expect(card.locator('.thread-card-entry')).toHaveCount(2)
})

test('double_click_elsewhere_leaves_a_sent_thread_scrolled_away', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  await openReport(page, `The kept phrase.\n\n${FILLER}\n\nAnother doubled phrase.\n\n${FILLER}`)
  await comment(page, 'pick', 'doubled phrase')
  await writeOn(page, 'kept phrase', 'Sent.')
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toContainText('Sent.')
  await page.evaluate((dy) => window.scrollBy(0, dy), (await textRect(page, 'doubled phrase')).top - 300)
  await frames(page)
  await expect(card).not.toBeInViewport()
  const at = await rectOf(card)
  const r = await textRect(page, 'doubled')
  await page.mouse.move(r.left + r.width / 2, r.top + r.height / 2, { steps: 4 })
  await page.mouse.dblclick(r.left + r.width / 2, r.top + r.height / 2)
  await frames(page)
  await expect(card).toContainText('Sent.')
  expect(await rectOf(card)).toEqual(at)
  // It still knows it was out of sight.
  await page.setViewportSize({ width: 1270, height: 720 })
  await frames(page)
  await expect(card).not.toBeInViewport()
})

test('reply_opens_in_view_in_a_squeezed_sent_thread', async ({ page }) => {
  const quote = WORDS.slice(0, 480).trim()
  await openReport(page, `${FILLER}\n\n${quote}\n\n${FILLER}`)
  const card = pinnedCard(page)
  for (const height of [420, 330]) {
    await page.setViewportSize({ width: 1280, height })
    await page.evaluate((dy) => window.scrollBy(0, dy), (await textRect(page, 'word0 ')).top - 60)
    await writeOn(page, quote, `At ${height}.`)
    // Its lines in the middle of the window, with a little room on either side.
    const [a, b] = [await textRect(page, 'word0 '), await textRect(page, quote.slice(-6))]
    await page.evaluate((dy) => window.scrollBy(0, dy), (a.top + b.bottom) / 2 - height / 2)
    await frames(page)
    await page.keyboard.press('Enter')
    await expect(card).toContainText(`At ${height}.`)
    const reply = card.getByRole('button', { name: 'Reply', exact: true })
    await expect(reply).toBeAttached()
    const scroll = await scrolled(page)
    await reply.evaluate((el) => (el as HTMLElement).click())
    const box = card.getByRole('textbox', { name: 'Reply' })
    await expect(box).toBeFocused()
    await frames(page)
    const [c, head, text] = [await rectOf(card), await rectOf(card.locator('.thread-card-head')), await rectOf(box)]
    expect(c.height, 'squeezed').toBeLessThan(height * 0.5)
    const shown = Math.min(text.bottom, c.bottom) - Math.max(text.top, head.bottom)
    expect(shown, `the text box at ${height}`).toBeGreaterThanOrEqual(Math.min(text.height, c.bottom - head.bottom) - 2)
    expect(await scrolled(page)).toBe(scroll)
    await page.keyboard.press('Escape')
    await page.keyboard.press('Escape')
    await expect(card).toHaveCount(0)
  }
})

test('reply_opens_in_view_in_a_long_sheet', async ({ page }) => {
  await openReport(page, `First note here.\n\n${FILLER}`)
  const stored = await comment(page, 'pick', 'First note')
  await reply(svc, 'pick', stored.id, Array.from({ length: 30 }, (_, i) => `Line ${i + 1} of the answer.`).join('\n\n'))
  const card = pinnedCard(page)
  for (const [width, height] of [[800, 720], [375, 812]] as const) {
    await page.setViewportSize({ width, height })
    await frames(page)
    await clickText(page, 'First note')
    await expect(card).toHaveClass(/comment-sheet/)
    await expect(card).toContainText('Line 30')
    const scroll = await scrolled(page)
    await card.getByRole('button', { name: 'Reply', exact: true }).evaluate((el) => (el as HTMLElement).click())
    const box = card.getByRole('textbox', { name: 'Reply' })
    await expect(box).toBeFocused()
    await frames(page)
    const [text, send] = [await rectOf(box), await rectOf(card.getByRole('button', { name: 'Send', exact: true }))]
    expect(text.top, `the text box at ${width}`).toBeGreaterThan((await rectOf(card)).top)
    expect(send.bottom, `Send at ${width}`).toBeLessThanOrEqual(height)
    expect(await scrolled(page)).toBe(scroll)
    await page.keyboard.press('Escape')
    await page.keyboard.press('Escape')
    await expect(card).toHaveCount(0)
  }
})

test('reply_never_grows_a_sent_thread_over_its_words', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 1000 })
  const short = Array.from({ length: 6 }, (_, i) => `Short ${i + 1}.`)
  const long = 'Then one long line that runs on across the whole column, well under the place where a card docks beside it.'
  await openReport(page, [...short, long, FILLER].join('\n\n'))
  const [from, to] = [await textRect(page, 'Short 1.'), await textRect(page, 'beside it.')]
  await drag(page, { x: from.left + 1, y: from.top + from.height / 2 }, { x: to.right - 1, y: to.top + to.height / 2 })
  await commentControl(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(composeBox(page).getByRole('textbox', { name: 'Comment' })).toBeFocused()
  await page.keyboard.type('All of these?')
  await page.keyboard.press('Enter')
  const card = pinnedCard(page)
  await expect(card).toContainText('All of these?')
  const [sent] = await take()
  if (!sent) throw new Error('nothing taken')
  await reply(svc, 'pick', sent.id, Array.from({ length: 6 }, (_, i) => `Line ${i + 1} of the answer.`).join('\n\n'))
  await expect(card.locator('[data-reply-id]')).toContainText('Line 6')
  const at = await rectOf(card)
  const rects = await rangeRects(page, (await highlighted(page))[0] ?? '')
  expect(rects.length).toBeGreaterThanOrEqual(7)
  for (const r of rects) expect(intersects(r, at), JSON.stringify({ r, at })).toBe(false)
  expect(at.bottom).toBeLessThanOrEqual(1000)
})

test('sent_thread_covers_words_that_fill_the_window', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 270 })
  const quote = WORDS.slice(0, 480).trim()
  await openReport(page, `${FILLER}\n\n${quote}\n\n${FILLER}`)
  await page.evaluate((dy) => window.scrollBy(0, dy), (await textRect(page, 'word0 ')).top - 60)
  const form = await writeOn(page, quote, 'Too much?')
  const span = async () => {
    const rects = await rangeRects(page, (await highlighted(page))[0] ?? '')
    return { top: Math.min(...rects.map((r) => r.top)), bottom: Math.max(...rects.map((r) => r.bottom)) }
  }
  // Its lines in the middle of the window, so that neither side has room for a card.
  const [a, b] = [await textRect(page, 'word0 '), await textRect(page, quote.slice(-6))]
  await page.evaluate((dy) => window.scrollBy(0, dy), (a.top + b.bottom) / 2 - 135)
  await frames(page)
  const scroll = await scrolled(page)
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  const card = pinnedCard(page)
  await expect(card).toContainText('Too much?')
  const words = await span()
  expect(words.top - 12, 'room above').toBeLessThan(96)
  expect(270 - words.bottom - 12, 'room below').toBeLessThan(96)
  const at = await rectOf(card)
  expect(at.height).toBeGreaterThan(96)
  expect(at.top).toBeGreaterThanOrEqual(0)
  expect(Math.abs(at.bottom - 262)).toBeLessThanOrEqual(1)
  expect(await scrolled(page)).toBe(scroll)
})

test('sent_thread_keeps_its_place_when_its_words_go_later', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await openReport(page, `First note. ${SENTENCE} Last note.\n\n${FILLER}`)
  const form = await writeOn(page, 'First note.', 'Still here?')
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  const card = pinnedCard(page)
  await expect(card).toContainText('Still here?')
  const at = await rectOf(card)
  await publish(svc, 'pick', 'report', 'Pick Report', { format: 'markdown', body: `Entirely new text.\n\n${FILLER}` })
  await expect(page.locator('.report-host')).toContainText('Entirely new text.')
  await expect(page.locator('.comment-layer .comment-marker')).toHaveCount(0)
  await page.setViewportSize({ width: 1280, height: 860 })
  await frames(page)
  expect(await rectOf(card)).toEqual(at)
})

test('refused_comment_keeps_its_thread_open', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note. ${SENTENCE} Last note.\n\n${FILLER}`)
  await refuseAnswers(page, 'pick')
  for (const [width, height] of [[1280, 720], [375, 812]] as const) {
    await page.setViewportSize({ width, height })
    await frames(page)
    const form = await writeOn(page, 'First note.', `Refused at ${width}.`)
    const scroll = await scrolled(page)
    await pressIn(page, form, 'Send')
    const card = pinnedCard(page)
    await expect(card).toContainText(`Refused at ${width}.`)
    await expect(card.locator('.thread-card-state')).toHaveText('Not Sent (version_gone)')
    await frames(page)
    await expect(card).toBeVisible()
    await expect(page.locator('.comment-layer .comment-marker')).toHaveCount(0)
    await pressIn(page, card, 'Dismiss')
    await expect(card).toHaveCount(0)
    await expect(indexRow(page, `Refused at ${width}.`)).toHaveCount(0)
    await expect(page.getByRole('textbox', { name: 'Message', exact: true })).toBeFocused()
    expect(await scrolled(page), `scroll at ${width}`).toBe(scroll)
  }
  expect((await problems()).filter((p) => !p.includes('409'))).toEqual([])
})

test('narrow_send_shows_the_thread_in_the_sheet', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `First note here. ${SENTENCE}\n\n${FILLER}`)
  for (const [width, height, quote] of [[800, 900, 'First note'], [375, 812, 'head sampling']] as const) {
    await page.setViewportSize({ width, height })
    await frames(page)
    // From the keyboard, so that focus has the text to go back to.
    await selectInReport(page, quote)
    const words = await page.evaluate(() => document.getSelection()?.toString() ?? '')
    const verb = commentControl(page).getByRole('button', { name: 'Comment', exact: true })
    await expect(verb).toBeVisible()
    await verb.press('Enter')
    await expect(composeBox(page).getByRole('textbox', { name: 'Comment' })).toBeFocused()
    await page.keyboard.type(`Sent at ${width}.`)
    // Under 40 rem the thread takes the box's place in the sheet it is in.
    if (width === 375) await sheet(page).evaluate((el) => el.setAttribute('data-kept', 'yes'))
    const scroll = await scrolled(page)
    await page.keyboard.press('Enter')
    const card = pinnedCard(page)
    await expect(card).toHaveClass(/comment-sheet/)
    await expect(card).toContainText(`Sent at ${width}.`)
    await expect(composeBox(page)).toHaveCount(0)
    await expect(sheet(page)).toHaveCount(1)
    if (width === 375) await expect(card).toHaveAttribute('data-kept', 'yes')
    await atTheBottom(page)
    await frames(page)
    expect(await holdsFocus(card), `focus at ${width}`).toBe(true)
    // The text keeps a caret where the quote ends, and offers nothing.
    expect(await page.evaluate(() => document.getSelection()?.toString())).toBe('')
    await expect(commentControl(page)).toHaveCount(0)
    expect(await scrolled(page), `scroll at ${width}`).toBe(scroll)
    await card.getByRole('button', { name: 'Close', exact: true }).click()
    await expect(sheet(page)).toHaveCount(0)
    await expect(marker(page, words)).toBeFocused()
  }
  expect(await problems()).toEqual([])
})

test('second_comment_replaces_the_sent_thread', async ({ page }) => {
  const problems = await watchForScript(page)
  await openReport(page, `The first phrase is here.\n\nThe second phrase is there.\n\n${FILLER}`)
  await pressIn(page, await writeOn(page, 'first phrase', 'One.'), 'Send')
  const card = pinnedCard(page)
  await expect(card).toHaveAccessibleName(/first phrase/)
  await pressIn(page, card, 'Reply')
  await page.keyboard.type('Half a reply')
  // Dragging over other words closes nothing.
  const form = await writeOn(page, 'second phrase', 'Two.')
  await expect(card).toHaveAccessibleName(/first phrase/)
  // Sent by a double-click, whose second click lands on what the box was over.
  await pressIn(page, form, 'Send', 2)
  await expect(form).toHaveCount(0)
  await expect(card).toHaveCount(1)
  await expect(card).toHaveAccessibleName(/second phrase/)
  await expect(card).toContainText('Two.')
  await frames(page)
  await expect(card).toHaveAccessibleName(/second phrase/)
  // The reply half written in the first is there when it is next opened.
  await marker(page, (await highlighted(page))[0] ?? '').click()
  await expect(card).toHaveAccessibleName(/first phrase/)
  await expect(card.getByRole('textbox', { name: 'Reply' })).toHaveValue('Half a reply')
  expect(await problems()).toEqual([])
})
