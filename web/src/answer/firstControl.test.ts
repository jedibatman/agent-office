import { describe, expect, it } from 'vitest'
import { firstControl } from './firstControl'

/** A form holding `parts` in order: a tag, `!` before it when disabled, `-` when not visible, `.fold` for a group's toggle, `.note` for the page's note. */
function form(...parts: string[]): HTMLElement {
  const el = document.createElement('div')
  for (const part of parts) {
    if (part === '.note') {
      const card = document.createElement('div')
      card.className = 'card note'
      card.append(form('textarea').children[0]!)
      el.append(card)
      continue
    }
    const control = document.createElement(part === '.fold' ? 'button' : part.replace(/^[!-]/, ''))
    if (part === '.fold') control.className = 'group-toggle'
    control.toggleAttribute('disabled', part.startsWith('!'))
    // jsdom lays nothing out.
    control.getClientRects = () => (part.startsWith('-') ? [] : [{}]) as unknown as DOMRectList
    el.append(control)
  }
  return el
}

describe('firstControl', () => {
  it.each([
    ['a choice after content buttons', ['button', '.fold', '!input', '-input', 'input', 'textarea'], 4],
    ['a text box', ['button', 'textarea', 'input'], 1],
    ['a group toggle when every input is folded away', ['button', '.fold', '-input', '.fold'], 1],
    ['a group toggle before the page note', ['button', '.fold', '-input', '.note'], 1],
    ['any button when there is neither', ['!button', '!input', 'button'], 2],
  ])('first_control_is_%s', (_, parts, at) => {
    const el = form(...parts)
    expect(firstControl(el)).toBe(el.children[at])
  })

  it('first_control_is_the_note_when_nothing_else_answers', () => {
    const el = form('button', '.fold', '.note')
    expect(firstControl(el)).toBe(el.querySelector('textarea'))
  })

  it('item_icons_never_take_change_answer_focus', () => {
    // An item's icons come before the form's other buttons, and are never what you answer with.
    const el = form('button')
    const tools = document.createElement('span')
    tools.className = 'comment-tools'
    tools.append(form('button').children[0]!)
    el.prepend(tools)
    expect(firstControl(el)).toBe(el.children[1])
    el.children[1]!.remove()
    expect(firstControl(el)).toBeUndefined()
  })

  it('first_control_of_an_empty_form_is_none', () => {
    expect(firstControl(form('!button'))).toBeUndefined()
  })
})
