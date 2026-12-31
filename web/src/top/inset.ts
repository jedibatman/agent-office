// How much of the window's top the pinned block takes (reload-after-update
// D2). Whatever is placed or measured against the top of the window starts
// from `topInset()`, not 0; the stylesheet has the same height as
// `--ao-top-inset`, for the page's own top padding and for scroll padding.
//
// When the block grows on a scrolled page, the scroll moves with the padding
// in the same step, so nothing you read or type in moves; a browser doesn't
// do that by itself for a change of padding. A page that isn't scrolled is
// pushed down instead, unless you are typing in it: then it too keeps the box
// you type in where it is, as far as the page can scroll. What is placed on
// the page is told after both (`onTopInset`), before the browser's `scroll`
// event.

/** The custom property the stylesheet reads. */
const INSET = '--ao-top-inset'

let height = 0
const listeners = new Set<() => void>()

/** The pinned block's height in px, 0 without one. */
export const topInset = (): number => height

/** Calls `fn` each time the height has changed, once the page and its scroll have moved for it. Returns a function that ends it. */
export function onTopInset(fn: () => void): () => void {
  listeners.add(fn)
  return () => {
    listeners.delete(fn)
  }
}

/** Focus is in a text field that scrolls with the page: one in the bottom sheet stands still. */
function typingInPage(): boolean {
  const field = document.activeElement
  return (
    !!field?.matches('textarea, input:not([type="checkbox"], [type="radio"])') &&
    !!field.closest('.main') &&
    !field.closest('.comment-sheet')
  )
}

/** Follows the height of `block`, the pinned one, until the function it returns is called. */
export function trackTopInset(block: HTMLElement): () => void {
  function measure(): void {
    const by = block.offsetHeight - height
    if (by === 0) return
    height += by
    // Read before the padding changes, which could cut the page short.
    const scroll = window.scrollY
    document.documentElement.style.setProperty(INSET, `${height}px`)
    if (scroll > 0 || typingInPage()) window.scrollTo({ top: scroll + by, behavior: 'instant' })
    for (const fn of listeners) fn()
  }
  measure()
  const sizes = new ResizeObserver(measure)
  sizes.observe(block)
  return () => {
    sizes.disconnect()
    height = 0
    document.documentElement.style.removeProperty(INSET)
  }
}
