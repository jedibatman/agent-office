// Element ids, and radio group names, inside the page components. The page
// view gives them no scope, so its ids are as written. A preview draws the
// same components under a scope of its own (`provideIdScope`), so its ids
// and radio groups never repeat or join those of the page behind it.

import { type InjectionKey, inject, provide } from 'vue'

const ID_SCOPE: InjectionKey<string> = Symbol('idScope')

/** Gives every component under this one ids that start with `prefix`. */
export function provideIdScope(prefix: string): void {
  provide(ID_SCOPE, prefix)
}

/** Turns a base id (or radio group name) into this scope's. Call it in a component's setup. */
export function useScopedId(): (base: string) => string {
  const scope = inject(ID_SCOPE, '')
  return scope === '' ? (base) => base : (base) => `${scope}-${base}`
}
