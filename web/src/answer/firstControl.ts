/**
 * Where Change Answer puts focus in the answer form: the first control you
 * answer with. Those are inputs and text boxes, on every page type; a button
 * in the form shows content (a mock-up, code, a diff) or clears and resets.
 * One folded away can't take focus. With every one folded away it is the
 * first group's toggle, and with none at all the first button.
 */
export function firstControl(form: HTMLElement): HTMLElement | undefined {
  const inputs = form.querySelectorAll<HTMLElement>('input:not(:disabled), textarea:not(:disabled)')
  return (
    [...inputs].find((el) => el.getClientRects().length > 0) ??
    form.querySelector<HTMLElement>('.group-toggle') ??
    form.querySelector<HTMLElement>('button:not(:disabled)') ??
    undefined
  )
}
