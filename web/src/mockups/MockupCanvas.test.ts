import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import { ApiError, fetchAsset } from '../api'
import MockupCanvas from './MockupCanvas.vue'
import { provideAssetPage } from './scope'

vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), fetchAsset: vi.fn() }))
const fetched = vi.mocked(fetchAsset)

const drawImage = vi.fn()
const bitmap = (width = 40, height = 20) => ({ width, height, close: vi.fn() })
let make: ReturnType<typeof vi.fn>
let logged: ReturnType<typeof vi.spyOn>[]

/** The canvas on a page, as PageView holds it; `props` can change, `pageId` can move on, and `publish` brings a new version naming `assets`. */
function draw(props: Record<string, unknown> = {}) {
  const own = ref<Record<string, unknown>>({ asset: 'a1', box: { width: 100, height: 100 }, labelledBy: 'cap', ...props })
  const pageId = ref('p1')
  const shown = ref(true)
  const version = (n: number, assets: string[]) => ({ created_ms: 1, version: n, data: { images: assets.map((asset) => ({ asset })) } })
  const page = ref(version(1, ['a1']))
  const publish = (...assets: string[]) => (page.value = version(page.value.version + 1, assets))
  const Page = defineComponent(() => {
    provideAssetPage(pageId, page)
    return () => (shown.value ? h(MockupCanvas, own.value as never) : null)
  })
  const w = mount(Page)
  return { w, own, shown, pageId, page, publish, state: () => w.get('canvas').attributes('data-ao-mockup') }
}

beforeEach(() => {
  make = vi.fn(async () => bitmap())
  vi.stubGlobal('createImageBitmap', make)
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ drawImage } as never)
  logged = [vi.spyOn(console, 'error'), vi.spyOn(console, 'warn')]
  fetched.mockReset().mockImplementation(async () => new Blob(['x']))
  drawImage.mockReset()
})

afterEach(() => {
  for (const spy of logged) expect(spy).not.toHaveBeenCalled()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('MockupCanvas', () => {
  it('canvas_draws_and_closes_its_bitmap', async () => {
    const drawn = bitmap(40, 20)
    make.mockResolvedValueOnce(drawn)
    const { w, state } = draw()
    expect(state()).toBe('loading')
    await flushPromises()
    expect(state()).toBe('drawn')
    const canvas = w.get('canvas').element as HTMLCanvasElement
    expect([canvas.width, canvas.height]).toEqual([40, 20])
    expect(drawImage).toHaveBeenCalledWith(drawn, 0, 0)
    expect(drawn.close).toHaveBeenCalledTimes(1)
    // Named by its caption, and sized by classes alone.
    expect(w.get('canvas').attributes()).toMatchObject({ role: 'img', 'aria-labelledby': 'cap' })
    expect(w.html()).not.toContain('style=')
    // Its pixels go with it.
    w.unmount()
    expect(canvas.width).toBe(0)
  })

  it('canvas_gone_mid_fetch_draws_nothing', async () => {
    let arrive!: (b: Blob) => void
    let fail!: (e: Error) => void
    fetched.mockReturnValueOnce(new Promise((done) => (arrive = done)))
    const first = draw()
    first.shown.value = false
    await nextTick()
    arrive(new Blob(['x']))
    await flushPromises()
    expect(make).not.toHaveBeenCalled()
    first.w.unmount()

    fetched.mockReturnValueOnce(new Promise((_, no) => (fail = no)))
    const second = draw()
    second.w.unmount()
    fail(new ApiError(500, 'internal', 'no'))
    await flushPromises()
    expect(drawImage).not.toHaveBeenCalled()
  })

  it('canvas_gone_mid_decode_draws_nothing_and_closes_the_bitmap', async () => {
    let decoded!: (b: unknown) => void
    make.mockReturnValueOnce(new Promise((done) => (decoded = done)))
    const { w } = draw()
    await flushPromises()
    expect(make).toHaveBeenCalledTimes(1)
    w.unmount()
    const late = bitmap()
    decoded(late)
    await flushPromises()
    expect(late.close).toHaveBeenCalledTimes(1)
    expect(drawImage).not.toHaveBeenCalled()
  })

  it('canvas_empties_while_its_next_image_loads', async () => {
    const { w, own, state } = draw()
    await flushPromises()
    const el = w.get('canvas').element as HTMLCanvasElement
    expect([el.width, el.height]).toEqual([40, 20])
    let decoded!: (b: unknown) => void
    make.mockReturnValueOnce(new Promise((done) => (decoded = done)))
    own.value = { ...own.value, asset: 'a2' }
    await flushPromises()
    expect(state()).toBe('loading')
    expect([el.width, el.height]).toEqual([0, 0])
    decoded(bitmap(7, 7))
    await flushPromises()
    expect([el.width, el.height]).toEqual([7, 7])
    w.unmount()
  })

  it('canvas_shows_the_newest_image_only', async () => {
    let decoded!: (b: unknown) => void
    make.mockReturnValueOnce(new Promise((done) => (decoded = done)))
    const { w, own, state } = draw()
    await flushPromises()
    own.value = { ...own.value, asset: 'a2' }
    await flushPromises()
    const old = bitmap(1, 1)
    const next = bitmap(7, 7)
    make.mockResolvedValueOnce(next)
    decoded(old)
    await flushPromises()
    expect(drawImage.mock.calls).toEqual([[next, 0, 0]])
    expect(old.close).toHaveBeenCalledTimes(1)
    expect(state()).toBe('drawn')
    w.unmount()
  })

  /** A screen whose pixel ratio the test sets: each query hears once that it stopped matching. */
  function screenAt(first: number) {
    const heard = new Map<string, Set<() => void>>()
    vi.stubGlobal('devicePixelRatio', first)
    vi.stubGlobal('matchMedia', (query: string) => {
      const mine = heard.get(query) ?? new Set()
      heard.set(query, mine)
      return { addEventListener: (_: string, f: () => void) => mine.add(f), removeEventListener: (_: string, f: () => void) => mine.delete(f) }
    })
    return {
      move(ratio: number) {
        const old = `(resolution: ${window.devicePixelRatio}dppx)`
        vi.stubGlobal('devicePixelRatio', ratio)
        for (const f of [...(heard.get(old) ?? [])]) f()
      },
      listeners: () => [...heard].flatMap(([query, mine]) => [...mine].map(() => query)),
    }
  }

  it('canvas_draws_again_at_each_new_pixel_ratio', async () => {
    const screen = screenAt(1)
    make.mockImplementation(async (_: unknown, to?: { resizeWidth: number; resizeHeight: number }) => (to ? bitmap(to.resizeWidth, to.resizeHeight) : bitmap(1000, 1000)))
    const { w } = draw()
    await flushPromises()
    const el = w.get('canvas').element as HTMLCanvasElement
    expect(el.width).toBe(100)
    for (const ratio of [2, 3, 1]) {
      screen.move(ratio)
      await flushPromises()
      expect(el.width).toBe(100 * ratio)
      expect(screen.listeners()).toEqual([`(resolution: ${ratio}dppx)`])
    }
    // From the bytes it has.
    expect(fetched).toHaveBeenCalledTimes(1)
    w.unmount()
    expect(screen.listeners()).toEqual([])
  })

  it('canvas_keeps_the_newest_pixel_ratio_only', async () => {
    const screen = screenAt(1)
    const { w, state } = draw()
    await flushPromises()
    drawImage.mockReset()
    let decoded!: (b: unknown) => void
    make.mockReturnValueOnce(new Promise((done) => (decoded = done)))
    screen.move(2)
    await flushPromises()
    screen.move(3)
    const [old, next] = [bitmap(2, 2), bitmap(3, 3)]
    make.mockResolvedValueOnce(next)
    decoded(old)
    await flushPromises()
    expect(drawImage.mock.calls).toEqual([[next, 0, 0]])
    expect(old.close).toHaveBeenCalledTimes(1)
    expect((w.get('canvas').element as HTMLCanvasElement).width).toBe(3)
    expect(state()).toBe('drawn')
    w.unmount()
  })

  it('new_pixel_ratio_does_not_retry_a_failed_image', async () => {
    const screen = screenAt(1)
    fetched.mockRejectedValueOnce(new ApiError(500, 'internal', 'no'))
    const { w, state } = draw()
    await flushPromises()
    screen.move(2)
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(1)
    expect(state()).toBe('failed')
    w.unmount()
  })

  it('missing_image_offers_no_retry_and_a_failed_one_does', async () => {
    fetched.mockRejectedValueOnce(new ApiError(404, 'not_found', 'not_found'))
    const missing = draw({ labelledBy: undefined, alt: 'A <b>plan</b>' })
    await flushPromises()
    expect(missing.state()).toBe('missing')
    expect(missing.w.text()).toContain('Mock-up no longer kept')
    expect(missing.w.text()).toContain('A <b>plan</b>')
    expect(missing.w.find('button').exists()).toBe(false)
    missing.w.unmount()

    fetched.mockRejectedValueOnce(new ApiError(500, 'internal', 'no'))
    const failed = draw()
    await flushPromises()
    expect(failed.state()).toBe('failed')
    expect(failed.w.text()).toContain("Mock-up didn't load")
    const before = fetched.mock.calls.length
    await failed.w.get('button').trigger('click')
    await flushPromises()
    expect(fetched.mock.calls.length).toBe(before + 1)
    expect(failed.state()).toBe('drawn')
    failed.w.unmount()
  })

  it('bytes_that_do_not_decode_are_fetched_again_on_retry', async () => {
    make.mockRejectedValueOnce(new DOMException('not an image', 'InvalidStateError'))
    const { w, own, state } = draw()
    await flushPromises()
    expect(state()).toBe('failed')
    expect(fetched).toHaveBeenCalledTimes(1)
    // A new size alone tries nothing again: only Try Again does.
    own.value = { ...own.value, box: { width: 50, height: 50 } }
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(1)
    await w.get('button').trigger('click')
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(2)
    expect(state()).toBe('drawn')
    w.unmount()
  })

  it('leaving_a_page_lets_go_of_its_bytes', async () => {
    const first = draw()
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(1)
    first.w.unmount()
    // Back on the page: a new view of it, so a new fetch.
    const second = draw()
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(2)
    // The view moves to another page without unmounting, and back.
    second.pageId.value = 'p2'
    second.shown.value = false
    await flushPromises()
    second.pageId.value = 'p1'
    second.shown.value = true
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(3)
    second.w.unmount()
  })

  it('new_version_lets_go_of_images_it_does_not_name', async () => {
    const { w, own, publish, page, state } = draw()
    await flushPromises()
    const show = async (asset: string) => {
      own.value = { ...own.value, asset }
      await flushPromises()
      expect(state()).toBe('drawn')
    }
    // Named still, `a1` is kept; the same version read again changes nothing.
    publish('a1', 'a2')
    await show('a2')
    page.value = { ...page.value, data: { images: [] } }
    await show('a1')
    expect(fetched.mock.calls).toEqual([['p1', 'a1'], ['p1', 'a2']])
    // Not named, `a1` goes, and is fetched again once a later version names it.
    publish('a2')
    await show('a2')
    expect(fetched).toHaveBeenCalledTimes(2)
    publish('a1', 'a2')
    await show('a1')
    expect(fetched.mock.calls.slice(2)).toEqual([['p1', 'a1']])
    w.unmount()
  })

  it('image_let_go_mid_fetch_draws_nothing_and_is_not_kept', async () => {
    const arrive: ((b: Blob) => void)[] = []
    fetched.mockImplementation(() => new Promise((done) => arrive.push(done)))
    const { w, shown, publish, state } = draw()
    publish()
    shown.value = false
    await flushPromises()
    // Named again before the old fetch lands: a fetch of its own, and only that one is drawn.
    publish('a1')
    shown.value = true
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(2)
    arrive[0]!(new Blob(['old']))
    await flushPromises()
    expect(make).not.toHaveBeenCalled()
    expect(state()).toBe('loading')
    arrive[1]!(new Blob(['new']))
    await flushPromises()
    expect(make).toHaveBeenCalledTimes(1)
    expect(state()).toBe('drawn')
    w.unmount()
  })

  it('image_let_go_mid_decode_closes_its_bitmap', async () => {
    let decoded!: (b: unknown) => void
    make.mockReturnValueOnce(new Promise((done) => (decoded = done)))
    const { w, own, publish, state } = draw()
    await flushPromises()
    publish('a2')
    own.value = { ...own.value, asset: 'a2' }
    await flushPromises()
    const [old, next] = [bitmap(1, 1), bitmap(7, 7)]
    make.mockResolvedValueOnce(next)
    decoded(old)
    await flushPromises()
    expect(old.close).toHaveBeenCalledTimes(1)
    expect(drawImage.mock.calls).toEqual([[next, 0, 0]])
    expect(state()).toBe('drawn')
    w.unmount()
  })

  it('missing_image_is_tried_again_on_a_new_version_and_a_failed_one_is_not', async () => {
    const lost = new ApiError(404, 'not_found', 'not_found')
    fetched.mockRejectedValueOnce(lost).mockRejectedValueOnce(lost)
    const missing = draw()
    await flushPromises()
    expect(missing.state()).toBe('missing')
    // Still lost, and it says so all the while.
    missing.publish('a1')
    await nextTick()
    expect(missing.state()).toBe('missing')
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(2)
    expect(missing.state()).toBe('missing')
    // The same version read again tries nothing.
    missing.page.value = { ...missing.page.value }
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(2)
    missing.publish('a1')
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(3)
    expect(missing.state()).toBe('drawn')
    expect(missing.w.text()).toBe('')
    missing.w.unmount()

    fetched.mockReset().mockRejectedValueOnce(new ApiError(500, 'internal', 'no'))
    const failed = draw()
    await flushPromises()
    failed.publish('a1')
    await flushPromises()
    expect(fetched).toHaveBeenCalledTimes(1)
    expect(failed.state()).toBe('failed')
    failed.w.unmount()
  })
})
