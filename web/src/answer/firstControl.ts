import { TOOLS } from '../comment/roving'

/**
 * Where Change Answer puts focus in the answer form: the first control you
 * answer with. Those are inputs and text boxes, on every page type; a button
 * in the form shows content (a mock-up, code, a diff) or clears and resets.
 * One folded away can't take focus. With every one folded away it is the
 * first group's toggle, before the page's note, which is always in sight.
 * With only the note it is the note, and with none at all the first button,
 * never an item's comment icons.
 */
export function firstControl(form: HTMLElement): HTMLElement | undefined {
  const inputs = [...form.querySelectorAll<HTMLElement>('input:not(:disabled), textarea:not(:disabled)')]
  const answers = inputs.filter((el) => !el.closest('.card.note'))
  const inSight = (el: HTMLElement) => el.getClientRects().length > 0
  return (
    answers.find(inSight) ??
    (answers.length > 0 ? form.querySelector<HTMLElement>('.group-toggle') : undefined) ??
    inputs.find(inSight) ??
    [...form.querySelectorAll<HTMLElement>('button:not(:disabled)')].find((el) => !el.closest(TOOLS))
  )
}
