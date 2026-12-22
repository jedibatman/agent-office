import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiError } from '../api'
import { assetBlob, decode, forgetAsset, forgetPage } from './images'

/** A stand-in bitmap that says whether it was closed. */
function bitmap(width: number, height: number) {
  return { width, height, close: vi.fn() } as unknown as ImageBitmap & { close: ReturnType<typeof vi.fn> }
}

const blob = (text = 'x') => new Blob([text])
const flush = () => new Promise((r) => setTimeout(r))

beforeEach(() => {
  vi.stubGlobal('devicePixelRatio', 1)
})

afterEach(() => {
  forgetPage('p1')
  forgetPage('p2')
  vi.unstubAllGlobals()
})

describe('mock-up images', () => {
  it('asset_blob_fetches_once_per_pair', async () => {
    const fetchMock = vi.fn(async () => new Response('bytes', { status: 200 }))
    vi.stubGlobal('fetch', fetchMock)
    const got = await Promise.all([assetBlob('p1', 'a1'), assetBlob('p1', 'a1')])
    got.push(await assetBlob('p1', 'a1'))
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(new Set(got).size).toBe(1)
    const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit]
    expect(url).toBe('/api/pages/p1/assets/a1')
    expect(new Headers(init.headers).get('X-Agent-Office')).toBe('1')
    expect(init.credentials).toBe('same-origin')

    // Another image, and the same image on another page, are their own pairs.
    await assetBlob('p1', 'a2')
    await assetBlob('p2', 'a1')
    expect(fetchMock).toHaveBeenCalledTimes(3)

    // Leaving a page lets go of its bytes, and only its.
    forgetPage('p1')
    await assetBlob('p2', 'a1')
    expect(fetchMock).toHaveBeenCalledTimes(3)
    await assetBlob('p1', 'a1')
    expect(fetchMock).toHaveBeenCalledTimes(4)
    // So does an image whose bytes wouldn't decode, alone.
    forgetAsset('p1', 'a1')
    await assetBlob('p1', 'a1')
    expect(fetchMock).toHaveBeenCalledTimes(5)
  })

  it('failed_fetch_is_not_kept', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(new Response('{"code":"not_found","detail":"not_found"}', { status: 404 }))
      .mockRejectedValueOnce(new TypeError('Failed to fetch'))
      .mockResolvedValueOnce(new Response('bytes', { status: 200 }))
    vi.stubGlobal('fetch', fetchMock)
    const missing = await assetBlob('p1', 'a1').catch((e: unknown) => e)
    expect(missing).toBeInstanceOf(ApiError)
    expect(missing).toMatchObject({ status: 404, code: 'not_found' })
    await expect(assetBlob('p1', 'a1')).rejects.toMatchObject({ status: 0, code: 'network' })
    await expect((await assetBlob('p1', 'a1')).text()).resolves.toBe('bytes')
    expect(fetchMock).toHaveBeenCalledTimes(3)
  })

  it('decode_fits_the_box_and_never_upscales', async () => {
    vi.stubGlobal('devicePixelRatio', 2)
    const large = bitmap(4000, 1000)
    const fitted = bitmap(800, 200)
    const make = vi.fn().mockResolvedValueOnce(large).mockResolvedValueOnce(fitted)
    vi.stubGlobal('createImageBitmap', make)
    const bytes = blob()
    expect(await decode(bytes, { width: 400, height: 300 })).toBe(fitted)
    expect(make.mock.calls).toEqual([[bytes], [large, { resizeWidth: 800, resizeHeight: 200, resizeQuality: 'high' }]])
    expect(large.close).toHaveBeenCalledTimes(1)
    expect(fitted.close).not.toHaveBeenCalled()

    const small = bitmap(200, 100)
    make.mockReset().mockResolvedValueOnce(small)
    expect(await decode(bytes, { width: 400, height: 300 })).toBe(small)
    expect(make).toHaveBeenCalledTimes(1)
    expect(small.close).not.toHaveBeenCalled()

    // Zoomed out (a ratio under 1) it still has a pixel for each CSS pixel, so it can be drawn as large as the box.
    vi.stubGlobal('devicePixelRatio', 0.5)
    make.mockReset().mockResolvedValueOnce(bitmap(4000, 1000)).mockResolvedValueOnce(fitted)
    await decode(bytes, { width: 400, height: 300 })
    expect(make.mock.calls[1]?.[1]).toMatchObject({ resizeWidth: 400, resizeHeight: 100 })

    // A resize that fails still lets go of the full bitmap.
    const doomed = bitmap(4000, 1000)
    make.mockReset().mockResolvedValueOnce(doomed).mockRejectedValueOnce(new Error('no memory'))
    await expect(decode(bytes, { width: 400, height: 300 })).rejects.toThrow('no memory')
    expect(doomed.close).toHaveBeenCalledTimes(1)
  })

  /** A `createImageBitmap` that resolves only when told: each call's input and how to settle it. */
  function heldBitmaps() {
    const calls: { input: unknown; done: (b: ImageBitmap) => void }[] = []
    vi.stubGlobal('createImageBitmap', (input: unknown) => new Promise<ImageBitmap>((done) => calls.push({ input, done })))
    return calls
  }

  /** What was decoded, in order, compared by identity: to `toEqual` any two Blobs are the same. */
  function expectInputs(calls: { input: unknown }[], expected: unknown[]) {
    expect(calls.map((c) => expected.indexOf(c.input))).toEqual(expected.map((_, i) => i))
  }

  it('decodes_run_one_at_a_time', async () => {
    const calls = heldBitmaps()
    const box = { width: 100, height: 100 }
    const [one, two, three, view] = ['one', 'two', 'three', 'view'].map(blob) as [Blob, Blob, Blob, Blob]
    const thumbs = [one, two, three].map((b) => decode(b, box))
    const full = decode(view, box, { front: true })
    await flush()
    expectInputs(calls, [one])

    // The full decode is done, but its resize isn't: nothing else starts.
    const first = bitmap(1000, 1000)
    calls[0]!.done(first)
    await flush()
    expectInputs(calls, [one, first])
    expect(first.close).not.toHaveBeenCalled()

    // Resized and closed: the view's goes next, ahead of the two thumbnails waiting.
    calls[1]!.done(bitmap(100, 100))
    await flush()
    expect(first.close).toHaveBeenCalledTimes(1)
    expectInputs(calls, [one, first, view])
    calls[2]!.done(bitmap(50, 50))
    await flush()
    expectInputs(calls, [one, first, view, two])
    calls[3]!.done(bitmap(50, 50))
    await flush()
    expectInputs(calls, [one, first, view, two, three])
    calls[4]!.done(bitmap(50, 50))
    await Promise.all([...thumbs, full])
  })

  it('failed_or_dropped_decodes_let_the_next_one_run', async () => {
    const calls = heldBitmaps()
    const box = { width: 100, height: 100 }
    const gone = new AbortController()
    const waiting = new AbortController()
    const [one, two, three] = ['one', 'two', 'three'].map(blob) as [Blob, Blob, Blob]
    const running = decode(one, box, { signal: gone.signal }).catch(() => 'dropped')
    const queued = decode(two, box, { signal: waiting.signal }).catch(() => 'dropped')
    const last = decode(three, box)
    gone.abort()
    waiting.abort()
    // Its canvas went while it decoded: the full bitmap is closed, never resized or handed over.
    const full = bitmap(1000, 1000)
    calls[0]!.done(full)
    expect(await running).toBe('dropped')
    expect(full.close).toHaveBeenCalledTimes(1)
    // One dropped before its turn is never decoded.
    expect(await queued).toBe('dropped')
    await flush()
    expectInputs(calls, [one, three])
    const kept = bitmap(50, 50)
    calls[1]!.done(kept)
    expect(await last).toBe(kept)

    // Gone while it was being resized: the fitted bitmap is closed too.
    const late = new AbortController()
    const resizing = decode(one, box, { signal: late.signal }).catch(() => 'dropped')
    await flush()
    calls[2]!.done(bitmap(1000, 1000))
    await flush()
    late.abort()
    const fitted = bitmap(100, 100)
    calls[3]!.done(fitted)
    expect(await resizing).toBe('dropped')
    expect(fitted.close).toHaveBeenCalledTimes(1)
  })
})
