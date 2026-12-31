import { vi } from 'vitest'
import { trackTopInset } from './inset'

/**
 * Pins a block `height` px tall at the top of a jsdom window, which has no
 * layout, for tests of what starts below it. `grow` changes its height, as
 * the update bar does. The window's scroll is a stub that sends no event.
 */
export function pinForTest(height: number): { grow(to: number): void; stop(): void } {
  let resized = () => {}
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(fn: () => void) {
        resized = fn
      }
      observe() {}
      disconnect() {}
    },
  )
  vi.stubGlobal('scrollTo', ({ top }: ScrollToOptions) => vi.stubGlobal('scrollY', top))
  const block = document.createElement('div')
  const tall = (to: number) => Object.defineProperty(block, 'offsetHeight', { configurable: true, value: to })
  tall(height)
  const untrack = trackTopInset(block)
  return {
    grow(to) {
      tall(to)
      resized()
    },
    stop() {
      untrack()
      vi.unstubAllGlobals()
    },
  }
}
