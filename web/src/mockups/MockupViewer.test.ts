import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick } from 'vue'
import MockupViewer from './MockupViewer.vue'
import type { ViewerItem } from './scope'

const frame = (asset: string, label?: string) => ({ asset, alt: `Alt of ${asset}`, ...(label ? { label } : {}) })
const ITEMS: ViewerItem[] = [
  { id: 'a', name: 'Option one', images: [frame('a1', 'Before'), frame('a2', 'After')] },
  { id: 'none', name: 'No image', images: [] },
  { id: 'b', name: 'Option two', images: [frame('b1')] },
  { id: 'c', name: 'Option three', images: [frame('c1')] },
]

beforeEach(() => {
  // jsdom draws no modal dialogs.
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.open = false
  }
})

afterEach(() => {
  document.body.replaceChildren()
})

async function open(id: string, props: Record<string, unknown> = {}, canvas: unknown = true) {
  const w = mount(MockupViewer, {
    props: { items: ITEMS, pickable: () => true, picked: () => false, ...props },
    global: { stubs: { MockupCanvas: canvas as never } },
    attachTo: document.body,
  })
  await w.vm.open(id)
  await nextTick()
  const button = (name: string) => w.findAll('button').find((b) => b.text() === name)
  const key = async (k: string, init: KeyboardEventInit = {}, on: Element = document.activeElement ?? document.body) => {
    on.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true, ...init }))
    await nextTick()
  }
  const buttons = () => w.findAll('button').map((b) => b.text())
  const live = () => w.get('[aria-live="polite"]').text()
  const place = () => w.find('.mockup-place').text()
  const shown = () => [w.get('h2').text(), w.get('.mockup-caption').text()]
  return { w, button, key, buttons, live, place, shown }
}

describe('MockupViewer', () => {
  it('viewer_opened_again_at_once_stays_open', async () => {
    const v = await open('a')
    const dialog = v.w.get('dialog').element as HTMLDialogElement
    await v.key('Escape')
    expect(dialog.open).toBe(false)
    await v.w.vm.open('b')
    // The browser tells of the first close only now.
    dialog.dispatchEvent(new Event('close'))
    await nextTick()
    expect(dialog.open).toBe(true)
    expect(v.shown()).toEqual(['Option two', 'Alt of b1'])
    expect(v.w.emitted('closed')).toEqual([['a']])
    // One the browser closed itself is closed.
    dialog.close()
    dialog.dispatchEvent(new Event('close'))
    await nextTick()
    expect(v.w.emitted('closed')).toEqual([['a'], ['b']])
    v.w.unmount()
  })

  it('viewer_steps_only_items_with_images', async () => {
    const v = await open('b')
    expect(document.activeElement?.textContent).toBe('Close')
    expect(v.shown()).toEqual(['Option two', 'Alt of b1'])
    expect(v.place()).toBe('2 of 3')
    expect(v.live()).toBe('')
    await v.key('ArrowLeft')
    expect(v.shown()).toEqual(['Option one', 'Alt of a1'])
    expect(v.live()).toBe('Option one, 1 of 3')
    // No wrap at either end, by key or button.
    await v.key('ArrowLeft')
    expect(v.place()).toBe('1 of 3')
    expect(v.button('Previous')?.attributes('aria-disabled')).toBe('true')
    await v.button('Previous')?.trigger('click')
    expect(v.place()).toBe('1 of 3')
    await v.button('Next')?.trigger('click')
    expect(v.shown()[0]).toBe('Option two')
    await v.key('ArrowRight')
    expect(v.shown()[0]).toBe('Option three')
    expect(v.live()).toBe('Option three, 3 of 3')
    await v.key('ArrowRight')
    expect(v.place()).toBe('3 of 3')
    expect(v.button('Next')?.attributes('aria-disabled')).toBe('true')

    // Focus stays where it was, and the last item shown is named on close.
    expect(document.activeElement?.textContent).toBe('Close')
    await v.key('Escape')
    expect(v.w.emitted('closed')).toEqual([['c']])
    expect(v.w.find('h2').exists()).toBe(false)
    // Closed, it hears no keys.
    await v.key('ArrowLeft')
    expect(v.w.find('h2').exists()).toBe(false)

    // An only item has nothing to step to.
    const alone = await open('b', { items: [ITEMS[1]!, ITEMS[2]!] })
    expect(alone.buttons()).toEqual(['Pick This', 'Close'])
    expect(alone.w.find('.mockup-place').exists()).toBe(false)
  })

  it('viewer_number_keys_switch_frames', async () => {
    const v = await open('a')
    const pressed = () => v.w.findAll('.mockup-frames button').map((b) => [b.text(), b.attributes('aria-pressed')])
    expect(pressed()).toEqual([['Before', 'true'], ['After', 'false']])
    await v.key('2')
    expect(pressed()).toEqual([['Before', 'false'], ['After', 'true']])
    expect(v.shown()).toEqual(['Option one', 'Alt of a2'])
    // A frame it doesn't have changes nothing.
    for (const k of ['3', '4', '5', '0']) await v.key(k)
    expect(v.shown()[1]).toBe('Alt of a2')
    // Each item opens on its first frame.
    await v.key('ArrowRight')
    expect(v.w.find('.mockup-frames').exists()).toBe(false)
    await v.key('ArrowLeft')
    expect(v.shown()[1]).toBe('Alt of a1')
    await v.w.findAll('.mockup-frames button')[1]?.trigger('click')
    expect(v.shown()[1]).toBe('Alt of a2')
  })

  it('viewer_leaves_typing_and_shortcuts_alone', async () => {
    const v = await open('b')
    // A text box in the view, and any control of a dialog above it (the finder).
    const inside = document.createElement('textarea')
    v.w.element.append(inside)
    const above = document.createElement('button')
    document.body.append(above)
    for (const el of [inside, above]) {
      el.focus()
      for (const k of ['ArrowLeft', 'ArrowRight']) {
        await v.key(k)
        expect(v.shown()[0], `${el.tagName} ${k}`).toBe('Option two')
      }
    }
    v.button('Close')?.element.focus()
    // The browser's own shortcuts: back, a tab by number.
    for (const mod of [{ metaKey: true }, { ctrlKey: true }, { altKey: true }]) await v.key('ArrowLeft', mod)
    expect(v.shown()[0]).toBe('Option two')
    await v.key('ArrowLeft')
    await v.key('2', { metaKey: true })
    expect(v.shown()).toEqual(['Option one', 'Alt of a1'])
  })

  it('viewer_keeps_its_item_on_a_new_version', async () => {
    const v = await open('b')
    // Its image changes, and it moves in the list.
    const changed = { ...ITEMS[2]!, images: [frame('b9')] }
    await v.w.setProps({ items: [changed, ITEMS[0]!] })
    expect(v.shown()).toEqual(['Option two', 'Alt of b9'])
    expect(v.place()).toBe('1 of 2')
    // Its images go: it stays open, says so, and offers only Close.
    await v.w.setProps({ items: [{ ...changed, images: [] }, ITEMS[0]!] })
    expect(v.w.get('.mockup-stage').text()).toBe('This mock-up was removed in a new version.')
    expect(v.w.get('h2').text()).toBe('Option two')
    expect(v.buttons()).toEqual(['Close'])
    expect(document.activeElement?.textContent).toBe('Close')
    await v.key('ArrowRight')
    expect(v.buttons()).toEqual(['Close'])
    // So does the whole list going.
    await v.w.setProps({ items: [] })
    expect(v.w.get('h2').text()).toBe('Option two')
    expect(v.w.emitted('closed')).toBeUndefined()
    // A version that brings them back shows them again.
    await v.w.setProps({ items: ITEMS })
    expect(v.shown()).toEqual(['Option two', 'Alt of b1'])
  })

  it('viewer_keeps_a_focused_control_an_agent_takes_away', async () => {
    for (const name of ['Next', 'Previous', 'Pick This', 'After']) {
      const v = await open('a')
      await v.key('ArrowRight')
      if (name === 'After') await v.key('ArrowLeft')
      v.button(name)?.element.focus()
      await v.w.setProps({ items: [] })
      expect(document.activeElement?.textContent, name).toBe(name)
      expect(v.buttons()).toEqual([name, 'Close'])
      expect(v.button(name)?.attributes('aria-disabled')).toBe('true')
      await v.button(name)?.trigger('click')
      expect(v.w.emitted('pick')).toBeUndefined()
      // It goes once focus leaves it.
      v.button('Close')?.element.focus()
      await nextTick()
      expect(v.buttons()).toEqual(['Close'])
      v.w.unmount()
    }
  })

  it('viewer_takes_focus_from_a_try_again_that_goes', async () => {
    // A canvas that failed: its Try Again has focus when the picture under it changes or goes.
    const Failed = defineComponent({
      props: ['asset'],
      emits: ['state'],
      setup: (_, { emit }) => () => h('button', { class: 'again', onClick: () => emit('state', 'loading') }, 'Try Again'),
    })
    for (const how of ['retry', 'step', 'changed', 'removed']) {
      const v = await open('b', {}, Failed)
      const again = v.w.get('.again')
      ;(again.element as HTMLElement).focus()
      if (how === 'retry') await again.trigger('click')
      if (how === 'step') await v.key('ArrowRight')
      if (how === 'changed') await v.w.setProps({ items: [{ ...ITEMS[2]!, images: [frame('b9')] }] })
      if (how === 'removed') await v.w.setProps({ items: [] })
      expect(document.activeElement?.textContent, how).toBe('Close')
      v.w.unmount()
    }
  })

  it('viewer_picture_goes_ahead_of_the_thumbnails', async () => {
    const asked: unknown[] = []
    const Canvas = defineComponent({ props: { asset: String, front: Boolean }, setup: (p) => () => (asked.push([p.asset, p.front]), h('i')) })
    const v = await open('b', {}, Canvas)
    await v.key('ArrowRight')
    expect(asked).toEqual([['b1', true], ['c1', true]])
  })

  it('viewer_pick_this_follows_the_control', async () => {
    const picked = new Set(['b'])
    const v = await open('b', { picked: (id: string) => picked.has(id) })
    expect(v.button('Pick This')?.attributes('aria-pressed')).toBe('true')
    await v.key('ArrowRight')
    expect(v.button('Pick This')?.attributes('aria-pressed')).toBe('false')
    await v.button('Pick This')?.trigger('click')
    expect(v.w.emitted('pick')).toEqual([['c']])
    // Read-only, or an ask: none.
    await v.w.setProps({ pickable: () => false })
    expect(v.buttons()).toEqual(['Previous', 'Next', 'Close'])
  })

  it('viewer_marks_its_own_text', async () => {
    const v = await open('a')
    await v.key('ArrowRight')
    await v.key('ArrowLeft')
    for (const b of v.w.findAll('button')) expect(b.attributes(), b.text()).toHaveProperty('data-ao-ui')
    for (const s of ['.mockup-place', '[aria-live]']) expect(v.w.get(s).attributes(), s).toHaveProperty('data-ao-ui')
    for (const s of ['h2', '.mockup-caption']) expect(v.w.get(s).element.closest('[data-ao-ui]'), s).toBeNull()
    await v.w.setProps({ items: [] })
    expect(v.w.get('.mockup-stage p').attributes()).toHaveProperty('data-ao-ui')
  })
})
