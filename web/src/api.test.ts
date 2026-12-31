import { afterEach, describe, expect, it, vi } from 'vitest'
import { ApiError, api, fetchVersion, openSession, readSettings, stopRun, unpaired } from './api'

function reply(status: number, body?: unknown): Response {
  return new Response(body === undefined ? null : JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

describe('api', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    unpaired.value = false
  })

  it('sends_custom_header_and_same_origin_credentials', async () => {
    const fetchMock = vi.fn().mockResolvedValue(reply(200, { id: 'a1' }))
    vi.stubGlobal('fetch', fetchMock)

    const got = await api<{ id: string }>('POST', '/api/pages/p1/answers', { version: 1 })

    expect(got).toEqual({ id: 'a1' })
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(url).toBe('/api/pages/p1/answers')
    expect(init.method).toBe('POST')
    expect(init.credentials).toBe('same-origin')
    const headers = new Headers(init.headers)
    expect(headers.get('X-Agent-Office')).toBe('1')
    expect(headers.get('Content-Type')).toBe('application/json')
    expect(init.body).toBe('{"version":1}')

    // A GET has the header too, and no body.
    fetchMock.mockResolvedValue(reply(200, []))
    await api('GET', '/api/pages')
    const [, getInit] = fetchMock.mock.calls[1] as [string, RequestInit]
    expect(new Headers(getInit.headers).get('X-Agent-Office')).toBe('1')
    expect(getInit.body).toBeUndefined()

    // A 204 has no body to read.
    fetchMock.mockResolvedValue(reply(204))
    await expect(api('POST', '/api/pair', { code: 'x' })).resolves.toBeUndefined()
  })

  it('maps_error_body_to_api_error', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(reply(409, { code: 'stale_version', detail: 'version 1 is not current' })),
    )
    const error = await api('POST', '/api/pages/p1/answers', {}).catch((e: unknown) => e)
    expect(error).toBeInstanceOf(ApiError)
    expect(error).toMatchObject({ status: 409, code: 'stale_version', message: 'version 1 is not current' })

    // A reply without the JSON error shape still maps to a code.
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('oops', { status: 502 })))
    await expect(api('GET', '/api/pages')).rejects.toMatchObject({ status: 502, code: 'http_502' })

    // So does a network failure, with status 0.
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('Failed to fetch')))
    await expect(api('GET', '/api/pages')).rejects.toMatchObject({ status: 0, code: 'network' })
    expect(unpaired.value).toBe(false)
  })

  it('marks_unpaired_on_401', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(reply(401, { code: 'unauthorized', detail: 'unauthorized' })))
    await expect(api('GET', '/api/pages')).rejects.toMatchObject({ status: 401, code: 'unauthorized' })
    expect(unpaired.value).toBe(true)

    // A later success (after pairing again) clears it.
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(reply(200, {})))
    await api('GET', '/api/pages')
    expect(unpaired.value).toBe(false)
  })

  it('settings_and_stop_calls_send_their_bodies', async () => {
    const fetchMock = vi.fn().mockResolvedValue(reply(200, { unattended: { on: false, on_ms: null } }))
    vi.stubGlobal('fetch', fetchMock)
    expect(await readSettings()).toEqual({ unattended: { on: false, on_ms: null } })
    expect(fetchMock.mock.calls[0]?.[0]).toBe('/api/settings')
    expect((fetchMock.mock.calls[0]?.[1] as RequestInit).method).toBe('GET')

    fetchMock.mockResolvedValue(reply(200, { stopped: true, set_aside: 2, run: 'r1' }))
    expect(await stopRun('a b')).toEqual({ stopped: true, set_aside: 2, run: 'r1' })
    const [stopUrl, stopInit] = fetchMock.mock.calls[1] as [string, RequestInit]
    expect(stopUrl).toBe('/api/pages/a%20b/stop')
    expect(stopInit.method).toBe('POST')
    expect(stopInit.body).toBe('{}')
  })

  it('open_session_posts_an_empty_body', async () => {
    const fetchMock = vi.fn().mockResolvedValue(reply(200, { opened: true }))
    vi.stubGlobal('fetch', fetchMock)
    expect(await openSession('a b')).toEqual({ opened: true })
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(url).toBe('/api/pages/a%20b/open-session')
    expect(init.method).toBe('POST')
    expect(init.body).toBe('{}')
  })

  it('fetch_version_reads_the_version_route', async () => {
    const data = { questions: [{ id: 'q1', title: 'Pick', options: [{ id: 'a', name: 'A' }] }] }
    const fetchMock = vi.fn().mockResolvedValue(reply(200, { version: 3, page_type: 'options', data }))
    vi.stubGlobal('fetch', fetchMock)

    expect(await fetchVersion('a b', 3)).toEqual({ version: 3, page_type: 'options', data })
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(url).toBe('/api/pages/a%20b/versions/3')
    expect(init.method).toBe('GET')
    expect(init.body).toBeUndefined()

    // A pruned version is refused with its code.
    fetchMock.mockResolvedValue(reply(409, { code: 'version_gone', detail: 'version_gone' }))
    await expect(fetchVersion('p', 1)).rejects.toMatchObject({ status: 409, code: 'version_gone' })
  })
})
