// One event stream per browser, shared by every tab.
//
// Each tab asks for the Web Lock `ao-events` and holds it for its life. The
// tab holding it runs `openEvents` and re-sends every envelope and every
// state to the other tabs on the BroadcastChannel `ao-events`. When it
// closes, the lock passes to another tab, which opens the stream; its
// `open` reaches every tab, and each reads again. Chrome allows six
// HTTP/1.1 connections per host, so one stream per tab would stall a
// seventh tab.

import { openEvents, type StreamState } from './events'
import type { Envelope } from './types'

const NAME = 'ao-events'

type Message =
  | { kind: 'envelope'; envelope: Envelope }
  | { kind: 'state'; state: StreamState }
  | { kind: 'paired' }

/** This tab's leaders whose stream stopped as unpaired: pairing here restarts them. */
const waitingForPairing = new Set<() => void>()

/**
 * Like `openEvents`, but only one tab in the browser holds the stream.
 * Every tab, the leader included, gets each envelope and state.
 */
export function shareEvents(
  onEnvelope: (e: Envelope) => void,
  onState: (s: StreamState) => void,
): () => void {
  if (typeof BroadcastChannel === 'undefined' || !navigator.locks) {
    return openEvents(onEnvelope, onState)
  }
  const channel = new BroadcastChannel(NAME)
  const post = (m: Message) => channel.postMessage(m)
  const lockAbort = new AbortController()
  let release: (() => void) | undefined
  let stopStream: (() => void) | undefined
  let closed = false

  const startStream = () => {
    waitingForPairing.delete(startStream)
    stopStream = openEvents(
      (envelope) => {
        onEnvelope(envelope)
        post({ kind: 'envelope', envelope })
      },
      (state) => {
        onState(state)
        post({ kind: 'state', state })
        // A stopped stream comes back once this browser pairs again.
        if (state === 'unpaired') waitingForPairing.add(startStream)
      },
    )
  }

  channel.onmessage = (e: MessageEvent<Message>) => {
    const m = e.data
    if (m.kind === 'envelope') onEnvelope(m.envelope)
    else if (m.kind === 'state') onState(m.state)
    else if (m.kind === 'paired' && waitingForPairing.has(startStream)) startStream()
  }

  navigator.locks
    .request(NAME, { signal: lockAbort.signal }, () => {
      if (closed) return undefined
      startStream()
      return new Promise<void>((resolve) => {
        release = resolve
      })
    })
    .catch(() => {
      // Aborted while waiting for the lock: this tab stopped.
    })

  return () => {
    closed = true
    waitingForPairing.delete(startStream)
    lockAbort.abort()
    stopStream?.()
    release?.()
    channel.close()
  }
}

/** Tells every tab's stopped leader, in this tab and the others, that the browser has paired. */
export function notifyPaired(): void {
  for (const start of [...waitingForPairing]) start()
  if (typeof BroadcastChannel === 'undefined') return
  const channel = new BroadcastChannel(NAME)
  channel.postMessage({ kind: 'paired' } satisfies Message)
  channel.close()
}
