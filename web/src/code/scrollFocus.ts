// A code box is a tab stop only while it scrolls sideways (add-code-blocks D16):
// then the keyboard can scroll its long lines, and otherwise Tab doesn't stop
// on a box with nothing to do. Rechecked when the view redraws (colour, Show
// All, Split) and when the box changes size (a narrower window).
import type { Directive } from 'vue'

const observers = new WeakMap<HTMLElement, ResizeObserver>()

function check(el: HTMLElement): void {
  if (el.scrollWidth > el.clientWidth) el.setAttribute('tabindex', '0')
  else el.removeAttribute('tabindex')
}

/** `v-scroll-focus`: sets `tabindex="0"` on the element while its content is wider than it. */
export const vScrollFocus: Directive<HTMLElement> = {
  mounted(el) {
    check(el)
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(() => check(el))
    observer.observe(el)
    observers.set(el, observer)
  },
  updated: check,
  unmounted(el) {
    observers.get(el)?.disconnect()
    observers.delete(el)
  },
}
