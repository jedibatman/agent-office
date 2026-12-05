// Where keyboard focus is, for steps that put it back when they close.

/**
 * Whether focus is inside `region`, or nowhere (on the body, as when the
 * focused control was disabled or removed). Putting focus back is then
 * safe: it takes it from nothing else the person is using.
 */
export function focusInOrLost(region: HTMLElement | undefined): boolean {
  const here = document.activeElement
  return here === null || here === document.body || (!!region && region.contains(here))
}

/** Focus a person sees as keyboard focus (`:focus-visible`); a mouse click's focus isn't. */
export function keyboardFocus(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false
  try {
    return target.matches(':focus-visible')
  } catch {
    return true
  }
}
