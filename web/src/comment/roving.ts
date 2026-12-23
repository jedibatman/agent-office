// The keyboard's way through the item icons (add-comments-everywhere D21).
// Each item's two icons are a toolbar. A question's (or a choice or multi
// input's) and its options' share one Tab stop: the arrows move inside it.
// Read from the DOM, so an icon needs no listener or state of its own.

/** An item's icons (`CommentTools.vue`). */
export const TOOLS = '.comment-tools'

/** The element whose icons, and its options', share a Tab stop with these. */
function headOf(tools: Element): Element | null {
  const item = tools.closest('[data-ao-item]')
  if (!item?.getAttribute('data-ao-item')?.startsWith('["option"')) return item
  return item.parentElement?.closest('[data-ao-item]') ?? item
}

/** Whether an item's options share its Tab stop: a plan section around a question doesn't. */
const gathers = (head: Element) => /^\["(question|input)"/.test(head.getAttribute('data-ao-item') ?? '')

/** The toolbars under one Tab stop with `button`'s, in the order drawn. */
export function toolsAround(button: Element): Element[] {
  const tools = button.closest(TOOLS)
  const head = tools && headOf(tools)
  if (!tools) return []
  return head && gathers(head) ? [...head.querySelectorAll(TOOLS)] : [tools]
}

const buttonsOf = (tools: Element | undefined) => [...(tools?.querySelectorAll('button') ?? [])]

/**
 * Where `key` moves focus from `button`: Left and Right between Comment and
 * Ask, Up and Down between a question and its options, Home and End to the
 * ends. `button` itself at an edge; undefined for a key that moves nothing.
 */
export function rove(button: HTMLButtonElement, key: string): HTMLButtonElement | undefined {
  const rows = toolsAround(button).map(buttonsOf)
  const row = rows.findIndex((r) => r.includes(button))
  const verb = rows[row]?.indexOf(button) ?? -1
  const to = (r: number, v: number) => rows[r]?.[v] ?? button
  switch (key) {
    case 'ArrowLeft':
      return to(row, verb - 1)
    case 'ArrowRight':
      return to(row, verb + 1)
    case 'ArrowUp':
      return to(row - 1, verb)
    case 'ArrowDown':
      return to(row + 1, verb)
    case 'Home':
      return rows[0]?.[0]
    case 'End':
      return rows[rows.length - 1]?.at(-1)
    default:
      return undefined
  }
}

/** Makes `button` the Tab stop it shares; returns the element that holds them, for `keepStop`. */
export function makeStop(button: HTMLButtonElement): Element | undefined {
  const around = toolsAround(button)
  for (const other of around.flatMap(buttonsOf)) other.tabIndex = other === button ? 0 : -1
  return around[0]?.closest('[data-ao-item]') ?? undefined
}

/**
 * Leaves `head`'s icons one Tab stop after a new version: their first when it took away the option
 * that held it, and one of them, the one with focus if any, when it drew some anew with a second.
 */
export function keepStop(head: Element): void {
  const first = head.querySelector<HTMLButtonElement>(`${TOOLS} button`)
  if (!first) return
  const stops = toolsAround(first).flatMap(buttonsOf).filter((b) => b.tabIndex === 0)
  if (stops.length !== 1) makeStop(stops.find((b) => b === document.activeElement) ?? stops.at(-1) ?? first)
}
