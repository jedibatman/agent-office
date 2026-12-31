import { mount } from '@vue/test-utils'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { pinForTest } from '../top/pinForTest'
import CommentBox from './CommentBox.vue'

// Where the compose box goes when the page changes under it
// (keep-threads-beside-their-words D1). jsdom has no layout: the window and
// the box's height are given.

beforeAll(() => {
  if (typeof HTMLElement.prototype.showPopover !== 'function') HTMLElement.prototype.showPopover = function () {}
})

let pinned: ReturnType<typeof pinForTest>
beforeEach(() => {
  pinned = pinForTest(53)
  vi.stubGlobal('scrollY', 500)
  vi.stubGlobal('innerHeight', 1000)
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(200)
})
afterEach(() => {
  vi.restoreAllMocks()
  pinned.stop()
})

describe('CommentBox', () => {
  it('stays below the pinned top bar when it is carried', () => {
    const w = mount(CommentBox, { props: { quote: 'words', label: 'Comment', at: { x: 0, y: 800 }, sheet: false } })
    // It hangs 4 px under `y`: 8 px below the bar at the top, and 8 px above the window's foot.
    expect(w.vm.carried(800, -300, 500)).toBe(500 + 53 + 8 - 4)
    expect(w.vm.carried(800, 600, 500)).toBe(1500 - 8 - 200 - 4)
    expect(w.vm.carried(800, -100, 500)).toBe(700)
    // Too low a window for the box: it keeps to the top of the room there is.
    vi.stubGlobal('innerHeight', 250)
    expect(w.vm.carried(600, 100, 500)).toBe(500 + 53 + 8 - 4)
    w.unmount()
  })
})
