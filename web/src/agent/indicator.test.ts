import { afterEach, describe, expect, it, vi } from 'vitest'
import { computed, effectScope, ref } from 'vue'
import type { OwnerStatus } from '../types'
import { LISTENING_GRACE_MS, STALE_TURN_MS, indicatorState, nextChangeAt, pageIndicator, useNow } from './indicator'

const SEC = 1_000
const MIN = 60_000
const NOW = 1_800_000_000_000

function owner(turn: 'busy' | 'idle', last_hook_ms: number | null, run_open = false): OwnerStatus {
  return { label: 'alpha', turn, last_hook_ms, run_open, open_label: null, not_listening_since_ms: null }
}

/** The same owner with no wait connected since `since`. */
const unheard = (o: OwnerStatus, since: number): OwnerStatus => ({ ...o, not_listening_since_ms: since })

describe('indicator', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it('indicator_prefers_run_then_turn', () => {
    expect(STALE_TURN_MS).toBe(1_800_000)
    // An open run wins over either turn, stale or not.
    expect(indicatorState(owner('busy', NOW - MIN, true), NOW)).toBe('running')
    expect(indicatorState(owner('idle', NOW - MIN, true), NOW)).toBe('running')
    expect(indicatorState(owner('busy', NOW - 60 * MIN, true), NOW)).toBe('running')
    // Then the turn.
    expect(indicatorState(owner('busy', NOW - MIN), NOW)).toBe('working')
    expect(indicatorState(owner('idle', NOW - MIN), NOW)).toBe('idle')
    // A busy turn with no hook at all reads idle, as the service reads it.
    expect(indicatorState(owner('busy', null), NOW)).toBe('idle')
  })

  it('busy_turn_reads_idle_after_30_minutes_without_event', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(NOW)
    // The service's rule: stale once more than 30 minutes have passed.
    expect(indicatorState(owner('busy', NOW - STALE_TURN_MS), NOW)).toBe('working')
    expect(indicatorState(owner('busy', NOW - STALE_TURN_MS - 1), NOW)).toBe('idle')

    const a = ref(owner('busy', NOW - 29 * MIN))
    const b = ref(owner('idle', NOW - MIN))
    const scope = effectScope()
    const state = scope.run(() => {
      const nowA = useNow(() => [a.value])
      const nowB = useNow(() => [b.value])
      return { a: computed(() => indicatorState(a.value, nowA.value)), same: computed(() => nowA.value === nowB.value) }
    })!
    // Every user shares one 60 s tick and one wake-up timer.
    expect(vi.getTimerCount()).toBe(2)
    expect(state.a.value).toBe('working')
    // The 60 s tick lands at exactly 30 minutes: still working.
    await vi.advanceTimersByTimeAsync(MIN)
    expect(state.a.value).toBe('working')
    // The wake-up at the stale moment, 1 ms later, turns it idle with no event.
    await vi.advanceTimersByTimeAsync(1)
    expect(state.a.value).toBe('idle')
    expect(state.same.value).toBe(true)
    await vi.advanceTimersByTimeAsync(MIN)
    expect(state.a.value).toBe('idle')
    // Nothing more to wake for: only the tick is left.
    expect(vi.getTimerCount()).toBe(1)
    // A new read of the owner moves the wake-up.
    a.value = owner('busy', Date.now() - 29 * MIN)
    await vi.advanceTimersByTimeAsync(0)
    expect(state.a.value).toBe('working')
    expect(vi.getTimerCount()).toBe(2)
    await vi.advanceTimersByTimeAsync(MIN + 1)
    expect(state.a.value).toBe('idle')
    scope.stop()
    expect(vi.getTimerCount()).toBe(0)
  })

  it('only_an_idle_session_reads_not_listening', () => {
    const hourAgo = NOW - 60 * MIN
    // Hooks deliver to a working session, and a run is started for its answers.
    expect(indicatorState(unheard(owner('busy', NOW - MIN), hourAgo), NOW)).toBe('working')
    expect(indicatorState(unheard(owner('idle', NOW - MIN, true), hourAgo), NOW)).toBe('running')
    expect(indicatorState(unheard(owner('idle', hourAgo), hourAgo), NOW)).toBe('not-listening')
    // A stale turn is idle, and so is a session that never sent a hook.
    expect(indicatorState(unheard(owner('busy', hourAgo), hourAgo), NOW)).toBe('not-listening')
    expect(indicatorState(unheard(owner('idle', null), hourAgo), NOW)).toBe('not-listening')
    // With a wait connected it is plain idle, however long ago the last hook was.
    expect(indicatorState(owner('idle', hourAgo), NOW)).toBe('idle')
  })

  it('ten_seconds_count_from_the_last_hook_too', () => {
    expect(LISTENING_GRACE_MS).toBe(10_000)
    // The last wait ended long ago and the turn just now: the hook counts.
    const turnEnded = unheard(owner('idle', NOW), NOW - 20 * MIN)
    expect(indicatorState(turnEnded, NOW)).toBe('idle')
    expect(indicatorState(turnEnded, NOW + LISTENING_GRACE_MS)).toBe('idle')
    expect(indicatorState(turnEnded, NOW + LISTENING_GRACE_MS + 1)).toBe('not-listening')
    // The turn ended long ago and the wait just now: the wait counts.
    const waitEnded = unheard(owner('idle', NOW - 20 * MIN), NOW)
    expect(indicatorState(waitEnded, NOW + LISTENING_GRACE_MS)).toBe('idle')
    expect(indicatorState(waitEnded, NOW + LISTENING_GRACE_MS + 1)).toBe('not-listening')
  })

  it('clock_wakes_when_the_ten_seconds_end', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(NOW)
    const a = ref(owner('idle', NOW - 20 * MIN))
    const scope = effectScope()
    const state = scope.run(() => {
      const now = useNow(() => [a.value])
      return computed(() => indicatorState(a.value, now.value))
    })!
    // Listening: only the 60 s tick.
    expect(vi.getTimerCount()).toBe(1)
    // The wait ends 5 s later, between two ticks, and a read says so.
    await vi.advanceTimersByTimeAsync(5 * SEC)
    a.value = unheard(a.value, Date.now())
    await vi.advanceTimersByTimeAsync(LISTENING_GRACE_MS)
    expect(state.value).toBe('idle')
    await vi.advanceTimersByTimeAsync(1)
    expect(state.value).toBe('not-listening')
    // Nothing more to wake for.
    expect(vi.getTimerCount()).toBe(1)
    // A wait shows at once, with no delay.
    a.value = owner('idle', NOW - 20 * MIN)
    expect(state.value).toBe('idle')
    scope.stop()
  })

  it('page_indicator_changes_only_not_listening', () => {
    const pages = [
      { undelivered: 0 },
      { undelivered: 0, closed: false },
      { undelivered: 0, closed: true },
      { undelivered: 1 },
      { undelivered: 2, closed: false },
      { undelivered: 1, closed: true },
    ]
    for (const state of ['running', 'working', 'idle'] as const) {
      expect(pages.map((p) => pageIndicator(state, p)), state).toEqual(pages.map(() => state))
    }
    expect(pages.map((p) => pageIndicator('not-listening', p))).toEqual([
      'not-listening',
      'not-listening',
      'idle',
      'undelivered',
      'undelivered',
      'undelivered',
    ])
  })

  it('early_wake_still_reads_the_stale_moment', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(NOW)
    const a = ref(owner('busy', NOW - 29 * MIN))
    const scope = effectScope()
    const state = scope.run(() => {
      const now = useNow(() => [a.value])
      return computed(() => indicatorState(a.value, now.value))
    })!
    await vi.advanceTimersByTimeAsync(MIN)
    expect(state.value).toBe('working')
    // The system clock runs a little behind the timers, so the wake-up fires
    // 4 ms before the stale moment by Date.now: it still reads as that moment.
    vi.setSystemTime(Date.now() - 5)
    await vi.advanceTimersByTimeAsync(1)
    expect(Date.now()).toBeLessThan(NOW - 29 * MIN + STALE_TURN_MS + 1)
    expect(state.value).toBe('idle')
    scope.stop()
  })

  it('use_now_needs_a_scope', () => {
    vi.useFakeTimers()
    // Outside a component or effect scope nothing could ever stop the clock.
    expect(() => useNow()).toThrow(/scope/)
    expect(vi.getTimerCount()).toBe(0)
  })

  it('next_change_at_is_earliest_stale_moment', () => {
    const owners = [
      owner('busy', NOW - 10 * MIN),
      owner('busy', NOW - 20 * MIN),
      owner('idle', NOW - 29 * MIN),
      // An open run reads the same when its turn goes stale.
      owner('busy', NOW - 29 * MIN, true),
      // Already stale, or never hooked: nothing left to change.
      owner('busy', NOW - 31 * MIN),
      owner('busy', null),
    ]
    expect(nextChangeAt(owners, NOW)).toBe(NOW - 20 * MIN + STALE_TURN_MS + 1)
    expect(nextChangeAt([owner('busy', NOW - STALE_TURN_MS)], NOW)).toBe(NOW + 1)
    expect(nextChangeAt([owner('busy', NOW - STALE_TURN_MS - 1)], NOW)).toBeNull()
    expect(nextChangeAt([owner('idle', NOW), owner('busy', NOW, true)], NOW)).toBeNull()
    expect(nextChangeAt([], NOW)).toBeNull()

    // With no wait, an idle owner changes once 10 s have passed since the later of its wait's end and its last hook.
    const waitEnded = unheard(owner('idle', NOW - MIN), NOW - 4 * SEC)
    const turnEnded = unheard(owner('idle', NOW - 3 * SEC), NOW - 20 * MIN)
    expect(nextChangeAt([waitEnded], NOW)).toBe(NOW + 6 * SEC + 1)
    expect(nextChangeAt([turnEnded], NOW)).toBe(NOW + 7 * SEC + 1)
    expect(nextChangeAt([turnEnded, waitEnded, ...owners], NOW)).toBe(NOW + 6 * SEC + 1)
    expect(nextChangeAt([unheard(owner('idle', null), NOW)], NOW)).toBe(NOW + LISTENING_GRACE_MS + 1)
    // Those 10 s are over, or a run is open: nothing left to change.
    expect(nextChangeAt([unheard(owner('idle', NOW - MIN), NOW - LISTENING_GRACE_MS - 1)], NOW)).toBeNull()
    expect(nextChangeAt([unheard(owner('idle', NOW, true), NOW)], NOW)).toBeNull()
    // A working owner changes when its turn goes stale; a stale one counts as idle.
    expect(nextChangeAt([unheard(owner('busy', NOW - 10 * MIN), NOW)], NOW)).toBe(NOW + 20 * MIN + 1)
    expect(nextChangeAt([unheard(owner('busy', NOW - 31 * MIN), NOW)], NOW)).toBe(NOW + LISTENING_GRACE_MS + 1)
  })
})
