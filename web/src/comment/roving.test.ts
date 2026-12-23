import { afterEach, describe, expect, it } from 'vitest'
import { itemKey, type Item } from './items'
import { keepStop, makeStop, rove, toolsAround } from './roving'

// The keyboard's way through the item icons (add-comments-everywhere D21): a
// question and its options are one Tab stop, and the arrows move inside it.

/** An item's element with its toolbar, holding `inside` after it. */
function item(of: Item, stop: boolean, ...inside: Element[]): HTMLElement {
  const el = document.createElement('div')
  el.dataset.aoItem = itemKey(of)
  const tools = document.createElement('span')
  tools.className = 'comment-tools'
  for (const verb of ['comment', 'ask']) {
    const button = document.createElement('button')
    button.dataset.verb = verb
    button.tabIndex = stop && verb === 'comment' ? 0 : -1
    tools.append(button)
  }
  el.append(tools, ...inside)
  return el
}

const option = (id: string) => item({ kind: 'option', of: 'q', id }, false)

/** A plan section holding a question of two options, then a second section. */
function page(): { button: (row: number, verb: 'comment' | 'ask') => HTMLButtonElement; question: HTMLElement } {
  const question = item({ kind: 'question', id: 'q' }, true, option('a'), option('b'))
  document.body.append(
    item({ kind: 'section', index: 0, heading: 'One' }, true, question),
    item({ kind: 'section', index: 1, heading: 'Two' }, true),
  )
  const rows = [...document.querySelectorAll('.comment-tools')]
  return {
    question,
    // Row 0 is the first section, 1 the question, 2 and 3 its options, 4 the second section.
    button: (row, verb) => rows[row]!.querySelector<HTMLButtonElement>(`[data-verb="${verb}"]`)!,
  }
}

const stops = () => [...document.querySelectorAll<HTMLButtonElement>('.comment-tools button')].filter((b) => b.tabIndex === 0)

afterEach(() => document.body.replaceChildren())

describe('roving', () => {
  it('roving_moves_between_items_and_verbs', () => {
    const { button } = page()
    const moves: [number, 'comment' | 'ask', string, number, 'comment' | 'ask'][] = [
      // Left and Right between Comment and Ask, stopping at the ends.
      [1, 'comment', 'ArrowRight', 1, 'ask'],
      [1, 'ask', 'ArrowRight', 1, 'ask'],
      [1, 'ask', 'ArrowLeft', 1, 'comment'],
      [1, 'comment', 'ArrowLeft', 1, 'comment'],
      // Up and Down between the question and its options, keeping the verb.
      [1, 'comment', 'ArrowDown', 2, 'comment'],
      [2, 'ask', 'ArrowDown', 3, 'ask'],
      [3, 'ask', 'ArrowDown', 3, 'ask'],
      [2, 'ask', 'ArrowUp', 1, 'ask'],
      [1, 'comment', 'ArrowUp', 1, 'comment'],
      // Home and End to the ends.
      [3, 'ask', 'Home', 1, 'comment'],
      [1, 'comment', 'End', 3, 'ask'],
      // Any other item stands alone, a section around a question included.
      [0, 'comment', 'ArrowDown', 0, 'comment'],
      [0, 'comment', 'End', 0, 'ask'],
      [4, 'ask', 'ArrowUp', 4, 'ask'],
    ]
    for (const [row, verb, key, toRow, toVerb] of moves) {
      expect(rove(button(row, verb), key), `${key} from ${row} ${verb}`).toBe(button(toRow, toVerb))
    }
    for (const key of ['Enter', ' ', 'Tab', 'a']) expect(rove(button(1, 'comment'), key), key).toBeUndefined()
  })

  it('roving_keeps_one_tab_stop_per_question', () => {
    const { button, question } = page()
    expect(toolsAround(button(3, 'ask'))).toHaveLength(3)
    makeStop(button(3, 'ask'))
    expect(stops()).toEqual([button(0, 'comment'), button(3, 'ask'), button(4, 'comment')])

    // A new version takes that option away: the question's own Comment is the stop again.
    const kept = button(1, 'comment')
    question.lastElementChild!.remove()
    keepStop(question)
    expect(stops()[1]).toBe(kept)
    expect(stops()).toHaveLength(3)
    // With a stop still there, it stays.
    makeStop(button(2, 'comment'))
    keepStop(question)
    expect(stops()[1]).toBe(button(2, 'comment'))
    // Two stops, as after an item was drawn anew: one stays, the one with focus if either has it.
    button(1, 'comment').tabIndex = 0
    button(2, 'comment').focus()
    keepStop(question)
    expect(stops()).toEqual([button(0, 'comment'), button(2, 'comment'), button(4, 'comment')])
    button(2, 'comment').blur()
    button(1, 'comment').tabIndex = 0
    keepStop(question)
    expect(stops()).toHaveLength(3)
  })
})
