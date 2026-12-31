import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { pinForTest } from '../top/pinForTest'
import { inSight } from './sight'

// Whether a reply in a card can be read (add-comments-everywhere D22). jsdom
// lays nothing out, so the boxes are given, and nothing lies over the row; a
// covered row is checked in the browser (`comments.spec.ts`).

let pinned: ReturnType<typeof pinForTest>

beforeEach(() => {
  pinned = pinForTest(53)
  vi.stubGlobal('innerHeight', 600)
  vi.stubGlobal('innerWidth', 1000)
})
afterEach(() => {
  delete (document as { elementFromPoint?: unknown }).elementFromPoint
  pinned.stop()
})

/** A reply's row, 40 px tall, with its top `top` px down the window, in a card that starts 60 px above it. */
function rowAt(top: number): HTMLElement {
  document.body.innerHTML = '<div class="thread-card"><p></p></div>'
  const card = document.querySelector('.thread-card') as HTMLElement
  const row = document.querySelector('p') as HTMLElement
  card.getBoundingClientRect = () => new DOMRect(100, top - 60, 400, 200)
  row.getBoundingClientRect = () => new DOMRect(110, top, 380, 40)
  document.elementFromPoint = () => row
  return row
}

describe('inSight', () => {
  it('counts only what shows below the pinned top bar', () => {
    expect(inSight(rowAt(200))).toBe(true)
    expect(inSight(rowAt(40))).toBe(true)
    // In the window, but more than half behind the bar.
    expect(inSight(rowAt(30))).toBe(false)
    expect(inSight(rowAt(5))).toBe(false)
  })
})
