// What the page view gives the mock-ups drawn under it: the page their
// images belong to, and its one full-size view. The view is the page's, not
// a card's, so it outlives the card it was opened from: an agent may replace
// or remove that card while you look (add-option-mockups D18). A list of
// items (a question's options, say) registers under a key of its own, and
// the view follows whichever component holds that key.

import {
  type InjectionKey,
  type MaybeRefOrGetter,
  type ShallowReactive,
  inject,
  onScopeDispose,
  provide,
  shallowReactive,
  toValue,
  watch,
} from 'vue'
import type { ImageRef } from '../pages/shapes'
import { forgetPage } from './images'

/** One thing the full-size view can show; with no images it is stepped over. */
export interface ViewerItem {
  id: string
  name: string
  images: ImageRef[]
}

/** The items the view steps through, read live, and what it tells their component. */
export interface MockupList {
  items: () => ViewerItem[]
  /** Whether Pick This is offered for an item. */
  pickable: (id: string) => boolean
  picked: (id: string) => boolean
  pick: (id: string) => void
  /** The view closed on this item: focus goes back to its thumbnail. */
  closed: (lastId: string) => void
}

export interface MockupPage {
  id: () => string
  lists: ShallowReactive<Map<string, MockupList>>
  /** Opens the view; set by the component that draws it. */
  open?: (list: string, id: string) => void
}

const PAGE: InjectionKey<MockupPage> = Symbol('mockupPage')

/** Names the page every image under this component belongs to. Its images are let go when the id changes or the component goes. */
export function provideAssetPage(id: MaybeRefOrGetter<string>): void {
  // Kept by hand: by the time the component goes, its route may name another page.
  let current = toValue(id)
  provide(PAGE, { id: () => toValue(id), lists: shallowReactive(new Map<string, MockupList>()) })
  watch(
    () => toValue(id),
    (now) => {
      forgetPage(current)
      current = now
    },
  )
  onScopeDispose(() => forgetPage(current))
}

/** The page itself, for the component that draws the full-size view. Call it in setup. */
export function useMockupPage(): MockupPage | undefined {
  return inject(PAGE, undefined)
}

/** The id of the page this component's images belong to; undefined outside a page view. Call it in setup. */
export function useAssetPage(): string | undefined {
  return useMockupPage()?.id()
}

/**
 * Offers `list` to the page's full-size view under `key`, which no other
 * list on the page has. Returns what opens the view on an item: only the
 * person's own click or key press calls it.
 */
export function useMockupList(key: string, list: MockupList): (id: string) => void {
  const page = useMockupPage()
  if (!page) return () => undefined
  page.lists.set(key, list)
  onScopeDispose(() => {
    // A new card for the same list may have taken the key already.
    if (page.lists.get(key) === list) page.lists.delete(key)
  })
  return (id) => page.open?.(key, id)
}
