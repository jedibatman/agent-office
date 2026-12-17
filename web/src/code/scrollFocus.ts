// A code box is a tab stop only while it scrolls sideways (add-code-blocks D16):
// then the keyboard can scroll its long lines, and otherwise Tab doesn't stop
// on a box with nothing to do. Rechecked when the box's component redraws, and,
// through a ResizeObserver, whenever the box or its content (the `<code>`, a
// block as wide as its widest line) changes size: a narrower window, colour,
// Show All, or Split, which widens only the content.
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
    if (el.firstElementChild) observer.observe(el.firstElementChild)
    observers.set(el, observer)
  },
  updated: check,
  unmounted(el) {
    observers.get(el)?.disconnect()
    observers.delete(el)
  },
}
