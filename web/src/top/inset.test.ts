import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { onTopInset, topInset, trackTopInset } from './inset'

// The pinned block's height, and keeping your place as it changes
// (reload-after-update D2). jsdom lays nothing out: the block's height, its
// `ResizeObserver` and the window's scroll are stubbed, and as in a browser
// the `scroll` event comes after the step that scrolled. In the browser:
// `top.spec.ts`.

let height: number
let block: HTMLElement
let resized: () => void
let stop: (() => void) | undefined
/** What happened, in order. */
let steps: string[]

const published = () => document.documentElement.style.getPropertyValue('--ao-top-inset')

/** The block is `to` px tall now, and its observer says so; then the browser tells of any scroll. */
function grow(to: number): void {
  height = to
  const was = window.scrollY
  resized()
  if (window.scrollY !== was) document.dispatchEvent(new Event('scroll'))
}

beforeEach(() => {
  height = 53
  steps = []
  block = document.createElement('div')
  Object.defineProperty(block, 'offsetHeight', { get: () => height })
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(fn: () => void) {
        resized = fn
      }
      observe() {}
      disconnect() {
        resized = () => {}
      }
    },
  )
  vi.stubGlobal('scrollY', 0)
  vi.stubGlobal('scrollTo', ({ top }: ScrollToOptions) => {
    steps.push(`scroll to ${top} with ${published()}`)
    vi.stubGlobal('scrollY', Math.max(0, top ?? 0))
  })
})
afterEach(() => {
  stop?.()
  stop = undefined
  vi.unstubAllGlobals()
})

describe('topInset', () => {
  it('is 0 without a block, and its height with one', () => {
    expect(topInset()).toBe(0)
    stop = trackTopInset(block)
    expect(topInset()).toBe(53)
    expect(published()).toBe('53px')
    grow(103)
    expect(topInset()).toBe(103)
    expect(published()).toBe('103px')
    stop()
    expect(topInset()).toBe(0)
    expect(published()).toBe('')
  })

  it('leaves the scroll alone at the top of the page', () => {
    stop = trackTopInset(block)
    grow(103)
    expect(steps).toEqual([])
  })

  it('keeps your place there too while you type in the page', () => {
    stop = trackTopInset(block)
    const main = document.createElement('main')
    main.className = 'main'
    main.innerHTML = '<textarea></textarea><input type="search"><input type="radio"><button></button><div class="comment-sheet"><textarea></textarea></div>'
    const outside = document.createElement('input')
    document.body.append(main, outside)
    const [text, search, radio, button, sheet] = main.querySelectorAll<HTMLElement>('textarea, input, button')
    const moves = (field: HTMLElement | undefined) => {
      field?.focus()
      expect(document.activeElement).toBe(field)
      grow(103)
      const by = window.scrollY
      vi.stubGlobal('scrollY', 0)
      field?.blur()
      grow(53)
      return by
    }
    expect([text, search].map(moves)).toEqual([50, 50])
    // Nothing is typed in these, or they stand still by themselves.
    expect([radio, button, sheet, outside].map(moves)).toEqual([0, 0, 0, 0])
    main.remove()
    outside.remove()
  })

  it('moves the scroll as far on a scrolled page, after the padding', () => {
    stop = trackTopInset(block)
    vi.stubGlobal('scrollY', 400)
    grow(103)
    expect(window.scrollY).toBe(450)
    grow(53)
    expect(window.scrollY).toBe(400)
    expect(steps).toEqual(['scroll to 450 with 103px', 'scroll to 400 with 53px'])
  })

  it('calls back after both, and before the scroll event', () => {
    stop = trackTopInset(block)
    vi.stubGlobal('scrollY', 400)
    const onScroll = () => steps.push('scroll event')
    document.addEventListener('scroll', onScroll)
    const off = onTopInset(() => steps.push(`called at ${window.scrollY} with ${topInset()} and ${published()}`))
    grow(103)
    expect(steps).toEqual(['scroll to 450 with 103px', 'called at 450 with 103 and 103px', 'scroll event'])
    // The same height again, as an observer says when only the width changed: nothing to do.
    grow(103)
    off()
    grow(53)
    document.removeEventListener('scroll', onScroll)
    expect(steps.slice(3)).toEqual(['scroll to 400 with 53px', 'scroll event'])
  })
})
