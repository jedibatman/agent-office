import { type Locator, type Page, expect, test } from '@playwright/test'
import { SESSION, type Service, addAsset, cli, hook, pair, patchState, pngBytes, publish, socket, startService, stopService, watchForScript } from './harness'

let svc: Service

test.beforeEach(async () => {
  svc = await startService()
})

test.afterEach(async () => {
  await stopService(svc)
})

/** browser-access Strict CSP's string, copied so a change to the service's fails here. */
const CSP =
  "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue"

/** The spike's image: 4 by 4, one colour, fully opaque. */
const COLOUR: [number, number, number, number] = [200, 40, 90, 255]
const PNG = pngBytes(4, 4, COLOUR)

/** Opens a paired checks page and returns the CSP its document came with. */
async function openPage(page: Page, id: string): Promise<string | undefined> {
  await publish(svc, id, 'checks', 'A Page For Images')
  const shell = page.waitForResponse((r) => r.request().isNavigationRequest())
  await pair(page, svc, `/pages/${id}`)
  await expect(page.getByRole('heading', { name: 'A Page For Images' })).toBeVisible()
  return (await shell).headers()['content-security-policy']
}

test('bitmap_from_fetched_bytes_draws_under_the_csp', async ({ page }) => {
  expect(await openPage(page, 'canvas-1')).toBe(CSP)
  // In a task of the page's own, since DevTools may bend the rules for code it evaluates.
  const result = await page.evaluate((bytes) => {
    const violations: string[] = []
    document.addEventListener('securitypolicyviolation', (e) => violations.push(e.effectiveDirective))
    return new Promise<{ pixel: number[]; sides: number[]; violations: string[] }>((resolve, reject) =>
      setTimeout(() => {
        void (async () => {
          const bitmap = await createImageBitmap(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
          const canvas = document.createElement('canvas')
          canvas.width = bitmap.width
          canvas.height = bitmap.height
          document.body.append(canvas)
          const context = canvas.getContext('2d')
          if (!context) throw new Error('no 2d context')
          context.drawImage(bitmap, 0, 0)
          const pixel = [...context.getImageData(1, 1, 1, 1).data]
          // A violation is reported in a later task; give it time to arrive.
          await new Promise((r) => setTimeout(r, 250))
          resolve({ pixel, sides: [bitmap.width, bitmap.height], violations })
        })().catch(reject)
      }),
    )
  }, [...PNG])
  expect(result).toEqual({ pixel: COLOUR, sides: [4, 4], violations: [] })
})

test('blob_image_url_is_refused_under_the_csp', async ({ page }) => {
  expect(await openPage(page, 'blob-1')).toBe(CSP)
  const result = await page.evaluate((bytes) => {
    const violations: string[] = []
    document.addEventListener('securitypolicyviolation', (e) => violations.push(e.effectiveDirective))
    return new Promise<{ outcome: string; violations: string[] }>((resolve) =>
      setTimeout(() => {
        const image = new Image()
        const settle = (outcome: string) => setTimeout(() => resolve({ outcome, violations }), 250)
        image.addEventListener('load', () => settle('loaded'))
        image.addEventListener('error', () => settle('refused'))
        image.src = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
      }),
    )
  }, [...PNG])
  expect(result).toEqual({ outcome: 'refused', violations: ['img-src'] })
})

type Rgba = [number, number, number, number]
const RED: Rgba = [200, 30, 30, 255]
const GREEN: Rgba = [30, 160, 60, 255]
const BLUE: Rgba = [40, 80, 210, 255]
const GOLD: Rgba = [220, 170, 20, 255]

const main = (page: Page) => page.getByRole('main')
const thumb = (page: Page, name: string) => main(page).getByRole('button', { name: `Enlarge mock-up of ${name}`, exact: true })
const option = (page: Page, name: string) => main(page).locator('.option').filter({ has: page.getByRole('radio', { name, exact: true }) })
const view = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true })
const anyView = (page: Page) => page.locator('dialog.mockup-view[open]')
const press = (v: Locator, name: string) => v.getByRole('button', { name, exact: true })
const canvas = (within: Locator) => within.locator('canvas[data-ao-mockup]')
const focusedText = (page: Page) => page.evaluate(() => document.activeElement?.textContent?.trim())

/** Waits until `within`'s image is drawn in `colour`, read from the middle of its canvas. */
async function expectDrawn(within: Locator, colour: Rgba): Promise<void> {
  await expect(canvas(within)).toHaveAttribute('data-ao-mockup', 'drawn')
  await expect
    .poll(() =>
      canvas(within).evaluate((el) => {
        const c = el as HTMLCanvasElement
        return [...(c.getContext('2d')?.getImageData(Math.floor(c.width / 2), Math.floor(c.height / 2), 1, 1).data ?? [])]
      }),
    )
    .toEqual(colour)
}

const image = (rgba: Rgba, width = 60, height = 40) => addAsset(svc, pngBytes(width, height, rgba))
const frame = (asset: string, alt: string, label?: string) => ({ asset, alt, ...(label === undefined ? {} : { label }) })
const cover = (asset: string, alt: string, label: string) => ({ ...frame(asset, alt, label), cover: true })
/** An options page's data: one question, `q`, unless given more. */
const oneQuestion = (options: unknown[]) => ({ questions: [{ id: 'q', title: 'Which layout?', options }] })

test('thumbnail_click_opens_the_view_without_picking', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  await publish(svc, 'pick', 'options', 'Pick A Layout', oneQuestion([
    { id: 'a', name: 'Option one', summary: 'The first layout.', images: [frame(red, 'A red panel', 'Before'), frame(green, 'A green panel', 'After')] },
    // The service keeps `images: null` as sent: the card is as it is with none.
    { id: 'b', name: 'Option two', images: null },
  ]))
  await pair(page, svc, '/pages/pick')
  const t = thumb(page, 'Option one')
  await expectDrawn(option(page, 'Option one'), RED)
  await expect(t).toHaveAccessibleDescription('A red panel 2 frames')
  await expect(option(page, 'Option two').locator('.mockup-thumb')).toHaveCount(0)

  await t.click()
  await expect(view(page, 'Option one')).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Option one', includeHidden: true })).not.toBeChecked()
  await press(view(page, 'Option one'), 'Close').click()
  await expect(anyView(page)).toHaveCount(0)
  await expect(page.getByRole('radio', { name: 'Option one' })).not.toBeChecked()

  // The frame count lies over the thumbnail: a press on it is a press on the thumbnail.
  const count = await option(page, 'Option one').locator('.mockup-count').boundingBox()
  if (!count) throw new Error('no frame count')
  await page.mouse.click(count.x + count.width / 2, count.y + count.height / 2)
  await expect(page.getByRole('radio', { name: 'Option one', includeHidden: true })).not.toBeChecked()
  await expect(view(page, 'Option one')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('radio', { name: 'Option one' })).not.toBeChecked()

  await option(page, 'Option one').getByText('The first layout.').click()
  await expect(page.getByRole('radio', { name: 'Option one' })).toBeChecked()
})

test('changed_mockup_marks_its_option_changed', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const data = (first: string) => ({
    questions: [
      { id: 'q1', title: 'First', options: [{ id: 'a', name: 'Alpha', images: [frame(first, 'A panel')] }] },
      { id: 'q2', title: 'Second', options: [{ id: 'b', name: 'Beta', images: [frame(red, 'A panel')] }] },
    ],
  })
  await publish(svc, 'marks', 'options', 'Two Questions', data(red))
  await pair(page, svc, '/pages/marks')
  await expectDrawn(option(page, 'Alpha'), RED)
  await expect(main(page).locator('.question.mark-changed')).toHaveCount(0)
  await publish(svc, 'marks', 'options', 'Two Questions', data(green))
  await expectDrawn(option(page, 'Alpha'), GREEN)
  await expect(main(page).locator('.question.mark-changed h3')).toHaveText(['First'])
  await expect(main(page).locator('.question.mark-new')).toHaveCount(0)
})

test('full_size_view_fits_the_window', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  const [wide, small] = [await image(RED, 4000, 1000), await image(GREEN, 200, 100)]
  await publish(svc, 'fit', 'options', 'Sizes', oneQuestion([
    { id: 'a', name: 'Wide', images: [frame(wide, 'A wide panel')] },
    { id: 'b', name: 'Small', images: [frame(small, 'A small panel')] },
  ]))
  await pair(page, svc, '/pages/fit')
  await thumb(page, 'Wide').click()
  const v = view(page, 'Wide')
  await expectDrawn(v, RED)
  const size = (el: Locator) => el.evaluate((e) => [e.getBoundingClientRect().width, e.getBoundingClientRect().height] as const)
  // The dialog fades in by a scale: measure once it has settled.
  await anyView(page).evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
  const [width, height] = await size(canvas(v))
  const content = await anyView(page).evaluate((el) => {
    const body = el.firstElementChild as HTMLElement
    const s = getComputedStyle(body)
    return body.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight)
  })
  expect(width).toBeLessThanOrEqual(content)
  // As large as there is room for, in its own shape.
  expect(width).toBeGreaterThan(content - 4)
  expect(width / height).toBeCloseTo(4, 1)

  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Small'), GREEN)
  expect(await size(canvas(view(page, 'Small')))).toEqual([200, 100])

  // The window shrinks under it: the image still fits.
  await page.keyboard.press('ArrowLeft')
  await expectDrawn(view(page, 'Wide'), RED)
  await page.setViewportSize({ width: 390, height: 700 })
  await expect.poll(async () => (await size(canvas(view(page, 'Wide'))))[0]).toBeLessThan(390)
  const [narrow, low] = await size(canvas(view(page, 'Wide')))
  expect(narrow / low).toBeCloseTo(4, 1)
  // Nothing in the view runs off its side.
  expect(await anyView(page).evaluate((el) => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().right <= innerWidth)).toBe(true)
  // Nor does its thumbnail push the option's card out of its question.
  await page.keyboard.press('Escape')
  expect(
    await option(page, 'Wide').evaluate((el) => {
      const inner = (el.closest('.question') as HTMLElement).getBoundingClientRect()
      return el.getBoundingClientRect().right <= inner.right && (el.querySelector('.mockup-thumb') as HTMLElement).getBoundingClientRect().right <= el.getBoundingClientRect().right
    }),
  ).toBe(true)
})

/** An options page of four options, the first with two frames and the fourth with no image. */
async function steppedPage(id: string): Promise<void> {
  const [red, green, blue, gold] = [await image(RED), await image(GREEN), await image(BLUE), await image(GOLD)]
  await publish(svc, id, 'options', 'Layouts', oneQuestion([
    { id: 'a', name: 'Option one', images: [frame(red, 'Red before', 'Before'), frame(gold, 'Gold after', 'After')] },
    { id: 'b', name: 'Option two', images: [frame(green, 'Green')] },
    { id: 'none', name: 'Option bare' },
    { id: 'c', name: 'Option three', images: [frame(blue, 'Blue')] },
  ]))
}

test('full_size_view_steps_options_and_switches_frames', async ({ page }) => {
  await steppedPage('steps')
  await pair(page, svc, '/pages/steps')
  await expect(option(page, 'Option one').locator('.mockup-count')).toHaveText('2 frames')
  await expect(option(page, 'Option two').locator('.mockup-count')).toHaveCount(0)
  await thumb(page, 'Option two').click()
  const live = () => anyView(page).locator('[aria-live="polite"]')
  const caption = () => anyView(page).locator('.mockup-caption')
  await expect(view(page, 'Option two')).toBeVisible()
  await expect(anyView(page).locator('.mockup-place')).toHaveText('2 of 3')
  await expect(press(anyView(page), 'Close')).toBeFocused()

  await page.keyboard.press('ArrowLeft')
  await expectDrawn(view(page, 'Option one'), RED)
  await expect(live()).toHaveText('Option one, 1 of 3')
  await expect(press(anyView(page), 'Before')).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('2')
  await expectDrawn(view(page, 'Option one'), GOLD)
  await expect(press(anyView(page), 'After')).toHaveAttribute('aria-pressed', 'true')
  await expect(press(anyView(page), 'Before')).toHaveAttribute('aria-pressed', 'false')
  await expect(caption()).toHaveText('Gold after')
  // The caption names the image.
  await expect(anyView(page).getByRole('img', { name: 'Gold after', exact: true })).toBeVisible()

  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Option two'), GREEN)
  await expect(live()).toHaveText('Option two, 2 of 3')
  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Option three'), BLUE)
  await expect(live()).toHaveText('Option three, 3 of 3')
  await page.keyboard.press('ArrowRight')
  await expect(view(page, 'Option three')).toBeVisible()
  await expect(live()).toHaveText('Option three, 3 of 3')

  await page.keyboard.press('Escape')
  await expect(anyView(page)).toHaveCount(0)
  await expect(thumb(page, 'Option three')).toBeFocused()
})

test('full_size_view_keeps_focus_in_and_closes_on_the_backdrop', async ({ page }) => {
  await steppedPage('modal')
  await pair(page, svc, '/pages/modal')
  await thumb(page, 'Option two').click()
  // Tab goes round inside, either way.
  const order = ['Previous', 'Pick This', 'Next', 'Close', 'Previous']
  for (const name of order) {
    await page.keyboard.press('Tab')
    expect(await focusedText(page)).toBe(name)
  }
  await page.keyboard.press('Shift+Tab')
  expect(await focusedText(page)).toBe('Close')
  // A press inside, let go on the backdrop, keeps it open; a click there closes it.
  const box = await anyView(page).boundingBox()
  if (!box) throw new Error('no view')
  await page.mouse.move(box.x + 40, box.y + 40)
  await page.mouse.down()
  await page.mouse.move(4, 4)
  await page.mouse.up()
  await expect(anyView(page)).toHaveCount(1)
  await page.mouse.click(4, 4)
  await expect(anyView(page)).toHaveCount(0)
  await expect(thumb(page, 'Option two')).toBeFocused()

  // The finder opens over it and takes the arrow keys and digits as typing.
  await thumb(page, 'Option two').click()
  await page.keyboard.press('ControlOrMeta+K')
  const finder = page.getByRole('combobox', { name: 'Find a page' })
  await expect(finder).toBeFocused()
  await page.keyboard.type('12')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('Tab')
  await expect(finder).toHaveValue('12')
  await expect(anyView(page).locator('h2')).toHaveText('Option two')
  await finder.focus()
  await page.keyboard.press('Escape')
  await expect(finder).toBeHidden()
  await expect(anyView(page).locator('h2')).toHaveText('Option two')
})

test('full_size_view_follows_a_new_version', async ({ page }) => {
  const [red, green, blue] = [await image(RED), await image(GREEN), await image(BLUE)]
  const data = (b: Record<string, unknown>) =>
    oneQuestion([{ id: 'a', name: 'Option one', images: [frame(red, 'Red')] }, { id: 'b', name: 'Option two', ...b }])
  await publish(svc, 'follow', 'options', 'Layouts', data({ images: [frame(green, 'Green')] }))
  await pair(page, svc, '/pages/follow')
  await thumb(page, 'Option two').click()
  await expectDrawn(view(page, 'Option two'), GREEN)
  await expect(press(anyView(page), 'Close')).toBeFocused()

  await publish(svc, 'follow', 'options', 'Layouts', data({ images: [frame(blue, 'Blue')] }))
  await expectDrawn(view(page, 'Option two'), BLUE)
  await expect(anyView(page).locator('.mockup-caption')).toHaveText('Blue')
  await expect(press(anyView(page), 'Close')).toBeFocused()

  await publish(svc, 'follow', 'options', 'Layouts', data({}))
  const gone = anyView(page).locator('.mockup-stage').getByText('This mock-up was removed in a new version.')
  await expect(gone).toBeVisible()
  await expect(view(page, 'Option two').getByRole('button')).toHaveText(['Close'])
  await expect(press(anyView(page), 'Close')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(anyView(page)).toHaveCount(0)
  // Its thumbnail has gone: focus goes to its option instead.
  await expect(page.getByRole('radio', { name: 'Option two' })).toBeFocused()
})

test('full_size_view_outlives_its_question_and_its_page', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const question = { id: 'q', title: 'Which layout?', options: [{ id: 'a', name: 'Option one', images: [frame(red, 'Red')] }, { id: 'b', name: 'Option two', images: [frame(green, 'Green')] }] }
  const plan = (sections: unknown[], questions: unknown[] = [question]) => ({ sections, questions })
  await publish(svc, 'plan', 'plan', 'A Plan', plan([{ heading: 'Layout', body: 'Pick.', questions: ['q'] }]))
  await pair(page, svc, '/pages/plan')
  await thumb(page, 'Option one').click()
  await expectDrawn(view(page, 'Option one'), RED)
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await expect(press(anyView(page), 'Next')).toBeFocused()

  // The question moves to another section, which draws a new card for it: the view is still its.
  await publish(svc, 'plan', 'plan', 'A Plan', plan([
    { heading: 'Background', body: 'New.' },
    { heading: 'Layout', body: 'Pick.', questions: ['q'] },
  ]))
  await expect(page.getByRole('heading', { name: 'Background', includeHidden: true })).toHaveCount(1)
  await expectDrawn(view(page, 'Option one'), RED)
  await expect(press(anyView(page), 'Next')).toBeFocused()
  await page.keyboard.press('Enter')
  await expectDrawn(view(page, 'Option two'), GREEN)
  await press(anyView(page), 'Pick This').click()
  await expect(press(anyView(page), 'Pick This')).toHaveAttribute('aria-pressed', 'true')
  await press(anyView(page), 'Next').focus()

  // The question goes: the view stays, says so, and focus doesn't move.
  await publish(svc, 'plan', 'plan', 'A Plan', plan([{ heading: 'Background', body: 'New.' }], []))
  const gone = anyView(page).locator('.mockup-stage').getByText('This mock-up was removed in a new version.')
  await expect(gone).toBeVisible()
  await expect(press(anyView(page), 'Next')).toBeFocused()
  await expect(press(anyView(page), 'Next')).toHaveAttribute('aria-disabled', 'true')

  // So does the page.
  expect((await cli(svc, 'delete', 'plan', '--session', SESSION)).code).toBe(0)
  await expect(page.getByText('This page was deleted, or never existed.')).toBeVisible()
  await expect(gone).toBeVisible()
  await expect(press(anyView(page), 'Next')).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(press(anyView(page), 'Close')).toBeFocused()
  await expect(anyView(page).getByRole('button')).toHaveText(['Close'])
  await page.keyboard.press('Enter')
  await expect(anyView(page)).toHaveCount(0)
})

const REMOVED = 'This mock-up was removed in a new version.'

test('view_belongs_to_the_card_it_was_opened_from', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const questions = [{ id: 'q', title: 'Which layout?', options: [{ id: 'a', name: 'Option one', images: [frame(red, 'Red')] }, { id: 'b', name: 'Option two', images: [frame(green, 'Green')] }] }]
  // One question listed in two sections: two cards for it.
  const plan = (...lists: string[][]) => ({ sections: lists.map((list, i) => ({ heading: `Part ${i + 1}`, body: 'Text.', questions: list })), questions })
  await publish(svc, 'twice', 'plan', 'Twice', plan(['q'], ['q']))
  await pair(page, svc, '/pages/twice')
  const thumbs = thumb(page, 'Option one')
  await expect(thumbs).toHaveCount(2)
  for (const nth of [0, 1]) {
    await thumbs.nth(nth).click()
    await expectDrawn(view(page, 'Option one'), RED)
    await page.keyboard.press('Escape')
    await expect(thumbs.nth(nth)).toBeFocused()
  }

  // The card it was opened from goes: the view follows the one that is left.
  await thumbs.nth(1).click()
  await publish(svc, 'twice', 'plan', 'Twice', plan(['q'], []))
  await expect(page.locator('.mockup-open')).toHaveCount(2)
  await expectDrawn(view(page, 'Option one'), RED)
  await expect(anyView(page).getByText(REMOVED)).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(thumbs).toBeFocused()
  // And the card that is left still opens it.
  await thumbs.click()
  await expectDrawn(view(page, 'Option one'), RED)
  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Option two'), GREEN)
})

test('view_follows_a_question_moved_up', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const questions = [{ id: 'q', title: 'Which layout?', options: [{ id: 'a', name: 'Option one', images: [frame(red, 'Red')] }, { id: 'b', name: 'Option two', images: [frame(green, 'Green')] }] }]
  const plan = (...lists: string[][]) => ({ sections: lists.map((list, i) => ({ heading: `Part ${i + 1}`, body: 'Text.', questions: list })), questions })
  await publish(svc, 'up', 'plan', 'Up', plan([], ['q']))
  await pair(page, svc, '/pages/up')
  await thumb(page, 'Option one').click()
  await expectDrawn(view(page, 'Option one'), RED)
  // Its new card is drawn before the old one goes.
  await publish(svc, 'up', 'plan', 'Up', plan(['q'], []))
  await expect(page.locator('.plan-section').first().locator('.mockup-open')).toHaveCount(2)
  await expect(page.locator('.plan-section').nth(1).locator('.mockup-open')).toHaveCount(0)
  await expect(anyView(page).getByText(REMOVED)).toHaveCount(0)
  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Option two'), GREEN)
  await page.keyboard.press('Escape')
  await expect(thumb(page, 'Option two')).toBeFocused()
})

test('view_closes_when_the_browser_goes_back', async ({ page }) => {
  await steppedPage('first')
  await publish(svc, 'second', 'options', 'Second Page', oneQuestion([{ id: 'a', name: 'Option nine', images: [frame(await image(GOLD), 'Gold')] }]))
  await pair(page, svc, '/pages/first')
  // From page to page through the finder, so the same page view shows both.
  await page.keyboard.press('ControlOrMeta+K')
  await page.keyboard.type('Second')
  await expect(page.getByRole('dialog', { name: 'Find a page' }).getByRole('option', { name: /Second Page/ })).toBeVisible()
  await page.keyboard.press('Enter')
  await thumb(page, 'Option nine').click()
  await expectDrawn(view(page, 'Option nine'), GOLD)
  await page.goBack()
  await expect(thumb(page, 'Option one')).toHaveCount(1)
  await expect(anyView(page)).toHaveCount(0)
})

test('page_published_again_fetches_its_images_again', async ({ page }) => {
  const data = async () => oneQuestion([{ id: 'a', name: 'Option one', images: [frame(await image(RED), 'Red')] }])
  await publish(svc, 'again', 'options', 'Again', await data())
  let reads = 0
  page.on('request', (r) => {
    if (r.url().includes('/api/pages/again/assets/')) reads += 1
  })
  await pair(page, svc, '/pages/again')
  await expectDrawn(option(page, 'Option one'), RED)
  expect(reads).toBe(1)
  expect((await cli(svc, 'delete', 'again', '--session', SESSION)).code).toBe(0)
  await expect(page.getByText('This page was deleted, or never existed.')).toBeVisible()
  // A page that is gone keeps nothing: the one published in its place starts afresh.
  await publish(svc, 'again', 'options', 'Again', await data())
  await expectDrawn(option(page, 'Option one'), RED)
  expect(reads).toBe(2)
})

test('full_size_view_grows_with_the_window', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 700 })
  await publish(svc, 'grow', 'options', 'Grow', oneQuestion([{ id: 'a', name: 'Wide', images: [frame(await image(RED, 4000, 1000), 'A wide panel')] }]))
  await pair(page, svc, '/pages/grow')
  await thumb(page, 'Wide').click()
  await expectDrawn(view(page, 'Wide'), RED)
  const width = () => canvas(anyView(page)).evaluate((el) => [(el as HTMLCanvasElement).width, (el as HTMLElement).offsetWidth])
  expect((await width())[1]).toBeLessThan(390)
  // Decoded for the small window, it is decoded again for the large one, not left small.
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect.poll(async () => Math.min(...(await width()))).toBeGreaterThan(1000)
})

test('full_size_view_opens_with_its_picture_in_sight', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 400 })
  const blue = await image(BLUE)
  await publish(svc, 'low', 'options', 'Low', oneQuestion([
    { id: 'a', name: 'Option one', images: [frame(await image(RED), 'A long description. '.repeat(24).trim())] },
    { id: 'b', name: 'Option two', images: [frame(blue, 'Another long description. '.repeat(18).trim())] },
  ]))
  let broken = true
  await page.route(`**/api/pages/low/assets/${blue}`, (route) =>
    broken ? route.fulfill({ status: 500, contentType: 'application/json', body: '{"code":"internal","detail":"internal"}' }) : route.continue(),
  )
  await pair(page, svc, '/pages/low')
  await thumb(page, 'Option one').click()
  await expectDrawn(view(page, 'Option one'), RED)
  const body = anyView(page).locator('.mockup-view-body')
  // There is more than fits, and Close is below: it has focus without being scrolled to.
  expect(await body.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeGreaterThan(50)
  await expect(press(anyView(page), 'Close')).toBeFocused()
  expect(await body.evaluate((el) => el.scrollTop)).toBe(0)
  // Nor when Try Again hands its focus to Close.
  await page.keyboard.press('ArrowRight')
  await expect(view(page, 'Option two').getByText("Mock-up didn't load")).toBeVisible()
  broken = false
  await press(anyView(page), 'Try Again').focus()
  await body.evaluate((el) => el.scrollTo(0, 0))
  await page.keyboard.press('Enter')
  await expectDrawn(view(page, 'Option two'), BLUE)
  await expect(press(anyView(page), 'Close')).toBeFocused()
  expect(await body.evaluate((el) => el.scrollTop)).toBe(0)
})

test('pick_this_selects_the_option_from_the_view', async ({ page }) => {
  await steppedPage('choose')
  await pair(page, svc, '/pages/choose')
  await thumb(page, 'Option two').click()
  const pick = press(anyView(page), 'Pick This')
  await expect(pick).toHaveAttribute('aria-pressed', 'false')
  await pick.click()
  await expect(pick).toHaveAttribute('aria-pressed', 'true')
  await expect(anyView(page)).toBeVisible()
  await expect(page.locator('.option input[type=radio]').nth(1)).toBeChecked()
  // Pressed again it stays picked, as a click on a picked card does.
  await pick.click()
  await expect(pick).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('ArrowRight')
  await expect(view(page, 'Option three')).toBeVisible()
  await expect(pick).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.press('Escape')

  const sent = page.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith('/api/pages/choose/answers'))
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  expect((await sent).postDataJSON()).toMatchObject({ kind: 'answer', data: { answers: { q: 'b' } } })
})

test('pick_this_toggles_a_multi_input_as_its_card_does', async ({ page }) => {
  const [red, green, blue] = [await image(RED), await image(GREEN), await image(BLUE)]
  await publish(svc, 'multi', 'blocks', 'Pick Some', {
    blocks: [
      {
        type: 'multi',
        id: 'm',
        label: 'Which ones?',
        max: 2,
        options: [
          { id: 'a', name: 'Alpha', images: [frame(red, 'Red')] },
          { id: 'b', name: 'Beta', images: [frame(green, 'Green')] },
          { id: 'c', name: 'Gamma', images: [frame(blue, 'Blue')] },
        ],
      },
      { type: 'choice', id: 'one', label: 'Which one?', options: [{ id: 'x', name: 'Xi', images: [frame(red, 'Red')] }, { id: 'y', name: 'Psi' }] },
    ],
  })
  await pair(page, svc, '/pages/multi')
  const box = (name: string) => page.locator('.option').filter({ hasText: name }).locator('input[type=checkbox]')
  const tooMany = page.locator('.block-message')
  await thumb(page, 'Alpha').click()
  const pick = press(anyView(page), 'Pick This')
  for (const [name, picked] of [['Alpha', 1], ['Beta', 2], ['Gamma', 3]] as const) {
    await expect(view(page, name)).toBeVisible()
    await pick.click()
    await expect(pick).toHaveAttribute('aria-pressed', 'true')
    await expect(page.locator('.option input[type=checkbox]:checked')).toHaveCount(picked)
    await page.keyboard.press('ArrowRight')
  }
  // One past `max` is said under the input, as when its card is clicked; taking it back clears that.
  await expect(tooMany).toHaveCount(1)
  await pick.click()
  await expect(pick).toHaveAttribute('aria-pressed', 'false')
  await expect(box('Gamma')).not.toBeChecked()
  await expect(tooMany).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(thumb(page, 'Gamma')).toBeFocused()

  await thumb(page, 'Xi').click()
  await press(view(page, 'Xi'), 'Pick This').click()
  await expect(page.locator('.option').filter({ hasText: 'Xi' }).locator('input')).toBeChecked()
})

test('closed_page_still_opens_the_view', async ({ page }) => {
  await steppedPage('shut')
  await pair(page, svc, '/pages/shut')
  await thumb(page, 'Option two').click()
  await press(anyView(page), 'Pick This').focus()
  // Closed by the agent under the view: the focused Pick This stays, unavailable, until focus leaves it.
  await patchState(svc, 'shut', { closed: true })
  await expect(press(anyView(page), 'Pick This')).toHaveAttribute('aria-disabled', 'true')
  await expect(press(anyView(page), 'Pick This')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('.option input:checked')).toHaveCount(0)
  await page.keyboard.press('Tab')
  await expect(press(anyView(page), 'Pick This')).toHaveCount(0)
  await page.keyboard.press('Escape')
  // Its picks are off, and look it; its mock-ups are not.
  await expect(option(page, 'Option one').locator('.option-label')).toHaveCSS('opacity', '0.6')
  await expect(option(page, 'Option one')).toHaveCSS('cursor', 'default')
  for (const radio of await main(page).getByRole('radio').all()) await expect(radio).toBeDisabled()
  await thumb(page, 'Option one').click()
  await expectDrawn(view(page, 'Option one'), RED)
  await expect(anyView(page).getByRole('button')).toHaveText(['Before', 'After', 'Previous', 'Next', 'Close'])
  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Option two'), GREEN)
})

// The closed options page is `closed_page_still_opens_the_view`.
test('pick_this_hidden_when_not_answerable', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const options = (one: string, two: string) => [
    { id: 'a', name: one, images: [frame(red, 'Red')] },
    { id: 'b', name: two, images: [frame(green, 'Green')] },
  ]
  await publish(svc, 'blocks-shut', 'blocks', 'Shut Blocks', {
    blocks: [
      { type: 'choice', id: 'one', label: 'Which one?', options: options('Alpha', 'Beta') },
      { type: 'multi', id: 'some', label: 'Which ones?', options: options('Gamma', 'Delta') },
    ],
  })
  await pair(page, svc, '/pages/blocks-shut')
  for (const [open, closed] of [['Alpha', false], ['Gamma', false], ['Alpha', true], ['Gamma', true]] as const) {
    if (closed) {
      await patchState(svc, 'blocks-shut', { closed: true })
      await expect(page.locator('.option input:enabled')).toHaveCount(0)
    }
    await thumb(page, open).click()
    await expectDrawn(view(page, open), RED)
    await expect(press(anyView(page), 'Pick This')).toHaveCount(closed ? 0 : 1)
    await page.keyboard.press('ArrowRight')
    await expectDrawn(anyView(page), GREEN)
    await expect(press(anyView(page), 'Pick This')).toHaveCount(closed ? 0 : 1)
    await page.keyboard.press('Escape')
  }

  // Read-only while the agent works on your answer.
  await publish(svc, 'sent', 'options', 'Sent', oneQuestion(options('Alpha', 'Beta')))
  await page.goto(`${svc.origin}/pages/sent`)
  await page.getByRole('radio', { name: 'Alpha' }).check()
  await page.getByRole('button', { name: 'Submit Decisions' }).click()
  await expect(page.getByRole('radio', { name: 'Beta' })).toBeDisabled()
  await thumb(page, 'Alpha').click()
  await expectDrawn(view(page, 'Alpha'), RED)
  await expect(anyView(page).getByRole('button')).toHaveText(['Previous', 'Next', 'Close'])
  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Beta'), GREEN)
  await expect(press(anyView(page), 'Pick This')).toHaveCount(0)

  // An ask's choices are another question: never, though the page is open. Nor once it is closed.
  const asks = options('Rename it', 'Drop it').map((o) => ({ ...o, change: 'As shown.', reason: 'It reads better.', ifRejected: 'It stays.' }))
  await publish(svc, 'asks', 'decisions', 'Asks', { asks })
  await page.goto(`${svc.origin}/pages/asks`)
  for (const closed of [false, true]) {
    if (closed) {
      await patchState(svc, 'asks', { closed: true })
      await expect(main(page).getByRole('radio', { name: 'Approve' }).first()).toBeDisabled()
    }
    await thumb(page, 'Rename it').click()
    await expectDrawn(view(page, 'Rename it'), RED)
    await expect(anyView(page).getByRole('button')).toHaveText(['Previous', 'Next', 'Close'])
    await page.keyboard.press('ArrowRight')
    await expectDrawn(view(page, 'Drop it'), GREEN)
    await expect(press(anyView(page), 'Pick This')).toHaveCount(0)
    await page.keyboard.press('Escape')
    await expect(thumb(page, 'Drop it')).toBeFocused()
  }

  // Nor an image block, which has nothing to step to either: the picks beside it aren't its.
  await publish(svc, 'shown', 'blocks', 'Shown', {
    blocks: [
      { type: 'image', images: [frame(green, 'A green panel')] },
      { type: 'choice', id: 'one', label: 'Which one?', options: options('Alpha', 'Beta') },
    ],
  })
  await page.goto(`${svc.origin}/pages/shown`)
  for (const closed of [false, true]) {
    if (closed) {
      await patchState(svc, 'shown', { closed: true })
      await expect(page.locator('.option input:enabled')).toHaveCount(0)
    }
    await thumb(page, 'A green panel').click()
    await expectDrawn(view(page, 'A green panel'), GREEN)
    await expect(anyView(page).getByRole('button')).toHaveText(['Close'])
    await expect(anyView(page).locator('.mockup-place')).toHaveCount(0)
    await page.keyboard.press('ArrowRight')
    await expect(view(page, 'A green panel')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(thumb(page, 'A green panel')).toBeFocused()
  }
})

test('each_image_is_fetched_once_per_page_view', async ({ page }) => {
  const red = await image(RED)
  const images = [frame(red, 'Red')]
  await publish(svc, 'once', 'options', 'Shared', oneQuestion([
    { id: 'a', name: 'Option one', images },
    { id: 'b', name: 'Option two', images },
    { id: 'c', name: 'Option three', images },
  ]))
  const sent: { url: string; header: string | undefined }[] = []
  page.on('request', (r) => {
    if (r.url().includes('/assets/') && r.url().includes('/api/')) sent.push({ url: new URL(r.url()).pathname, header: r.headers()['x-agent-office'] })
  })
  const problems = await watchForScript(page)
  await pair(page, svc, '/pages/once')
  for (const name of ['Option one', 'Option two', 'Option three']) await expectDrawn(option(page, name), RED)
  await thumb(page, 'Option two').click()
  await expectDrawn(view(page, 'Option two'), RED)
  await page.keyboard.press('Escape')
  const once = { url: `/api/pages/once/assets/${red}`, header: '1' }
  expect(sent).toEqual([once])
  // Left and opened again, it is a new view of the page.
  await page.getByRole('link', { name: 'All Pages' }).click()
  await main(page).getByRole('link', { name: 'Shared', exact: true }).first().click()
  await expectDrawn(option(page, 'Option three'), RED)
  expect(sent).toEqual([once, once])
  expect(await problems()).toEqual([])
})

test('replaced_image_is_let_go_and_fetched_again_if_it_returns', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const data = (b: Record<string, unknown>) =>
    oneQuestion([{ id: 'a', name: 'Option one', images: [frame(red, 'Red')] }, { id: 'b', name: 'Option two', ...b }])
  const asked: string[] = []
  page.on('request', (r) => {
    const asset = /\/assets\/([0-9a-f]{64})$/.exec(r.url())?.[1]
    if (asset) asked.push(asset === red ? 'red' : 'green')
  })
  await publish(svc, 'return', 'options', 'Return', data({ images: [frame(green, 'Green')] }))
  await pair(page, svc, '/pages/return')
  await thumb(page, 'Option two').click()
  await expectDrawn(view(page, 'Option two'), GREEN)

  // The view is open on the image that goes, and draws it again when it is back.
  await publish(svc, 'return', 'options', 'Return', data({}))
  await expect(anyView(page).locator('.mockup-stage').getByText(REMOVED)).toBeVisible()
  await expectDrawn(option(page, 'Option one'), RED)
  await publish(svc, 'return', 'options', 'Return', data({ images: [frame(green, 'Green')] }))
  await expectDrawn(view(page, 'Option two'), GREEN)
  await expectDrawn(option(page, 'Option two'), GREEN)
  // The one every version named is drawn from the bytes it has.
  await page.keyboard.press('ArrowLeft')
  await expectDrawn(view(page, 'Option one'), RED)
  expect(asked.filter((a) => a === 'red')).toHaveLength(1)
  expect(asked.filter((a) => a === 'green')).toHaveLength(2)
})

test('missing_image_is_looked_for_again_on_a_new_version', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const data = (summary: string) => ({
    summary,
    ...oneQuestion([{ id: 'a', name: 'Lost', images: [frame(red, 'Red')] }, { id: 'b', name: 'Shaky', images: [frame(green, 'Green')] }]),
  })
  await publish(svc, 'look', 'options', 'Look', data('First version.'))
  let broken = true
  for (const [asset, status, code] of [[red, 404, 'not_found'], [green, 500, 'internal']] as const) {
    await page.route(`**/api/pages/look/assets/${asset}`, (route) =>
      broken ? route.fulfill({ status, contentType: 'application/json', body: JSON.stringify({ code, detail: code }) }) : route.continue(),
    )
  }
  await pair(page, svc, '/pages/look')
  await expect(option(page, 'Lost').getByText('Mock-up no longer kept')).toBeVisible()
  await expect(option(page, 'Shaky').getByText("Mock-up didn't load")).toBeVisible()
  broken = false
  await publish(svc, 'look', 'options', 'Look', data('Second version.'))
  await expect(main(page).getByText('Second version.')).toBeVisible()
  await expectDrawn(option(page, 'Lost'), RED)
  await expect(option(page, 'Lost').getByText('Mock-up no longer kept')).toHaveCount(0)
  await expect(thumb(page, 'Lost')).toBeEnabled()
  // One that failed still waits for Try Again.
  await expect(option(page, 'Shaky').getByRole('button', { name: 'Try Again' })).toBeVisible()
})

/** A page whose first image draws, whose second answers 404, and whose third fails with a 500 until `mend` is called. */
async function troubledPage(page: Page, id: string): Promise<{ mend: () => void; asked: () => number }> {
  const [red, green, blue] = [await image(RED), await image(GREEN), await image(BLUE)]
  await publish(svc, id, 'options', 'Troubled', oneQuestion([
    { id: 'a', name: 'Fine', images: [frame(red, 'Red')] },
    { id: 'b', name: 'Lost', images: [frame(green, 'A <b>green</b> panel')] },
    { id: 'c', name: 'Shaky', images: [frame(blue, 'Blue')] },
  ]))
  let broken = true
  let asked = 0
  const refuse = (status: number, code: string) => ({ status, contentType: 'application/json', body: JSON.stringify({ code, detail: code }) })
  await page.route(`**/api/pages/${id}/assets/${green}`, (route) => route.fulfill(refuse(404, 'not_found')))
  await page.route(`**/api/pages/${id}/assets/${blue}`, (route) => {
    asked += 1
    return broken ? route.fulfill(refuse(500, 'internal')) : route.continue()
  })
  return { mend: () => (broken = false), asked: () => asked }
}

test('missing_or_failing_image_says_so', async ({ page }) => {
  const { mend, asked } = await troubledPage(page, 'trouble')
  await pair(page, svc, '/pages/trouble')
  const lost = option(page, 'Lost')
  await expect(lost.getByText('Mock-up no longer kept')).toBeVisible()
  await expect(lost.locator('.mockup-status')).toContainText('A <b>green</b> panel')
  await expect(thumb(page, 'Lost')).toBeDisabled()
  await expect(lost.getByRole('button', { name: 'Try Again' })).toHaveCount(0)

  const shaky = option(page, 'Shaky')
  await expect(shaky.getByText("Mock-up didn't load")).toBeVisible()
  expect(asked()).toBe(1)
  mend()
  await shaky.getByRole('button', { name: 'Try Again' }).click()
  await expectDrawn(shaky, BLUE)
  expect(asked()).toBe(2)
  await expect(shaky.getByText("Mock-up didn't load")).toHaveCount(0)
  // Try Again went with the failure: focus is on the thumbnail, and nothing was picked.
  await expect(thumb(page, 'Shaky')).toBeFocused()
  await lost.getByText('Mock-up no longer kept').click({ force: true })
  await expect(page.locator('.option input:checked')).toHaveCount(0)

  // In the view a lost image says so too, over its caption.
  await thumb(page, 'Fine').click()
  await page.keyboard.press('ArrowRight')
  await expect(view(page, 'Lost').getByText('Mock-up no longer kept')).toBeVisible()
  await expect(anyView(page).locator('.mockup-caption')).toHaveText('A <b>green</b> panel')
  // Its thumbnail can't take focus: its option does.
  await page.keyboard.press('Escape')
  await expect(page.getByRole('radio', { name: 'Lost' })).toBeFocused()
})

test('mockup_interface_text_is_marked', async ({ page }) => {
  await hook(svc, SESSION, 'start')
  await troubledPage(page, 'marked')
  await pair(page, svc, '/pages/marked')
  await expectDrawn(option(page, 'Fine'), RED)
  await expect(page.getByText("Mock-up didn't load")).toBeVisible()
  await expect(page.getByText('Mock-up no longer kept')).toBeVisible()

  /** The texts under `root` in no marked element, trimmed. */
  const unmarked = (root: Locator) =>
    root.evaluate((el) => {
      const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
      const found: string[] = []
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const text = (n.nodeValue ?? '').trim()
        if (text !== '' && !n.parentElement?.closest('[data-ao-ui]')) found.push(text)
      }
      return found
    })
  const marked = async (el: Locator) => expect(await el.evaluate((e) => e.closest('[data-ao-ui]') !== null)).toBe(true)

  // The page: the hidden `alt` copies, both status texts and Try Again. A lost image's `alt`, drawn as text, is the agent's.
  const thumbs = page.locator('.mockup-thumb')
  await expect(thumbs).toHaveCount(3)
  expect(await unmarked(thumbs.nth(0))).toEqual([])
  expect(await unmarked(thumbs.nth(1))).toEqual(['A <b>green</b> panel'])
  expect(await unmarked(thumbs.nth(2))).toEqual([])
  await marked(page.getByRole('button', { name: 'Try Again' }))

  // The view, stepped: all but its heading and its caption.
  await thumb(page, 'Fine').click()
  await expect(view(page, 'Fine')).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await expect(view(page, 'Lost').getByText('Mock-up no longer kept')).toBeVisible()
  expect(await unmarked(anyView(page))).toEqual(['Lost', 'A <b>green</b> panel'])
  await page.keyboard.press('ArrowRight')
  await expect(view(page, 'Shaky').getByText("Mock-up didn't load")).toBeVisible()
  expect(await unmarked(anyView(page))).toEqual(['Shaky', 'Blue'])
  for (const name of ['Previous', 'Pick This', 'Next', 'Close', 'Try Again']) await marked(press(anyView(page), name))
  await page.keyboard.press('Escape')

  // A frame count and frame buttons.
  await steppedPage('framed')
  await page.goto(`${svc.origin}/pages/framed`)
  await marked(option(page, 'Option one').getByText('2 frames', { exact: true }))
  await thumb(page, 'Option one').click()
  for (const name of ['Before', 'After']) await marked(press(anyView(page), name))
  await page.keyboard.press('Escape')

  // A cover's label and place, seen and read out.
  const [red, gold] = [await image(RED), await image(GOLD)]
  await publish(svc, 'covered', 'options', 'Covered', oneQuestion([{ id: 'a', name: 'Option one', images: [frame(red, 'Red', 'Before'), cover(gold, 'Gold', 'After')] }]))
  await page.goto(`${svc.origin}/pages/covered`)
  await expect(option(page, 'Option one').getByText('After', { exact: true })).toBeVisible()
  await marked(option(page, 'Option one').getByText('After', { exact: true }))
  expect(await unmarked(option(page, 'Option one').locator('.mockup-thumb'))).toEqual([])

  // An image block: its frame buttons and the hidden `alt` copy are marked, its caption is the agent's.
  await publish(svc, 'captioned', 'blocks', 'Captioned', {
    blocks: [{ type: 'image', caption: 'The agent wrote this', images: [frame(red, 'Red', 'Before'), frame(gold, 'Gold', 'After')] }],
  })
  await page.goto(`${svc.origin}/pages/captioned`)
  const figure = page.locator('.block[data-type="image"]')
  await expectDrawn(figure, RED)
  expect(await unmarked(figure)).toEqual(['The agent wrote this'])
  for (const name of ['Before', 'After']) await marked(press(figure, name))

  // The finder's preview.
  await page.keyboard.press('ControlOrMeta+K')
  await page.keyboard.type('Troubled')
  const pane = page.getByRole('dialog', { name: 'Find a page' }).locator('.preview-canvas')
  await expect(pane.getByText('Mock-up', { exact: true })).toHaveCount(3)
  for (const word of await pane.getByText('Mock-up', { exact: true }).all()) await marked(word)
})

test('card_shows_its_cover_and_the_view_opens_on_the_first_frame', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const images = [frame(red, 'A red panel', 'Before'), cover(green, 'A green panel', 'After')]
  await publish(svc, 'cover-option', 'options', 'Options', oneQuestion([{ id: 'a', name: 'Shown', images }, { id: 'b', name: 'Also shown', images }]))
  await publish(svc, 'cover-ask', 'decisions', 'Asks', {
    asks: ['Shown', 'Also shown'].map((name, i) => ({ id: `a${i}`, name, change: 'As shown.', reason: 'It reads better.', ifRejected: 'It stays.', images })),
  })
  await pair(page, svc, '/')
  for (const id of ['cover-option', 'cover-ask']) {
    await page.goto(`${svc.origin}/pages/${id}`)
    await expectDrawn(thumb(page, 'Shown'), GREEN)
    await thumb(page, 'Shown').click()
    // Before first, whichever the card shows, on opening and on stepping.
    for (const name of ['Shown', 'Also shown']) {
      await expectDrawn(view(page, name), RED)
      await expect(press(anyView(page), 'Before')).toHaveAttribute('aria-pressed', 'true')
      await expect(anyView(page).locator('.mockup-frames').getByRole('button')).toHaveText(['Before', 'After'])
      await page.keyboard.press('2')
      await expectDrawn(view(page, name), GREEN)
      await expect(press(anyView(page), 'After')).toHaveAttribute('aria-pressed', 'true')
      await page.keyboard.press('ArrowRight')
    }
  }
})

test('thumbnail_is_described_by_its_cover', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  await publish(svc, 'named', 'options', 'Named', oneQuestion([
    { id: 'a', name: 'Option one', images: [frame(red, 'A red panel', 'Before'), cover(green, 'A green panel', 'After')] },
  ]))
  await pair(page, svc, '/pages/named')
  const corner = option(page, 'Option one').locator('.mockup-count')
  await expect(corner).toHaveText('After, 2 of 2')
  await expect(corner).toBeVisible()
  await expect(thumb(page, 'Option one')).toHaveAccessibleDescription('A green panel After, 2 of 2')
  // It lies over the thumbnail: a press on it is a press on the thumbnail.
  const box = (await corner.boundingBox())!
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
  await expect(view(page, 'Option one')).toBeVisible()
})

test('long_cover_label_is_cut_short_in_the_thumbnail', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 700 })
  const [red, green] = [await image(RED), await image(GREEN)]
  await publish(svc, 'long', 'options', 'Long', oneQuestion([
    { id: 'a', name: 'Option one', images: [frame(red, 'Red', 'Before'), cover(green, 'Green', 'W'.repeat(40))] },
    { id: 'b', name: 'Option two', images: [frame(red, 'Red', 'Before'), cover(green, 'Green', 'After')] },
  ]))
  await pair(page, svc, '/pages/long')
  await expectDrawn(option(page, 'Option one'), GREEN)
  const corner = (name: string) =>
    option(page, name).locator('.mockup-thumb').evaluate((el) => {
      const words = el.querySelector('.mockup-count')!
      const [label, place] = [...words.children] as HTMLElement[]
      const [box, outer, end] = [words, el, place!].map((e) => e.getBoundingClientRect()) as [DOMRect, DOMRect, DOMRect]
      return {
        inside: box.left >= outer.left && box.right <= outer.right && box.top >= outer.top && box.bottom <= outer.bottom,
        height: box.height,
        cut: label!.scrollWidth > label!.clientWidth,
        ellipsis: getComputedStyle(label!).textOverflow,
        place: place!.textContent,
        placeWhole: place!.scrollWidth <= place!.offsetWidth && end.right <= box.right && end.left >= label!.getBoundingClientRect().right,
      }
    })
  const short = await corner('Option two')
  expect(short).toMatchObject({ inside: true, cut: false, placeWhole: true })
  // As high as the short one: still on one line.
  expect(await corner('Option one')).toEqual({ inside: true, height: short.height, cut: true, ellipsis: 'ellipsis', place: ', 2 of 2', placeWhole: true })
})

test('new_frame_order_or_cover_keeps_your_pick', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const [before, after] = [frame(red, 'A red panel', 'Before'), frame(green, 'A green panel', 'After')]
  const data = (images: unknown[]) => oneQuestion([{ id: 'a', name: 'Option one', images }, { id: 'b', name: 'Option two' }])
  await publish(svc, 'reorder', 'options', 'Reorder', data([after, before]))
  await pair(page, svc, '/pages/reorder')
  await page.getByRole('radio', { name: 'Option one' }).check()
  const corner = option(page, 'Option one').locator('.mockup-count')
  await expect(corner).toHaveText('2 frames')

  await publish(svc, 'reorder', 'options', 'Reorder', data([before, cover(green, 'A green panel', 'After')]))
  await expect(corner).toHaveText('After, 2 of 2')
  await expectDrawn(option(page, 'Option one'), GREEN)
  await expect(page.getByRole('radio', { name: 'Option one' })).toBeChecked()
  await expect(main(page).locator('.mark, .mark-changed, .mark-new')).toHaveCount(0)

  // Another word of the same frame is a change, as ever.
  await publish(svc, 'reorder', 'options', 'Reorder', data([before, cover(green, 'Another panel', 'After')]))
  await expect(main(page).locator('.question.mark-changed')).toHaveCount(1)
  await expect(page.getByRole('radio', { name: 'Option one' })).not.toBeChecked()
})

/** 32-bit FNV-1a, as staged work's prints are made. */
function fnv1a(text: string): string {
  let hash = 0x811c9dc5
  for (const byte of Buffer.from(text)) hash = Math.imul(hash ^ byte, 0x01000193)
  return (hash >>> 0).toString(16).padStart(8, '0')
}

test('work_saved_before_frame_order_was_ignored_survives_a_later_order', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const [now, later] = [frame(red, 'A red panel', 'Now'), frame(green, 'A green panel', 'Later')]
  const data = (images: unknown[]) => oneQuestion([{ id: 'a', name: 'Option one', images }])
  await publish(svc, 'older', 'options', 'Older', data([now, later]))
  await pair(page, svc, '/')
  // The question as the UI hashed it before the rule: keys sorted, defaults applied, frames as listed.
  const images = [now, later].map(({ asset, alt, label }) => ({ alt, asset, label }))
  const option1 = { cons: [], id: 'a', images, name: 'Option one', pros: [], recommended: false }
  const print = fnv1a(JSON.stringify({ id: 'q', optional: false, options: [option1], other: true, title: 'Which layout?' }))
  const created = ((await socket(svc, 'GET', '/pages/older')).body as { created_ms: number }).created_ms
  const work = { type: 'options', version: 1, prints: { 'q:q': print }, values: { 'q:q': 'a' }, other: {}, notes: {}, verdicts: {}, drafts: {}, created }
  await page.evaluate((work) => localStorage.setItem('ao:staged:older', JSON.stringify(work)), work)
  const stored = () => page.evaluate(() => JSON.parse(localStorage.getItem('ao:staged:older') ?? 'null') as { version: number; values: Record<string, string> } | null)

  await page.goto(`${svc.origin}/pages/older`)
  await expectDrawn(option(page, 'Option one'), RED)
  await expect(page.getByRole('radio', { name: 'Option one' })).toBeChecked()
  await publish(svc, 'older', 'options', 'Older', data([later, now]))
  await expectDrawn(option(page, 'Option one'), GREEN)
  await expect(page.getByRole('radio', { name: 'Option one' })).toBeChecked()
  await expect(main(page).locator('.mark, .mark-changed, .mark-new')).toHaveCount(0)
  await expect.poll(stored).toMatchObject({ version: 2, values: { 'q:q': 'a' } })
  await page.reload()
  await expect(page.getByRole('radio', { name: 'Option one' })).toBeChecked()
})

/** An element's width on screen. */
const widthOf = (el: Locator) => el.evaluate((e) => e.getBoundingClientRect().width)
const imageBlock = (page: Page, nth = 0) => page.locator('.block[data-type="image"]').nth(nth)

test('thumbnails_draw_on_options_asks_and_block_inputs', async ({ page }) => {
  const [red, green, blue] = [await image(RED), await image(GREEN), await image(BLUE)]
  const three = [frame(red, 'Red', 'Before'), frame(green, 'Green', 'After'), frame(blue, 'Blue', 'Hover')]
  /** One item with three frames, one with one, and two with none. */
  const items = (more: Record<string, unknown> = {}) => [
    { id: 'a', name: 'Many', images: three, ...more },
    { id: 'b', name: 'Single', images: [frame(green, 'Green')], ...more },
    { id: 'c', name: 'Bare', ...more },
    // The service keeps `images: null` as sent.
    { id: 'd', name: 'Null', images: null, ...more },
  ]
  const questions = [{ id: 'q', title: 'Which layout?', other: false, options: items() }]
  const pages = [
    ['on-options', 'options', { questions }, '.option', 1],
    ['on-plan', 'plan', { sections: [{ heading: 'Layout', body: 'Pick.', questions: ['q'] }], questions }, '.option', 1],
    ['on-asks', 'decisions', { asks: items({ change: 'As shown.', reason: 'It reads better.', ifRejected: 'It stays.' }) }, '.ask', 1],
    [
      'on-blocks',
      'blocks',
      {
        blocks: [
          { type: 'choice', id: 'one', label: 'One', options: items() },
          { type: 'multi', id: 'some', label: 'Some', options: items() },
        ],
      },
      '.option',
      2,
    ],
  ] as const
  await pair(page, svc, '/')
  for (const [id, type, data, card, lists] of pages) {
    await publish(svc, id, type, `Page ${id}`, data)
    await page.goto(`${svc.origin}/pages/${id}`)
    const cards = main(page).locator(card)
    await expect(cards).toHaveCount(4 * lists)
    for (let list = 0; list < lists; list++) {
      const at = (i: number) => cards.nth(4 * list + i)
      await expectDrawn(at(0), RED)
      await expect(at(0).getByText('3 frames', { exact: true })).toBeVisible()
      await expectDrawn(at(1), GREEN)
      await expect(at(1).locator('.mockup-count')).toHaveCount(0)
      for (const bare of [2, 3]) await expect(at(bare).locator('canvas, .mockup-thumb, .mockup-open')).toHaveCount(0)
      // Under the heading line, above the rest.
      expect(await at(0).evaluate((el) => el.children[1]?.className)).toBe('mockup-thumb')
    }
    // Still stacked, one above the other.
    const boxes = await cards.evaluateAll((els) => els.map((e) => e.getBoundingClientRect()).map((r) => ({ left: r.left, top: r.top, bottom: r.bottom })))
    boxes.slice(1).forEach((b, i) => {
      expect(b.top, id).toBeGreaterThanOrEqual(boxes[i]!.bottom)
      expect(b.left, id).toBe(boxes[i]!.left)
    })
  }
})

test('ask_thumbnail_opens_the_view_without_deciding', async ({ page }) => {
  const [red, green, blue] = [await image(RED), await image(GREEN), await image(BLUE)]
  const why = { reason: 'It reads better.', ifRejected: 'It stays.' }
  await publish(svc, 'asks', 'decisions', 'Asks', {
    asks: [
      { id: 'a', name: 'Rename it', change: 'One.', ...why, images: [frame(red, 'Red')] },
      { id: 'b', name: 'Leave it', change: 'Two.', ...why },
      { id: 'c', name: 'Drop it', change: 'Three.', ...why, images: [frame(green, 'Green')] },
      {
        id: 'd',
        name: 'Lose it',
        change: 'Four.',
        choices: [{ name: 'Hide It', effect: 'It is one click away.' }, { name: 'Drop It All', effect: 'It is gone.' }],
        images: [frame(blue, 'Blue')],
      },
    ],
  })
  await page.route(`**/api/pages/asks/assets/${blue}`, (route) => route.fulfill({ status: 404, contentType: 'application/json', body: '{"code":"not_found","detail":"not_found"}' }))
  await pair(page, svc, '/pages/asks')
  const ask = (name: string) => main(page).locator('.ask').filter({ has: page.getByRole('heading', { name, exact: true, includeHidden: true }) })
  await ask('Rename it').getByRole('radio', { name: 'Reject' }).check()
  await expect(thumb(page, 'Rename it')).toHaveAccessibleDescription('Red')
  await thumb(page, 'Rename it').click()
  await expectDrawn(view(page, 'Rename it'), RED)
  await expect(anyView(page).locator('.mockup-place')).toHaveText('1 of 3')
  // The ask with no mock-up is stepped over.
  await page.keyboard.press('ArrowRight')
  await expectDrawn(view(page, 'Drop it'), GREEN)
  await expect(anyView(page).locator('[aria-live="polite"]')).toHaveText('Drop it, 2 of 3')
  await page.keyboard.press('Escape')
  await expect(thumb(page, 'Drop it')).toBeFocused()
  // Nothing decided but what you decided.
  await expect(main(page).locator('.ask input:checked')).toHaveCount(1)
  await expect(ask('Rename it').getByRole('radio', { name: 'Reject' })).toBeChecked()

  // A lost thumbnail can't take focus: its ask's first choice does, undecided still.
  await expect(thumb(page, 'Lose it')).toBeDisabled()
  await thumb(page, 'Drop it').click()
  await page.keyboard.press('ArrowRight')
  await expect(view(page, 'Lose it').getByText('Mock-up no longer kept')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(ask('Lose it').getByRole('radio', { name: 'Hide It' })).toBeFocused()
  await expect(main(page).locator('.ask input:checked')).toHaveCount(1)
})

test('image_block_draws_with_caption_and_frames', async ({ page }) => {
  const [red, gold, green] = [await image(RED, 4000, 1000), await image(GOLD, 200, 100), await image(GREEN, 200, 100)]
  await publish(svc, 'figure', 'blocks', 'Figures', {
    blocks: [
      { type: 'image', caption: '<b>x</b>', images: [frame(red, 'A red panel', 'Before'), frame(gold, 'A gold panel', 'After')] },
      { type: 'image', images: [frame(green, 'A <i>green</i> panel')] },
    ],
  })
  const problems = await watchForScript(page)
  await pair(page, svc, '/pages/figure')
  const [first, second] = [imageBlock(page, 0), imageBlock(page, 1)]
  const enlarge = thumb(page, '<b>x</b>')

  // Its first frame, as wide as the column within its 1 px edge, in its own shape.
  await expectDrawn(first, RED)
  const column = await widthOf(first)
  expect(column).toBeGreaterThan(400)
  expect(await widthOf(canvas(first))).toBe(column - 2)
  const drawn = await canvas(first).evaluate((el) => [el.getBoundingClientRect().width, el.getBoundingClientRect().height] as const)
  expect(drawn[0] / drawn[1]).toBeCloseTo(4, 1)
  await expect(first.getByText('<b>x</b>', { exact: true })).toBeVisible()
  await expect(first.locator('b')).toHaveCount(0)
  await expect(first.locator('.mockup-count')).toHaveCount(0)
  await expect(enlarge).toHaveAccessibleDescription('A red panel')
  await expect(press(first, 'Before')).toHaveAttribute('aria-pressed', 'true')
  await expect(press(first, 'After')).toHaveAttribute('aria-pressed', 'false')

  // The second frame, no wider than itself, and described as itself; the block's name stays.
  await press(first, 'After').click()
  await expectDrawn(first, GOLD)
  expect(await widthOf(canvas(first))).toBe(200)
  await expect(press(first, 'After')).toHaveAttribute('aria-pressed', 'true')
  await expect(press(first, 'Before')).toHaveAttribute('aria-pressed', 'false')
  await expect(press(first, 'After')).toBeFocused()
  await expect(enlarge).toHaveAccessibleDescription('A gold panel')

  // Full size, on its first frame as every item opens; what it shows and what the page shows are apart.
  await enlarge.click()
  await expectDrawn(view(page, '<b>x</b>'), RED)
  await expect(anyView(page).locator('h2')).toHaveText('<b>x</b>')
  await expect(anyView(page).locator('b')).toHaveCount(0)
  await expect(anyView(page).getByRole('button')).toHaveText(['Before', 'After', 'Close'])
  await expect(press(anyView(page), 'Before')).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('ArrowRight')
  await expect(view(page, '<b>x</b>')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(enlarge).toBeFocused()
  await expect(press(first, 'After')).toHaveAttribute('aria-pressed', 'true')

  // No caption: named by its first frame's `alt`, with no caption drawn and no frame buttons.
  await expectDrawn(second, GREEN)
  expect(await widthOf(canvas(second))).toBe(200)
  // A picture lower than 12 rem still has a box that tall.
  expect((await second.locator('.mockup-open').boundingBox())?.height).toBe(192)
  await expect(second.locator('figcaption')).toHaveCount(0)
  await expect(second.getByRole('button')).toHaveCount(1)
  await thumb(page, 'A <i>green</i> panel').click()
  await expectDrawn(view(page, 'A <i>green</i> panel'), GREEN)
  await expect(anyView(page).locator('i')).toHaveCount(0)
  expect(await problems()).toEqual([])
})

test('image_block_follows_the_column_and_holds_its_height', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 })
  const [red, gold] = [await image(RED, 2000, 1500), await image(GOLD, 2000, 1500)]
  const images = [frame(red, 'Red', 'Before'), frame(gold, 'Gold', 'After')]
  await publish(svc, 'column', 'blocks', 'Column', { blocks: [{ type: 'image', images }] })
  let release = () => {}
  const held = new Promise<void>((resolve) => (release = resolve))
  await page.route(`**/api/pages/column/assets/${gold}`, async (route) => {
    await held
    await route.continue()
  })
  await pair(page, svc, '/pages/column')
  const block = imageBlock(page)
  await expectDrawn(block, RED)
  const pixels = () => canvas(block).evaluate((el) => (el as HTMLCanvasElement).width)
  const narrow = await pixels()
  expect(narrow).toBeLessThan(390)
  // Nothing of it runs off its side.
  expect(await block.evaluate((el) => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().right <= innerWidth)).toBe(true)

  // A frame still on its way keeps the room the last one had, so the buttons under it don't jump.
  const top = async () => (await press(block, 'After').boundingBox())?.y
  const before = await top()
  await press(block, 'After').click()
  await expect(canvas(block)).toHaveAttribute('data-ao-mockup', 'loading')
  expect(await top()).toBe(before)
  release()
  await expectDrawn(block, GOLD)
  expect(await top()).toBe(before)
  // With no caption it is still named by its first frame, and described by the one shown.
  await expect(thumb(page, 'Red')).toHaveAccessibleDescription('Gold')

  // Decoded for the narrow column, it is decoded again for a wide one.
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect.poll(pixels).toBeGreaterThan(narrow + 200)
  expect(await widthOf(canvas(block))).toBe((await widthOf(block)) - 2)
  // The held room goes with the wait: switched while wide, the picture still sets the height once narrow.
  await press(block, 'Before').click()
  await expectDrawn(block, RED)
  await page.setViewportSize({ width: 390, height: 800 })
  await expect.poll(pixels).toBe(narrow)
  const [box, picture] = [await block.locator('.mockup-open').boundingBox(), await canvas(block).boundingBox()]
  expect(box!.height).toBe(picture!.height + 2)
})

test('image_blocks_keep_apart_in_groups_and_behind_a_condition', async ({ page }) => {
  const [red, green, blue, gold] = [await image(RED), await image(GREEN), await image(BLUE), await image(GOLD)]
  // None has an id. The same `alt` twice, so only what is drawn tells them apart.
  await publish(svc, 'apart', 'blocks', 'Apart', {
    blocks: [
      { type: 'image', images: [frame(red, 'A panel')] },
      { type: 'image', images: [frame(green, 'A panel')] },
      { type: 'group', title: 'More', folded: true, blocks: [{ type: 'image', images: [frame(blue, 'A panel')] }] },
      { type: 'toggle', id: 'extra', label: 'Show the last?' },
      { type: 'image', images: [frame(gold, 'A panel')], showIf: { input: 'extra', equals: true } },
    ],
  })
  await pair(page, svc, '/pages/apart')
  const thumbs = page.locator('.mockup-open')
  const opens = async (nth: number, colour: Rgba) => {
    await expectDrawn(thumbs.nth(nth), colour)
    await thumbs.nth(nth).click()
    await expectDrawn(anyView(page), colour)
    await expect(anyView(page).getByRole('button')).toHaveText(['Close'])
    await page.keyboard.press('Escape')
    await expect(thumbs.nth(nth)).toBeFocused()
  }
  await expect(imageBlock(page, 2)).toBeHidden()
  await expect(canvas(imageBlock(page, 2))).toHaveCount(0)
  await opens(0, RED)
  await opens(1, GREEN)
  // In a folded group it had no width to draw at, so nothing was drawn until you open it.
  await page.getByRole('button', { name: 'More', exact: true }).click()
  await opens(2, BLUE)
  expect(await widthOf(canvas(thumbs.nth(2)))).toBe(60)
  await expect(thumbs).toHaveCount(3)
  await page.getByRole('checkbox', { name: 'Show the last?' }).check()
  await opens(3, GOLD)
  await opens(0, RED)
})

test('image_block_view_follows_its_block', async ({ page }) => {
  const [red, green, blue, gold] = [await image(RED), await image(GREEN), await image(BLUE), await image(GOLD)]
  const shot = { type: 'image', id: 'shot', caption: 'The shot', images: [frame(red, 'Red', 'Before'), frame(gold, 'Gold', 'After')] }
  const plain = { type: 'image', images: [frame(green, 'Green')] }
  await publish(svc, 'moves', 'blocks', 'Moves', { blocks: [shot, plain] })
  await pair(page, svc, '/pages/moves')
  await thumb(page, 'The shot').click()
  await page.keyboard.press('2')
  await expectDrawn(view(page, 'The shot'), GOLD)

  // Its block moves down, then into a group: the view stays with it, on the frame you chose.
  await publish(svc, 'moves', 'blocks', 'Moves', { blocks: [plain, shot] })
  await expect(page.locator('.block').nth(1).locator('figcaption')).toHaveText('The shot')
  await expectDrawn(view(page, 'The shot'), GOLD)
  await publish(svc, 'moves', 'blocks', 'Moves', { blocks: [plain, { type: 'group', id: 'g', title: 'Group', blocks: [shot] }] })
  await expect(page.locator('.block-group figcaption')).toHaveText('The shot')
  await expectDrawn(view(page, 'The shot'), GOLD)
  await expect(anyView(page).getByText(REMOVED)).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(thumb(page, 'The shot')).toBeFocused()

  // On the page, a frame you chose stays while its label does, wherever it moves in the list.
  const block = page.locator('.block-group .block[data-type="image"]')
  await press(block, 'After').click()
  await expectDrawn(block, GOLD)
  const framed = (images: unknown[]) => ({ blocks: [plain, { type: 'group', id: 'g', title: 'Group', blocks: [{ ...shot, images }] }] })
  await publish(svc, 'moves', 'blocks', 'Moves', framed([frame(blue, 'Blue', 'After'), frame(red, 'Red', 'Before')]))
  await expectDrawn(block, BLUE)
  await expect(press(block, 'After')).toHaveAttribute('aria-pressed', 'true')
  await publish(svc, 'moves', 'blocks', 'Moves', framed([frame(red, 'Red', 'Before'), frame(green, 'Green', 'Hover')]))
  await expectDrawn(block, RED)
  await expect(press(block, 'Before')).toHaveAttribute('aria-pressed', 'true')

  // The block goes while you look.
  await thumb(page, 'The shot').click()
  await publish(svc, 'moves', 'blocks', 'Moves', { blocks: [plain] })
  await expect(anyView(page).locator('.mockup-stage').getByText(REMOVED)).toBeVisible()
  await expect(anyView(page).getByRole('button')).toHaveText(['Close'])
  await expect(anyView(page).locator('h2')).toHaveText('The shot')
})

test('image_block_says_when_it_cannot_be_drawn', async ({ page }) => {
  const [red, green, blue] = [await image(RED), await image(GREEN), await image(BLUE)]
  await publish(svc, 'woe', 'blocks', 'Woe', {
    blocks: [
      { type: 'image', caption: 'Lost', images: [frame(green, 'A <b>green</b> panel', 'Before'), frame(red, 'Red', 'After')] },
      { type: 'image', caption: 'Shaky', images: [frame(blue, 'Blue')] },
    ],
  })
  let broken = true
  await page.route(`**/api/pages/woe/assets/${green}`, (route) => route.fulfill({ status: 404, contentType: 'application/json', body: '{"code":"not_found","detail":"not_found"}' }))
  await page.route(`**/api/pages/woe/assets/${blue}`, (route) =>
    broken ? route.fulfill({ status: 500, contentType: 'application/json', body: '{"code":"internal","detail":"internal"}' }) : route.continue(),
  )
  await pair(page, svc, '/pages/woe')
  const [lost, shaky] = [imageBlock(page, 0), imageBlock(page, 1)]
  await expect(lost.getByText('Mock-up no longer kept')).toBeVisible()
  await expect(lost.locator('.mockup-status')).toContainText('A <b>green</b> panel')
  await expect(thumb(page, 'Lost')).toBeDisabled()
  // Its other frame is still there.
  await press(lost, 'After').click()
  await expectDrawn(lost, RED)
  await expect(thumb(page, 'Lost')).toBeEnabled()
  await expect(lost.getByText('Mock-up no longer kept')).toHaveCount(0)

  await expect(shaky.getByText("Mock-up didn't load")).toBeVisible()
  broken = false
  await shaky.getByRole('button', { name: 'Try Again' }).click()
  await expectDrawn(shaky, BLUE)
  await expect(thumb(page, 'Shaky')).toBeFocused()
})

test('mockup_pages_report_no_csp_violation', async ({ page }) => {
  const [red, gold] = [await image(RED), await image(GOLD)]
  const images = [frame(red, 'Red', 'Before'), frame(gold, 'Gold', 'After')]
  await publish(svc, 'csp-options', 'options', 'Options', oneQuestion([{ id: 'a', name: 'Shown', images }]))
  await publish(svc, 'csp-asks', 'decisions', 'Asks', { asks: [{ id: 'a', name: 'Shown', change: 'x', reason: 'y', ifRejected: 'z', images }] })
  await publish(svc, 'csp-blocks', 'blocks', 'Blocks', {
    blocks: [
      { type: 'image', caption: 'Shown', images },
      { type: 'choice', id: 'c', label: 'C', options: [{ id: 'a', name: 'Alpha', images }] },
    ],
  })
  // Violations land here as events, and as errors in the console.
  const problems = await watchForScript(page)
  await pair(page, svc, '/')
  for (const [id, drawn] of [['csp-options', 1], ['csp-asks', 1], ['csp-blocks', 2]] as const) {
    const shell = await page.goto(`${svc.origin}/pages/${id}`)
    expect(shell?.headers()['content-security-policy']).toBe(CSP)
    await expect(main(page).locator('canvas[data-ao-mockup="drawn"]')).toHaveCount(drawn)
    await expectDrawn(thumb(page, 'Shown'), RED)
    await thumb(page, 'Shown').click()
    await expectDrawn(view(page, 'Shown'), RED)
    await page.keyboard.press('2')
    await expectDrawn(view(page, 'Shown'), GOLD)
    // A violation is reported in a later task; give it time to arrive.
    await page.waitForTimeout(250)
    expect(await problems(), id).toEqual([])
  }
})

test('image_block_without_an_id_is_its_place', async ({ page }) => {
  const [red, green] = [await image(RED), await image(GREEN)]
  const [one, two] = [{ type: 'image', images: [frame(red, 'Red')] }, { type: 'image', images: [frame(green, 'Green')] }]
  await publish(svc, 'places', 'blocks', 'Places', { blocks: [one, two] })
  await pair(page, svc, '/pages/places')
  await thumb(page, 'Red').click()
  await expectDrawn(view(page, 'Red'), RED)
  // The other one takes its place, as an image changed there would.
  await publish(svc, 'places', 'blocks', 'Places', { blocks: [two] })
  await expectDrawn(view(page, 'Green'), GREEN)
  await expect(page.locator('.block')).toHaveCount(1)
  // Something else does: it has gone from there, though it is drawn further down.
  await publish(svc, 'places', 'blocks', 'Places', { blocks: [{ type: 'text', body: 'New.' }, two] })
  await expect(anyView(page).locator('.mockup-stage').getByText(REMOVED)).toBeVisible()
  await expect(imageBlock(page)).toHaveCount(1)
  await expect(press(anyView(page), 'Close')).toBeFocused()
})

test('changed_image_block_is_marked', async ({ page }) => {
  const [red, green, blue] = [await image(RED), await image(GREEN), await image(BLUE)]
  const data = (first: string) => ({
    blocks: [
      { type: 'text', body: 'Look at both.' },
      { type: 'image', caption: 'First', images: [frame(first, 'A panel')] },
      { type: 'image', caption: 'Second', images: [frame(blue, 'A panel')] },
      { type: 'field', id: 'why', label: 'Why?' },
    ],
  })
  await publish(svc, 'tagged', 'blocks', 'Tagged', data(red))
  await pair(page, svc, '/pages/tagged')
  await expectDrawn(imageBlock(page, 0), RED)
  await expect(main(page).locator('.tag.mark')).toHaveCount(0)
  await publish(svc, 'tagged', 'blocks', 'Tagged', data(green))
  await expectDrawn(imageBlock(page, 0), GREEN)
  await expect(imageBlock(page, 0).locator('.tag.mark')).toHaveText('Changed')
  await expect(main(page).locator('.tag.mark')).toHaveCount(1)
})

test('mockups_are_drawn_again_for_a_sharper_screen', async ({ page }) => {
  const red = await image(RED, 4000, 3000)
  const images = [frame(red, 'A red panel')]
  await publish(svc, 'sharp', 'blocks', 'Sharp', {
    blocks: [
      { type: 'image', images },
      { type: 'choice', id: 'c', label: 'Which?', options: [{ id: 'a', name: 'Alpha', images }] },
    ],
  })
  await page.setViewportSize({ width: 1280, height: 800 })
  await pair(page, svc, '/pages/sharp')
  await expectDrawn(imageBlock(page), RED)
  await expectDrawn(option(page, 'Alpha'), RED)
  await thumb(page, 'Alpha').click()
  await expectDrawn(view(page, 'Alpha'), RED)
  /** Each canvas's own pixels and its width on the page: the block's, the thumbnail's, the view's. */
  const sizes = () => page.locator('canvas[data-ao-mockup]').evaluateAll((els) => els.map((el) => [(el as HTMLCanvasElement).width, (el as HTMLElement).offsetWidth] as const))
  const before = await sizes()
  expect(before).toHaveLength(3)
  // The window moves to a sharper screen, a sharper one still, and back: its size stays, its pixel ratio doesn't.
  const devtools = await page.context().newCDPSession(page)
  for (const ratio of [2, 3, 1]) {
    await devtools.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: ratio, mobile: false })
    // An emulated ratio alone tells no media query: another emulated change makes Chromium look at them all.
    await page.emulateMedia({ colorScheme: ratio === 2 ? 'dark' : 'light' })
    await expect.poll(async () => (await sizes()).map(([pixels], i) => Math.round((pixels / before[i]![0]) * 100) / 100), `at ${ratio}`).toEqual([ratio, ratio, ratio])
    // As large on the page as before, give or take the rounding.
    for (const [i, [, width]] of (await sizes()).entries()) expect(Math.abs(width - before[i]![1])).toBeLessThanOrEqual(1)
  }
  await expectDrawn(view(page, 'Alpha'), RED)
})
