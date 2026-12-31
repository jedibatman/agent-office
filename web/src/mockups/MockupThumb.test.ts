import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { ApiError, fetchAsset } from '../api'
import type { ImageRef } from '../pages/shapes'
import MockupThumb from './MockupThumb.vue'
import { provideAssetPage } from './scope'

vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), fetchAsset: vi.fn() }))
const fetched = vi.mocked(fetchAsset)

const LOST = new ApiError(404, 'not_found', 'not_found')
const BROKEN = new ApiError(500, 'internal', 'no')

function draw(asset = 'a1') {
  const shown = ref(asset)
  const open = vi.fn()
  const w = mount(
    defineComponent(() => {
      provideAssetPage('p1')
      return () => h(MockupThumb, { name: 'One', images: [{ asset: shown.value, alt: 'Alt' }], onOpen: open })
    }),
    { attachTo: document.body },
  )
  return { w, shown, open, thumb: () => w.get('.mockup-open').element as HTMLButtonElement }
}

beforeEach(() => {
  vi.stubGlobal('createImageBitmap', vi.fn(async () => ({ width: 4, height: 2, close: vi.fn() })))
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ drawImage: vi.fn() } as never)
  fetched.mockReset().mockImplementation(async () => new Blob(['x']))
})

afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
  document.body.replaceChildren()
})

describe('MockupThumb', () => {
  it('thumbnail_keeps_focus_when_a_retry_finds_the_image_lost', async () => {
    fetched.mockRejectedValueOnce(BROKEN).mockRejectedValueOnce(LOST)
    const { w, open, thumb } = draw()
    await flushPromises()
    const again = w.get('.mockup-status button')
    ;(again.element as HTMLElement).focus()
    await again.trigger('click')
    await flushPromises()
    expect(w.text()).toContain('Mock-up no longer kept')
    // Unavailable, but still where you are, until focus leaves it.
    expect(document.activeElement).toBe(thumb())
    expect(thumb().disabled).toBe(false)
    expect(thumb().getAttribute('aria-disabled')).toBe('true')
    thumb().click()
    expect(open).not.toHaveBeenCalled()
    thumb().blur()
    await flushPromises()
    expect(thumb().disabled).toBe(true)
    w.unmount()
  })

  it('thumbnail_takes_focus_from_a_try_again_that_goes', async () => {
    fetched.mockRejectedValueOnce(BROKEN)
    const { w, shown, open, thumb } = draw()
    await flushPromises()
    ;(w.get('.mockup-status button').element as HTMLElement).focus()
    shown.value = 'a2'
    await flushPromises()
    expect(w.find('.mockup-status').exists()).toBe(false)
    expect(document.activeElement).toBe(thumb())
    // With focus elsewhere, an image changing takes none.
    thumb().blur()
    shown.value = 'a3'
    await flushPromises()
    expect(document.activeElement).toBe(document.body)
    thumb().click()
    expect(open).toHaveBeenCalledTimes(1)
    w.unmount()
  })

  it('thumbnail_shows_and_names_its_cover', async () => {
    const before: ImageRef = { asset: 'b1', alt: 'The old panel', label: 'Before' }
    const after: ImageRef = { asset: 'a1', alt: 'The new panel', label: 'After' }
    /** The asset drawn, the corner if there is one, and what the button is described by, each part on its own. */
    const drawn = async (images: ImageRef[]) => {
      fetched.mockClear()
      const w = mount(defineComponent(() => (provideAssetPage('p1'), () => h(MockupThumb, { name: 'One', images }))), { attachTo: document.body })
      await flushPromises()
      const ids = w.get('.mockup-open').attributes('aria-describedby')!.split(' ')
      return {
        asset: fetched.mock.calls.map(([, asset]) => asset),
        corner: w.find('.mockup-count').exists() ? w.get('.mockup-count') : undefined,
        described: ids.map((id) => document.getElementById(id)!),
        w,
      }
    }

    const marked = await drawn([before, { ...after, cover: true }])
    expect(marked.asset).toEqual(['a1'])
    expect(marked.corner?.text()).toBe('After, 2 of 2')
    // Seen in two boxes, read out as one: the words are one hidden span's.
    expect(marked.corner?.attributes('aria-hidden')).toBe('true')
    expect(marked.corner?.findAll('span').map((part) => part.text())).toEqual(['After', ', 2 of 2'])
    expect(marked.described.map((el) => el.textContent)).toEqual(['The new panel', 'After, 2 of 2'])
    for (const el of marked.described) expect([el.className, el.hasAttribute('data-ao-ui'), el.childElementCount]).toEqual(['sr-only', true, 0])
    marked.w.unmount()

    // None marked: the first frame, and the count, which describes the button itself.
    const plain = await drawn([before, after])
    expect(plain.asset).toEqual(['b1'])
    expect(plain.corner?.text()).toBe('2 frames')
    expect(plain.corner?.attributes('aria-hidden')).toBeUndefined()
    expect(plain.described.map((el) => el.textContent)).toEqual(['The old panel', '2 frames'])
    expect(plain.described[1]).toBe(plain.corner?.element)
    plain.w.unmount()

    // An only frame is shown anyway: there is nothing to name.
    const alone = await drawn([{ ...after, cover: true }])
    expect(alone.asset).toEqual(['a1'])
    expect(alone.corner).toBeUndefined()
    expect(alone.described.map((el) => el.textContent)).toEqual(['The new panel'])
    alone.w.unmount()
  })
})
