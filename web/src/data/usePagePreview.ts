// Components' way into the page store: `usePageStore()` finds the store
// `main.ts` provides, and `usePagePreview(id)` watches one page for as long
// as the component (or effect scope) lives, following `id` as it changes.
// `usePagePreviews(ids)` does the same for a whole list of pages at once.

import { type ComputedRef, type Ref, computed, hasInjectionContext, inject, onScopeDispose, shallowRef, watch } from 'vue'
import { PAGE_STORE, type PageStore, type PreviewEntry, type PreviewHandle } from './pageStore'

/** The page store provided to the app. Throws when there is none. */
export function usePageStore(): PageStore {
  const store = hasInjectionContext() ? inject(PAGE_STORE, undefined) : undefined
  if (!store) {
    throw new Error(
      'No page store: call usePageStore() in a component setup under an app that provides PAGE_STORE (main.ts does).',
    )
  }
  return store
}

/** The preview of the page `id` names, kept current; undefined while `id` is. */
export function usePagePreview(id: Ref<string | undefined>): ComputedRef<PreviewEntry | undefined> {
  const store = usePageStore()
  const handle = shallowRef<PreviewHandle>()
  watch(
    id,
    (next) => {
      const before = handle.value
      handle.value = next === undefined ? undefined : store.watch(next)
      before?.release()
    },
    { immediate: true },
  )
  onScopeDispose(() => {
    handle.value?.release()
    handle.value = undefined
  })
  return computed(() => handle.value?.entry.value)
}

/**
 * The previews of every page `ids` names, kept current, by id in list order.
 * Watches each id once however often the list repeats it, watches the ids it
 * gains before letting go of those it loses, and lets go of all of them when
 * the component (or effect scope) ends.
 */
export function usePagePreviews(ids: Ref<readonly string[]>): ComputedRef<ReadonlyMap<string, PreviewEntry>> {
  const store = usePageStore()
  const handles = shallowRef<ReadonlyMap<string, PreviewHandle>>(new Map())
  watch(
    ids,
    (next) => {
      const before = handles.value
      const after = new Map<string, PreviewHandle>()
      for (const id of next) {
        if (after.has(id)) continue
        after.set(id, before.get(id) ?? store.watch(id))
      }
      handles.value = after
      for (const [id, handle] of before) if (!after.has(id)) handle.release()
    },
    { immediate: true },
  )
  onScopeDispose(() => {
    const before = handles.value
    handles.value = new Map()
    for (const handle of before.values()) handle.release()
  })
  return computed(() => {
    const entries = new Map<string, PreviewEntry>()
    for (const [id, handle] of handles.value) entries.set(id, handle.entry.value)
    return entries
  })
}
