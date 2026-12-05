// Components' way into the page store: `usePageStore()` finds the store
// `main.ts` provides, and `usePagePreview(id)` watches one page for as long
// as the component (or effect scope) lives, following `id` as it changes.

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
