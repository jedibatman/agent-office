import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { ApiError, fetchAsset } from '../api'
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
})
