import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { openEvents, type StreamState } from './events'
import type { Envelope } from './types'

const encoder = new TextEncoder()

/** A 200 event-stream reply whose body yields `chunks`, then ends (or stays open). */
function streamReply(chunks: string[], { end = true } = {}): Response {
  const body = new ReadableStream<Uint8Array>({
    start(controller) {
      for (const chunk of chunks) controller.enqueue(encoder.encode(chunk))
      if (end) controller.close()
    },
  })
  return new Response(body, { status: 200, headers: { 'Content-Type': 'text/event-stream' } })
}

function envelope(seq: number, event: Envelope['event'] = { type: 'resync' }): Envelope {
  return { boot: 'b1', seq, event }
}

describe('openEvents', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('parses_id_and_data_frames', async () => {
    const first = envelope(1, { type: 'page_changed', page: 'p1', version: 2, revision: 3, session: 's' })
    const second = envelope(2, {
      type: 'answer_changed',
      answer: '01J0000000000000000000000A',
      page: 'p1',
      session: 's',
      status: 'held',
    })
    const resync = envelope(2)
    const text =
      `id: 1\ndata: ${JSON.stringify(first)}\n\n` +
      `: a comment\n\n` +
      `id: 2\r\ndata: ${JSON.stringify(second)}\r\n\r\n` +
      `data: ${JSON.stringify(resync)}\n\n`
    // Split the stream at awkward places, mid-line and mid-character.
    const cut = [7, 30, 31, text.length - 5]
    const chunks = [0, ...cut].map((start, i) => text.slice(start, cut[i] ?? text.length))
    const fetchMock = vi.fn().mockResolvedValueOnce(streamReply(chunks, { end: false }))
    vi.stubGlobal('fetch', fetchMock)

    const got: Envelope[] = []
    const states: StreamState[] = []
    const stop = openEvents((e) => got.push(e), (s) => states.push(s))
    await vi.advanceTimersByTimeAsync(0)

    expect(states).toEqual(['open'])
    expect(got).toEqual([first, second, resync])
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(url).toBe('/api/events')
    expect(new Headers(init.headers).get('X-Agent-Office')).toBe('1')
    expect(init.credentials).toBe('same-origin')
    stop()
  })

  it('reports_down_and_reconnects_with_backoff', async () => {
    const times: number[] = []
    let failures = 0
    const fetchMock = vi.fn(async () => {
      times.push(Date.now())
      // Seven failures, then a stream that delivers an event and drops, then failures again.
      failures += 1
      if (failures === 8) return streamReply([`data: ${JSON.stringify(envelope(1))}\n\n`])
      throw new TypeError('network down')
    })
    vi.stubGlobal('fetch', fetchMock)

    const states: StreamState[] = []
    const start = Date.now()
    const stop = openEvents(() => {}, (s) => states.push(s))
    await vi.advanceTimersByTimeAsync(0)
    await vi.advanceTimersByTimeAsync(250 + 500 + 1000 + 2000 + 4000 + 5000 + 5000)
    // After a stream that delivered an event, the wait starts again at 250 ms.
    await vi.advanceTimersByTimeAsync(250)
    stop()

    const gaps = times.slice(1).map((t, i) => t - (times[i] as number))
    expect(times[0]).toBe(start)
    expect(gaps).toEqual([250, 500, 1000, 2000, 4000, 5000, 5000, 250])
    expect(states.slice(0, 7)).toEqual(['down', 'down', 'down', 'down', 'down', 'down', 'down'])
    expect(states.slice(7, 9)).toEqual(['open', 'down'])
  })

  it('open_then_drop_keeps_backing_off', async () => {
    // Streams that open and drop at once, with no event, keep backing off.
    const times: number[] = []
    let live: ReadableStreamDefaultController<Uint8Array> | undefined
    let calls = 0
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => {
        times.push(Date.now())
        calls += 1
        if (calls < 5) return streamReply([])
        // The fifth stream stays up for 5 s, then drops: the wait starts again.
        return new Response(
          new ReadableStream<Uint8Array>({
            start(c) {
              live = c
            },
          }),
          { status: 200 },
        )
      }),
    )
    const stop = openEvents(() => {}, () => {})
    await vi.advanceTimersByTimeAsync(0)
    await vi.advanceTimersByTimeAsync(250 + 500 + 1000 + 2000)
    expect(times).toHaveLength(5)
    await vi.advanceTimersByTimeAsync(5_000)
    live?.close()
    await vi.advanceTimersByTimeAsync(250)
    stop()
    const gaps = times.slice(1).map((t, i) => t - (times[i] as number))
    expect(gaps).toEqual([250, 500, 1000, 2000, 5250])
  })

  it('aborts_the_response_when_a_frame_fails', async () => {
    let signal: AbortSignal | undefined
    const fetchMock = vi.fn(async (_url: string, init: RequestInit) => {
      signal ??= init.signal ?? undefined
      return streamReply(['data: {not json\n\n'], { end: false })
    })
    vi.stubGlobal('fetch', fetchMock)
    const states: StreamState[] = []
    const stop = openEvents(() => {}, (s) => states.push(s))
    await vi.advanceTimersByTimeAsync(0)
    expect(states).toEqual(['open', 'down'])
    expect(signal?.aborted).toBe(true)
    stop()
  })

  it('stops_and_reports_unpaired_on_401', async () => {
    for (const status of [401, 403]) {
      const fetchMock = vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ code: 'unauthorized', detail: 'unauthorized' }), { status }),
      )
      vi.stubGlobal('fetch', fetchMock)
      const states: StreamState[] = []
      openEvents(() => {}, (s) => states.push(s))
      await vi.advanceTimersByTimeAsync(60_000)
      expect(states).toEqual(['unpaired'])
      expect(fetchMock).toHaveBeenCalledTimes(1)
    }
  })
})
