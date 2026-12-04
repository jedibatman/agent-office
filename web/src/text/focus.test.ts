// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest'
import { focusInOrLost } from './focus'

afterEach(() => {
  document.body.replaceChildren()
})

function button(parent: HTMLElement): HTMLButtonElement {
  const b = document.createElement('button')
  parent.append(b)
  return b
}

describe('focusInOrLost', () => {
  it('focus_in_region_or_on_body_counts_elsewhere_does_not', () => {
    const region = document.createElement('section')
    document.body.append(region)
    const inside = button(region)
    const outside = button(document.body)

    expect(focusInOrLost(region)).toBe(true)
    inside.focus()
    expect(focusInOrLost(region)).toBe(true)
    outside.focus()
    expect(focusInOrLost(region)).toBe(false)
    expect(focusInOrLost(undefined)).toBe(false)
    outside.blur()
    expect(focusInOrLost(undefined)).toBe(true)
  })
})
