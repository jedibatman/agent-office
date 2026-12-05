import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { h } from 'vue'
import Tip, { TIP_DELAY_MS } from './Tip.vue'

function draw() {
  return mount(Tip, {
    props: { text: 'Pin Plan A' },
    slots: { default: () => h('button', { type: 'button', 'aria-label': 'Pin Plan A' }, 'P') },
    attachTo: document.body,
  })
}

const tip = (w: ReturnType<typeof draw>) => w.find('.tip')
const escape = () => document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))

/** Each real move lands somewhere new, as a person's pointer does. */
let at = 0
const moved = () => ({ screenX: (at += 7), screenY: at })

describe('Tip', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    vi.useRealTimers()
    document.body.innerHTML = ''
  })

  it('tip_shows_after_rest_and_on_focus', async () => {
    expect(TIP_DELAY_MS).toBe(150)
    const w = draw()
    expect(tip(w).exists()).toBe(false)
    // Pointer rest: nothing before the delay, the tip after it.
    await w.find('.tip-anchor').trigger('pointerenter')
    await w.find('.tip-anchor').trigger('pointermove', moved())
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS - 1)
    expect(tip(w).exists()).toBe(false)
    await vi.advanceTimersByTimeAsync(1)
    expect(tip(w).exists()).toBe(true)
    expect(tip(w).text()).toBe('Pin Plan A')
    // It repeats the control's name, so assistive technology hears the name once.
    expect(tip(w).attributes('aria-hidden')).toBe('true')
    w.unmount()

    // Keyboard focus: at once.
    const v = draw()
    v.find('button').element.focus()
    await v.vm.$nextTick()
    expect(tip(v).exists()).toBe(true)
  })

  it('tip_ignores_enter_without_a_move', async () => {
    const w = draw()
    const anchor = w.find('.tip-anchor')
    // The pointer last moved somewhere else, then stayed still.
    const still = moved()
    document.dispatchEvent(new MouseEvent('pointermove', { ...still, bubbles: true }))
    // The control slides in under it: the browser says the pointer entered
    // and moved, at the place it already was.
    await anchor.trigger('pointerenter')
    await anchor.trigger('pointermove', still)
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS * 3)
    expect(tip(w).exists()).toBe(false)
    // The person moves the pointer: the rest starts then.
    await anchor.trigger('pointermove', moved())
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS - 1)
    expect(tip(w).exists()).toBe(false)
    await vi.advanceTimersByTimeAsync(1)
    expect(tip(w).exists()).toBe(true)
  })

  it('tip_hides_on_leave_blur_and_escape', async () => {
    const w = draw()
    const anchor = w.find('.tip-anchor')
    const button = w.find('button').element as HTMLButtonElement

    // Rest, then leave.
    await anchor.trigger('pointerenter')
    await anchor.trigger('pointermove', moved())
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS)
    expect(tip(w).exists()).toBe(true)
    await anchor.trigger('pointerleave')
    expect(tip(w).exists()).toBe(false)

    // A leave before the delay: it never shows.
    await anchor.trigger('pointerenter')
    await anchor.trigger('pointermove', moved())
    await anchor.trigger('pointerleave')
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS * 2)
    expect(tip(w).exists()).toBe(false)

    // Focus, then blur.
    button.focus()
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(true)
    button.blur()
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(false)

    // Focus, then Escape: hidden, and focus stays where it was.
    button.focus()
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(true)
    escape()
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(false)
    expect(document.activeElement).toBe(button)

    // Rest, then Escape without moving the pointer.
    button.blur()
    await anchor.trigger('pointerenter')
    await anchor.trigger('pointermove', moved())
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS)
    expect(tip(w).exists()).toBe(true)
    escape()
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(false)
    // It stays dismissed while the pointer rests, and comes back on the next visit.
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS * 2)
    expect(tip(w).exists()).toBe(false)
    await anchor.trigger('pointerleave')
    await anchor.trigger('pointerenter')
    await anchor.trigger('pointermove', moved())
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS)
    expect(tip(w).exists()).toBe(true)
  })

  it('tip_leaves_an_escape_a_dialog_took', async () => {
    const w = draw()
    await w.find('.tip-anchor').trigger('pointerenter')
    await w.find('.tip-anchor').trigger('pointermove', moved())
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS)
    expect(tip(w).exists()).toBe(true)
    // An open confirm dialog closes itself on this Escape and says so: the tip stays.
    const taken = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })
    taken.preventDefault()
    document.dispatchEvent(taken)
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(true)
    // The next Escape is the tip's.
    escape()
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(false)
  })

  it('tip_stays_while_pointer_is_on_it', async () => {
    const w = draw()
    const anchor = w.find('.tip-anchor')
    await anchor.trigger('pointerenter')
    await anchor.trigger('pointermove', moved())
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS)
    expect(tip(w).exists()).toBe(true)
    // The tip is inside the anchor, so moving onto it is not a leave.
    expect(anchor.element.contains(tip(w).element)).toBe(true)
    await tip(w).trigger('pointerover')
    await tip(w).trigger('pointermove')
    await vi.advanceTimersByTimeAsync(10_000)
    expect(tip(w).exists()).toBe(true)
    // Focus leaving does not take it away while the pointer is still on it.
    const button = w.find('button').element as HTMLButtonElement
    button.focus()
    button.blur()
    await w.vm.$nextTick()
    expect(tip(w).exists()).toBe(true)
  })

  it('tip_ignores_focus_that_is_not_keyboard_focus', async () => {
    // Focus from a click: the browser says it is not `:focus-visible`.
    const matches = Element.prototype.matches
    const spy = vi.spyOn(Element.prototype, 'matches').mockImplementation(function (this: Element, selector: string) {
      return selector === ':focus-visible' ? false : matches.call(this, selector)
    })
    try {
      const w = draw()
      const button = w.find('button').element as HTMLButtonElement
      button.focus()
      await w.vm.$nextTick()
      expect(document.activeElement).toBe(button)
      expect(tip(w).exists()).toBe(false)
      await vi.advanceTimersByTimeAsync(TIP_DELAY_MS * 2)
      expect(tip(w).exists()).toBe(false)
      expect(spy).toHaveBeenCalledWith(':focus-visible')
    } finally {
      spy.mockRestore()
    }
  })

  it('tip_cleans_up_on_unmount', async () => {
    // Unmounted while the rest timer is pending: the timer goes with it.
    const w = draw()
    await w.find('.tip-anchor').trigger('pointerenter')
    await w.find('.tip-anchor').trigger('pointermove', moved())
    expect(vi.getTimerCount()).toBe(1)
    w.unmount()
    expect(vi.getTimerCount()).toBe(0)
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS * 2)
    expect(document.querySelector('.tip')).toBeNull()

    // Unmounted while the tip shows: its Escape listener on the document goes too.
    const add = vi.spyOn(document, 'addEventListener')
    const remove = vi.spyOn(document, 'removeEventListener')
    try {
      const v = draw()
      await v.find('.tip-anchor').trigger('pointerenter')
      await v.find('.tip-anchor').trigger('pointermove', moved())
      await vi.advanceTimersByTimeAsync(TIP_DELAY_MS)
      expect(tip(v).exists()).toBe(true)
      const listener = add.mock.calls.find(([type]) => type === 'keydown')?.[1]
      expect(listener).toBeDefined()
      v.unmount()
      expect(remove).toHaveBeenCalledWith('keydown', listener)
      expect(vi.getTimerCount()).toBe(0)
      await vi.advanceTimersByTimeAsync(TIP_DELAY_MS * 2)
      escape()
      expect(document.querySelector('.tip')).toBeNull()
    } finally {
      add.mockRestore()
      remove.mockRestore()
    }
  })
})
