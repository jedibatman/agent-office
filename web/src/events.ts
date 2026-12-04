// The event stream, read with fetch so the custom header goes with it.

import { HEADERS } from './api'
import type { Envelope } from './types'

export type StreamState = 'open' | 'down' | 'unpaired'

const FIRST_WAIT_MS = 250
const LONGEST_WAIT_MS = 5_000

/**
 * Reads `GET /api/events` and calls `onEnvelope` for each event. Reports
 * `open` when the stream is up and `down` when it drops or can't be
 * reached, then tries again after 250 ms, doubling to 5 s (back to 250 ms
 * once a stream has opened). A 401 or 403 reports `unpaired` and stops.
 * Returns a function that stops it.
 */
export function openEvents(
  onEnvelope: (e: Envelope) => void,
  onState: (s: StreamState) => void,
): () => void {
  let stopped = false
  let controller: AbortController | undefined
  let timer: ReturnType<typeof setTimeout> | undefined
  let wait = FIRST_WAIT_MS

  const retry = () => {
    if (stopped) return
    onState('down')
    timer = setTimeout(connect, wait)
    wait = Math.min(wait * 2, LONGEST_WAIT_MS)
  }

  async function connect(): Promise<void> {
    timer = undefined
    controller = new AbortController()
    let res: Response
    try {
      res = await fetch('/api/events', {
        headers: { ...HEADERS, Accept: 'text/event-stream' },
        credentials: 'same-origin',
        signal: controller.signal,
      })
    } catch {
      retry()
      return
    }
    if (stopped) return
    if (res.status === 401 || res.status === 403) {
      stopped = true
      onState('unpaired')
      return
    }
    if (!res.ok || !res.body) {
      retry()
      return
    }
    wait = FIRST_WAIT_MS
    onState('open')
    try {
      await readFrames(res.body, (data) => {
        if (!stopped) onEnvelope(JSON.parse(data) as Envelope)
      })
    } catch {
      // A dropped connection or an unreadable frame: start again.
    }
    retry()
  }

  void connect()
  return () => {
    stopped = true
    if (timer !== undefined) clearTimeout(timer)
    controller?.abort()
  }
}

/**
 * Splits a server-sent event stream into events and calls `onData` with
 * each event's data (its `data:` lines joined). Comments, `id:` and other
 * fields are skipped: the envelope carries its own position.
 */
async function readFrames(body: ReadableStream<Uint8Array>, onData: (data: string) => void): Promise<void> {
  const reader = body.getReader()
  const decoder = new TextDecoder()
  let buffer = ''
  let data: string[] = []
  for (;;) {
    const { value, done } = await reader.read()
    if (done) return
    buffer += decoder.decode(value, { stream: true })
    let end: number
    while ((end = buffer.search(/\r\n|\r|\n/)) >= 0) {
      // A lone `\r` at the end may be the first half of `\r\n`.
      if (buffer[end] === '\r' && end === buffer.length - 1) break
      const line = buffer.slice(0, end)
      buffer = buffer.slice(buffer.startsWith('\r\n', end) ? end + 2 : end + 1)
      if (line === '') {
        if (data.length > 0) onData(data.join('\n'))
        data = []
      } else if (line.startsWith('data:')) {
        data.push(line.slice(line.startsWith('data: ') ? 6 : 5))
      }
    }
  }
}
