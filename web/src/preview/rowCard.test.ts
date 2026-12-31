import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import { pinForTest } from '../top/pinForTest'
import { cardPlace, useRowCard } from './rowCard'

// What the top bar growing does to an open page card (reload-after-update
// D2). When cards open and close is checked in the browser (`preview.spec.ts`).

let pinned: ReturnType<typeof pinForTest>

beforeEach(() => {
  pinned = pinForTest(53)
})
afterEach(() => pinned.stop())

/** A row with its card open, on a page scrolled to `scroll`. */
async function openRow(scroll: number) {
  vi.stubGlobal('scrollY', scroll)
  let card!: ReturnType<typeof useRowCard>
  const w = mount(
    defineComponent({
      setup() {
        const row = ref<HTMLElement>()
        card = useRowCard(row, () => undefined)
        return () => h('div', { ref: row, onClick: card.onClick }, h('span', { class: 'row-type' }))
      },
    }),
    { attachTo: document.body },
  )
  await w.find('.row-type').trigger('click')
  expect(card.open.value).toBe(true)
  return { w, card }
}

const scrolled = () => document.dispatchEvent(new Event('scroll'))

describe('useRowCard', () => {
  it('keeps a card where it is on a scrolled page, and open through the scroll that did it', async () => {
    const { w, card } = await openRow(400)
    const before = cardPlace.value
    pinned.grow(103)
    expect(window.scrollY).toBe(450)
    expect(cardPlace.value, 'its row stayed in the window').toBe(before)
    scrolled()
    await nextTick()
    expect(card.open.value).toBe(true)
    // The next scroll is yours.
    scrolled()
    expect(card.open.value).toBe(false)
    w.unmount()
  })

  it('places a card again when the page was pushed down, and closes it on your next scroll', async () => {
    const { w, card } = await openRow(0)
    const before = cardPlace.value
    pinned.grow(103)
    expect(cardPlace.value).toBe(before + 1)
    expect(card.open.value).toBe(true)
    scrolled()
    expect(card.open.value).toBe(false)
    w.unmount()
  })
})
