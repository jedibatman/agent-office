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
  toRaw,
  toValue,
  watch,
} from 'vue'
import type { ImageRef } from '../pages/shapes'
import type { PageWithAnswers } from '../types'
import { forgetPage, keepNamed } from './images'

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
  /** Names the version on screen: it changes when a new one arrives, not when the same one is read again. */
  version: () => string | undefined
  /** Every list on the page by its key, oldest first. */
  lists: ShallowReactive<Map<string, readonly MockupList[]>>
  /** Opens the view on an item of `list`, registered under `key`; set by the component that draws it. */
  open?: (key: string, list: MockupList, id: string) => void
  /** Whether the view is open, over the page; set by the component that draws it. */
  isOpen?: () => boolean
}

const PAGE: InjectionKey<MockupPage> = Symbol('mockupPage')

/**
 * Names the page every image under this component belongs to. Its images are
 * let go when the id changes or the component goes, and those a new version
 * of `page`, the page as last read, doesn't name when it arrives. Returns
 * whether the page's full-size view is open now, which hides what is behind it.
 */
export function provideAssetPage(
  id: MaybeRefOrGetter<string>,
  page?: MaybeRefOrGetter<Pick<PageWithAnswers, 'created_ms' | 'version' | 'data'> | undefined>,
): { viewIsOpen: () => boolean } {
  // Kept by hand: by the time the component goes, its route may name another page.
  let current = toValue(id)
  const version = () => {
    const now = toValue(page)
    return now && `${now.created_ms}:${now.version}`
  }
  const mockups: MockupPage = { id: () => toValue(id), version, lists: shallowReactive(new Map<string, readonly MockupList[]>()) }
  provide(PAGE, mockups)
  watch(
    () => toValue(id),
    (now) => {
      forgetPage(current)
      current = now
    },
  )
  watch(version, () => {
    const now = toValue(page)
    if (now) keepNamed(toValue(id), toRaw(now.data))
  })
  onScopeDispose(() => forgetPage(current))
  return { viewIsOpen: () => mockups.isOpen?.() ?? false }
}

/** The page this component's images belong to; undefined outside a page view. Call it in setup. */
export function useMockupPage(): MockupPage | undefined {
  return inject(PAGE, undefined)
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
