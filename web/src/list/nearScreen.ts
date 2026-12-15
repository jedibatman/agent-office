// Whether an element is on screen or within one screen of it (add-card-layout
// D7), so a card grid draws previews only where you are or are about to
// scroll. Every caller shares one `IntersectionObserver` on the viewport,
// widened by a screen above and below; it is made on the first element and let
// go when the last one is.

import { type Ref, onScopeDispose, ref, watch } from 'vue'

/** The viewport widened by one screen above and one below. */
export const NEAR_SCREEN_MARGIN = '100% 0px'

type Listener = (near: boolean) => void

/** Who listens to an element, and what the observer last said of it. */
interface Watched {
  readonly listeners: Set<Listener>
  near?: boolean
}

let observer: IntersectionObserver | undefined
const watched = new Map<Element, Watched>()

function start(el: Element, listener: Listener): void {
  observer ??= new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const w = watched.get(entry.target)
        if (!w) continue
        w.near = entry.isIntersecting
        for (const l of w.listeners) l(entry.isIntersecting)
      }
    },
    { rootMargin: NEAR_SCREEN_MARGIN },
  )
  const w = watched.get(el)
  if (w) {
    w.listeners.add(listener)
    // Already observed: the observer won't report it again until it changes.
    if (w.near !== undefined) listener(w.near)
    return
  }
  watched.set(el, { listeners: new Set([listener]) })
  observer.observe(el)
}

function stop(el: Element, listener: Listener): void {
  const w = watched.get(el)
  if (!w?.listeners.delete(listener) || w.listeners.size > 0) return
  watched.delete(el)
  observer?.unobserve(el)
  if (watched.size === 0) {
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
