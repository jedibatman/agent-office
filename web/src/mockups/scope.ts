// What the page view gives the mock-ups drawn under it: the page their
// images belong to, and its one full-size view. The view is the page's, not
// a card's, so it outlives the card it was opened from: an agent may replace
// or remove that card while you look (add-option-mockups D18). A list of
// items (a question's options, say) registers under its key, once per card
// that draws it: a plan can list one question in two sections. The view stays
// with the card it was opened from, and follows another one of the same key
// only once that card has gone.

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
  /** Every list on the page by its key, oldest first. */
  lists: ShallowReactive<Map<string, readonly MockupList[]>>
  /** Opens the view on an item of `list`, registered under `key`; set by the component that draws it. */
  open?: (key: string, list: MockupList, id: string) => void
}

const PAGE: InjectionKey<MockupPage> = Symbol('mockupPage')

/** Names the page every image under this component belongs to. Its images are let go when the id changes or the component goes. */
export function provideAssetPage(id: MaybeRefOrGetter<string>): void {
  // Kept by hand: by the time the component goes, its route may name another page.
  let current = toValue(id)
  provide(PAGE, { id: () => toValue(id), lists: shallowReactive(new Map<string, readonly MockupList[]>()) })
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
 * Offers `list` to the page's full-size view under `key`, which names the
 * same items wherever they are drawn. Returns what opens the view on an item:
 * only the person's own click or key press calls it.
 */
export function useMockupList(key: string, list: MockupList): (id: string) => void {
  const page = useMockupPage()
  if (!page) return () => undefined
  const others = () => (page.lists.get(key) ?? []).filter((other) => other !== list)
  page.lists.set(key, [...others(), list])
  onScopeDispose(() => {
    // Another card for the same items keeps its own.
    const left = others()
    if (left.length > 0) page.lists.set(key, left)
    else page.lists.delete(key)
  })
  return (id) => page.open?.(key, list, id)
}
