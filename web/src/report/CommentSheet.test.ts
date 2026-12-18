import { mount } from '@vue/test-utils'
import { beforeAll, describe, expect, it } from 'vitest'
import { h } from 'vue'
import CommentSheet from './CommentSheet.vue'

// The bottom sheet (add-comment-popover D15, D29): a labelled non-modal
// dialog holding a thread or the compose box. jsdom has no top layer, so
// `showPopover` is a no-op here; its place is checked in the browser
// (`comments.spec.ts`).

beforeAll(() => {
  if (typeof HTMLElement.prototype.showPopover !== 'function') HTMLElement.prototype.showPopover = function () {}
})

function sheet() {
  return mount(CommentSheet, {
    props: { label: 'Thread: cache key is' },
    slots: { default: () => h('p', { class: 'inside' }, 'The thread.') },
    attachTo: document.body,
  })
}

describe('CommentSheet', () => {
  it('comment_sheet_is_a_labelled_dialog_that_closes', async () => {
    const w = sheet()
    expect(w.attributes('role')).toBe('dialog')
    expect(w.attributes('aria-label')).toBe('Thread: cache key is')
    expect(w.attributes('aria-modal')).toBeUndefined()
    expect(w.attributes('popover')).toBe('manual')
    expect(w.find('.inside').text()).toBe('The thread.')
    // Placed by the stylesheet alone: fixed to the bottom edge.
    expect(w.findAll('[style]')).toHaveLength(0)
    // The grab bar is drawn for looks only.
    expect(w.find('.comment-sheet-grab').attributes('aria-hidden')).toBe('true')

    const close = w.findAll('button').find((b) => b.attributes('aria-label') === 'Close')
    expect(close).toBeDefined()
    await close?.trigger('click')
    expect(w.emitted('close')).toHaveLength(1)

    // Escape closes it, unless something inside took the key first (a reply box's own Escape).
    await w.find('.inside').trigger('keydown', { key: 'Escape' })
    expect(w.emitted('close')).toHaveLength(2)
    const taken = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })
    taken.preventDefault()
    w.find('.inside').element.dispatchEvent(taken)
    expect(w.emitted('close')).toHaveLength(2)
    await w.find('.inside').trigger('keydown', { key: 'Enter' })
    expect(w.emitted('close')).toHaveLength(2)
    w.unmount()
  })
})
