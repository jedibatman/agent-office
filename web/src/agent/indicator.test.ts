import { afterEach, describe, expect, it, vi } from 'vitest'
import { computed, effectScope, ref } from 'vue'
import type { OwnerStatus } from '../types'
import { STALE_TURN_MS, indicatorState, nextChangeAt, useNow } from './indicator'

const MIN = 60_000
const NOW = 1_800_000_000_000

function owner(turn: 'busy' | 'idle', last_hook_ms: number | null, run_open = false): OwnerStatus {
  return { label: 'alpha', turn, last_hook_ms, run_open, open_label: null }
}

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
  })
})
