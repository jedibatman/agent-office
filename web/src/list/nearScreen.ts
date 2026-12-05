// Whether an element is on screen or within one screen of it (design.md D7),
// so a card grid draws previews only where you are or are about to scroll.
// Every caller shares one `IntersectionObserver` on the viewport, widened by
// a screen above and below; it is made on the first element and let go when
// the last one is.

import { type Ref, onScopeDispose, ref, watch } from 'vue'

/** The viewport widened by one screen above and one below. */
export const NEAR_SCREEN_MARGIN = '100% 0px'

type Listener = (near: boolean) => void

let observer: IntersectionObserver | undefined
const listeners = new Map<Element, Set<Listener>>()

function start(el: Element, listener: Listener): void {
  observer ??= new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        for (const l of listeners.get(entry.target) ?? []) l(entry.isIntersecting)
      }
    },
    { rootMargin: NEAR_SCREEN_MARGIN },
  )
  const set = listeners.get(el)
  if (set) {
    set.add(listener)
    return
  }
  listeners.set(el, new Set([listener]))
  observer.observe(el)
}

function stop(el: Element, listener: Listener): void {
  const set = listeners.get(el)
  if (!set?.delete(listener) || set.size > 0) return
  listeners.delete(el)
  observer?.unobserve(el)
  if (listeners.size === 0) {
    observer?.disconnect()
    observer = undefined
  }
}

/**
 * Whether the element `el` holds is near the screen: false until the observer
 * first says it is, and while there is no element. Follows `el` as it changes
 * and stops watching when the component (or effect scope) ends.
 */
export function useNearScreen(el: Ref<HTMLElement | undefined>): Ref<boolean> {
  const near = ref(false)
  const listener: Listener = (value) => {
    near.value = value
  }
  let current: HTMLElement | undefined
  watch(
    el,
    (next) => {
      if (next === current) return
      if (current) stop(current, listener)
      current = next
      near.value = false
      if (current) start(current, listener)
    },
    { immediate: true, flush: 'post' },
  )
  onScopeDispose(() => {
    if (current) stop(current, listener)
    current = undefined
  })
  return near
}
