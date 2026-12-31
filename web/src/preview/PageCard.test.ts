import { mount } from '@vue/test-utils'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { pinForTest } from '../top/pinForTest'
import type { PageSummary } from '../types'
import PageCard from './PageCard.vue'

// Where a page card goes under the pinned top bar (reload-after-update D2).
// jsdom has no layout: the window, the row and the card's size are given.
// What the card shows is checked in the browser (`preview.spec.ts`).

beforeAll(() => {
  if (typeof HTMLElement.prototype.showPopover !== 'function') HTMLElement.prototype.showPopover = function () {}
})

let pinned: ReturnType<typeof pinForTest>
beforeEach(() => {
  pinned = pinForTest(53)
  vi.stubGlobal('innerHeight', 600)
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(400)
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(560)
})
afterEach(() => {
  vi.restoreAllMocks()
  pinned.stop()
})

/** The style of a card 400 by 560 px for a row at `row`, in a window `width` px wide. */
async function styleFor(row: DOMRect, width: number) {
  vi.spyOn(document.documentElement, 'clientWidth', 'get').mockReturnValue(width)
  const anchor = document.createElement('div')
  anchor.getBoundingClientRect = () => row
  document.body.append(anchor)
  const w = mount(PageCard, {
    props: { page: { id: 'p', title: 'A Page' } as PageSummary, waiting: false, gone: false, pinned: false, anchor, id: 'card' },
    global: { stubs: { CardDetails: true } },
  })
  await nextTick()
  const { top, bottom, maxHeight } = (w.element as HTMLElement).style
  w.unmount()
  return { top, bottom, maxHeight }
}

describe('PageCard', () => {
  it('starts below the pinned top bar', async () => {
    // Beside the row, in a window it nearly fills.
    expect(await styleFor(new DOMRect(0, 300, 500, 40), 1000)).toEqual({ top: '61px', bottom: '', maxHeight: '531px' })
    // Above it, where there is more room: no taller than up to the bar.
    expect(await styleFor(new DOMRect(0, 500, 900, 40), 1000)).toEqual({ top: '', bottom: '104px', maxHeight: '435px' })
    expect(await styleFor(new DOMRect(0, 100, 900, 40), 1000)).toMatchObject({ top: '144px' })
  })
})
