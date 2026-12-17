// Element ids, and radio group names, inside the page components. The page
// view gives them no scope, so its ids are as written. A preview draws the
// same components under a scope of its own (`provideIdScope`), so its ids
// and radio groups never repeat or join those of the page behind it. A
// preview is also still (`provideStill`): the Markdown fields inside it draw
// their code views with no listeners, without every page component between
// them passing a prop down.

import { type InjectionKey, inject, provide } from 'vue'

const ID_SCOPE: InjectionKey<string> = Symbol('idScope')
const STILL: InjectionKey<boolean> = Symbol('still')

/** Gives every component under this one ids that start with `prefix`. */
export function provideIdScope(prefix: string): void {
  provide(ID_SCOPE, prefix)
}

/** Turns a base id (or radio group name) into this scope's. Call it in a component's setup. */
export function useScopedId(): (base: string) => string {
  const scope = inject(ID_SCOPE, '')
  return scope === '' ? (base) => base : (base) => `${scope}-${base}`
}

/** Marks every component under this one as drawn still, in a preview. */
export function provideStill(): void {
  provide(STILL, true)
}

/** Whether this component is drawn still, in a preview. Call it in a component's setup. */
export function useStill(): boolean {
  return inject(STILL, false)
}
