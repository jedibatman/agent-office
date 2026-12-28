import { afterEach, describe, expect, it } from 'vitest'
import { itemKey, type Item } from './items'
import { keepStop, makeStop, rove, toolsAround } from './roving'

// The keyboard's way through the item icons (add-comments-everywhere D21): a
// question and its options are one Tab stop, and the arrows move inside it.

/** An item's element with its icon, holding `inside` after it. */
function item(of: Item, stop: boolean, ...inside: Element[]): HTMLElement {
  const el = document.createElement('div')
  el.dataset.aoItem = itemKey(of)
  const tools = document.createElement('span')
  tools.className = 'comment-tools'
  const button = document.createElement('button')
  button.tabIndex = stop ? 0 : -1
  tools.append(button)
  el.append(tools, ...inside)
  return el
}

const option = (id: string) => item({ kind: 'option', of: 'q', id }, false)

/** A plan section holding a question of two options, then a second section. */
function page(): { button: (row: number) => HTMLButtonElement; question: HTMLElement } {
  const question = item({ kind: 'question', id: 'q' }, true, option('a'), option('b'))
  document.body.append(
    item({ kind: 'section', index: 0, heading: 'One' }, true, question),
    item({ kind: 'section', index: 1, heading: 'Two' }, true),
  )
  const buttons = [...document.querySelectorAll<HTMLButtonElement>('.comment-tools button')]
  // Row 0 is the first section, 1 the question, 2 and 3 its options, 4 the second section.
  return { question, button: (row) => buttons[row]! }
}

const stops = () => [...document.querySelectorAll<HTMLButtonElement>('.comment-tools button')].filter((b) => b.tabIndex === 0)

afterEach(() => document.body.replaceChildren())

describe('roving', () => {
  it('roving_moves_between_items', () => {
    const { button } = page()
    const moves: [number, string, number][] = [
      // Up and Down between the question and its options, stopping at the ends.
      [1, 'ArrowDown', 2],
      [2, 'ArrowDown', 3],
      [3, 'ArrowDown', 3],
      [2, 'ArrowUp', 1],
      [1, 'ArrowUp', 1],
      // Home and End to the ends.
      [3, 'Home', 1],
      [1, 'End', 3],
      // Any other item stands alone, a section around a question included.
      [0, 'ArrowDown', 0],
      [0, 'End', 0],
      [4, 'ArrowUp', 4],
    ]
    for (const [row, key, to] of moves) expect(rove(button(row), key), `${key} from ${row}`).toBe(button(to))
    for (const key of ['ArrowLeft', 'ArrowRight', 'Enter', ' ', 'Tab', 'a']) expect(rove(button(1), key), key).toBeUndefined()
  })

  it('roving_keeps_one_tab_stop_per_question', () => {
    const { button, question } = page()
    expect(toolsAround(button(3))).toHaveLength(3)
    makeStop(button(3))
    expect(stops()).toEqual([button(0), button(3), button(4)])

    // A new version takes that option away: the question's own icon is the stop again.
    question.lastElementChild!.remove()
    keepStop(question)
    expect(stops()).toEqual([button(0), button(1), button(4)])
    // With a stop still there, it stays.
    makeStop(button(2))
    keepStop(question)
    expect(stops()[1]).toBe(button(2))
    // Two stops, as after an item was drawn anew: one stays, the one with focus if either has it.
    button(1).tabIndex = 0
    button(2).focus()
    keepStop(question)
    expect(stops()).toEqual([button(0), button(2), button(4)])
    button(2).blur()
    button(1).tabIndex = 0
    keepStop(question)
    expect(stops()).toHaveLength(3)
  })
})
