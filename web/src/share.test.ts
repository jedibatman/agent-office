import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { StreamState } from './events'
import type { Envelope } from './types'

/** Each call of the mocked `openEvents`: its callbacks and whether it was stopped. */
interface Stream {
  onEnvelope: (e: Envelope) => void
  onState: (s: StreamState) => void
  stopped: boolean
}
const streams: Stream[] = []

vi.mock('./events', () => ({
  openEvents: (onEnvelope: Stream['onEnvelope'], onState: Stream['onState']) => {
    const stream: Stream = { onEnvelope, onState, stopped: false }
    streams.push(stream)
    return () => {
      stream.stopped = true
    }
  },
}))

const { shareEvents, notifyPaired } = await import('./share')

/** A fresh copy of the module: another tab, sharing only the lock and the channel. */
async function otherTab(): Promise<typeof import('./share')> {
  vi.resetModules()
  return import('./share')
}

/** Web Locks with one exclusive lock per name, granted in request order. */
class FakeLocks {
  private held = new Set<string>()
  private queue: { name: string; grant: () => void; signal?: AbortSignal }[] = []

  request(name: string, options: { signal?: AbortSignal }, callback: () => Promise<void>): Promise<void> {
    return new Promise((resolve, reject) => {
      const grant = () => {
        this.held.add(name)
        void callback().finally(() => {
          this.held.delete(name)
          resolve()
          this.next(name)
        })
      }
      options.signal?.addEventListener('abort', () => {
        this.queue = this.queue.filter((q) => q.grant !== grant)
        reject(new DOMException('aborted', 'AbortError'))
      })
      if (this.held.has(name)) this.queue.push({ name, grant, signal: options.signal })
      else grant()
    })
  }

  private next(name: string) {
    const i = this.queue.findIndex((q) => q.name === name)
    if (i >= 0) this.queue.splice(i, 1)[0]?.grant()
  }
}

/** BroadcastChannel that delivers to every other open channel of the same name. */
class FakeChannel {
  static open = new Set<FakeChannel>()
  onmessage: ((e: MessageEvent) => void) | null = null
  constructor(public name: string) {
    FakeChannel.open.add(this)
  }
  postMessage(data: unknown) {
    for (const other of FakeChannel.open) {
      if (other !== this && other.name === this.name) {
        queueMicrotask(() => other.onmessage?.(new MessageEvent('message', { data })))
      }
    }
  }
  close() {
    FakeChannel.open.delete(this)
  }
}

/** One tab: what its callbacks received, and its stop function. */
function tab(share: typeof shareEvents = shareEvents) {
  const envelopes: Envelope[] = []
  const states: StreamState[] = []
  let paired = 0
  const stop = share(
    (e) => envelopes.push(e),
    (s) => states.push(s),
    () => {
      paired += 1
    },
  )
  return { envelopes, states, stop, paired: () => paired }
}

const settle = () => new Promise((r) => setTimeout(r, 0))
const sample: Envelope = { boot: 'b1', seq: 4, event: { type: 'resync' } }

describe('shareEvents', () => {
  beforeEach(() => {
    streams.length = 0
    FakeChannel.open.clear()
    vi.stubGlobal('navigator', { locks: new FakeLocks() })
    vi.stubGlobal('BroadcastChannel', FakeChannel)
  })
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('only_lock_holder_opens_the_stream', async () => {
    const a = tab()
    const b = tab()
    await settle()
    expect(streams).toHaveLength(1)
    a.stop()
    b.stop()
  })

  it('followers_receive_broadcast_envelopes', async () => {
    const a = tab()
    const b = tab()
    await settle()
    const leader = streams[0] as Stream
    leader.onState('open')
    leader.onEnvelope(sample)
    leader.onState('down')
    await settle()
    expect(a.states).toEqual(['open', 'down'])
    expect(a.envelopes).toEqual([sample])
    expect(b.states).toEqual(['open', 'down'])
    expect(b.envelopes).toEqual([sample])
    a.stop()
    b.stop()
  })

  it('new_leader_reopens_and_signals_reread', async () => {
    const a = tab()
    const b = tab()
    const c = tab()
    await settle()
    expect(streams).toHaveLength(1)
    a.stop()
    await settle()
    expect(streams[0]?.stopped).toBe(true)
    expect(streams).toHaveLength(2)
    const next = streams[1] as Stream
    next.onState('open')
    await settle()
    // Every remaining tab hears `open`, so each reads again.
    expect(b.states).toEqual(['open'])
    expect(c.states).toEqual(['open'])
    b.stop()
    c.stop()
  })

  it('reopens_the_stream_after_pairing', async () => {
    const a = tab()
    const b = tab()
    await settle()
    ;(streams[0] as Stream).onState('unpaired')
    await settle()
    expect(b.states).toEqual(['unpaired'])
    notifyPaired()
    await settle()
    expect(streams).toHaveLength(2)
    a.stop()
    b.stop()
  })

  it('pairing_in_another_tab_restarts_the_leader', async () => {
    const a = tab()
    await settle()
    ;(streams[0] as Stream).onState('unpaired')
    // Tab B has its own copy of the module, so only the channel reaches tab A.
    const other = await otherTab()
    const b = tab(other.shareEvents)
    await settle()
    other.notifyPaired()
    await settle()
    expect(streams).toHaveLength(2)
    expect(streams[1]?.stopped).toBe(false)
    a.stop()
    b.stop()
  })

  it('paired_message_rereads_every_tab', async () => {
    const a = tab()
    const b = tab()
    await settle()
    const other = await otherTab()
    other.notifyPaired()
    await settle()
    // The leader's stream never stopped, so only `paired` tells the tabs to read again.
    expect(streams).toHaveLength(1)
    expect(a.paired()).toBe(1)
    expect(b.paired()).toBe(1)
    a.stop()
    b.stop()
  })

  it('joining_tab_hears_the_leaders_outage', async () => {
    const a = tab()
    await settle()
    const leader = streams[0] as Stream
    leader.onState('open')
    const b = tab()
    await settle()
    // Nothing to tell while the stream is up.
    expect(b.states).toEqual([])
    leader.onState('down')
    await settle()
    const c = tab()
    await settle()
    expect(c.states).toEqual(['down'])
    // A `down` repeated to the others starts no read anywhere.
    expect(a.states).toEqual(['open', 'down'])
    a.stop()
    b.stop()
    c.stop()
  })
})
