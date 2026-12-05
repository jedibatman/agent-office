// The agent indicator: what a page owner's session is doing, and the one
// shared clock that every indicator and age reads.
//
// The clock is a display timer only: it never reads anything from the
// service. It ticks every 60 s for ages, and one shared timeout wakes it at
// the earliest moment an indicator will change by itself (a busy turn going
// stale), so no indicator waits for the next tick.

import { type Ref, computed, effectScope, getCurrentScope, onScopeDispose, readonly, ref, shallowReactive, watch } from 'vue'
import type { OwnerStatus } from '../types'

/**
 * A busy turn with no hook for longer than this reads idle. Mirrors the
 * Rust constant `STALE_TURN_MS` in the ao-core crate's `sessions.rs`.
 */
export const STALE_TURN_MS = 1_800_000

/** How often the shared clock ticks, for ages. */
export const TICK_MS = 60_000

export type Indicator = 'running' | 'working' | 'idle'

/** Each indicator state's word. */
export const INDICATOR_WORDS: Readonly<Record<Indicator, string>> = {
  running: 'Running Unattended',
  working: 'Working',
  idle: 'Idle',
}

/** Each state's name where the dot stands alone (a list row's agent cell). */
export const INDICATOR_NAMES: Readonly<Record<Indicator, string>> = {
  running: 'Running unattended',
  working: 'Agent working',
  idle: 'Agent idle',
}

/** Whether a busy turn has gone stale at `now`, as the service reads it. */
function stale(lastHookMs: number | null, now: number): boolean {
  return lastHookMs === null || now - lastHookMs > STALE_TURN_MS
}

/** Running while the session has an open run, else Working while its turn is busy and fresh, else Idle. */
export function indicatorState(owner: OwnerStatus, now: number): Indicator {
  if (owner.run_open) return 'running'
  if (owner.turn === 'busy' && !stale(owner.last_hook_ms, now)) return 'working'
  return 'idle'
}

/**
 * The earliest moment after `now` at which one of these owners' indicator
 * changes with no new event (a busy turn going stale), or null if none will.
 */
export function nextChangeAt(owners: Iterable<OwnerStatus>, now: number): number | null {
  let next: number | null = null
  for (const o of owners) {
    if (o.run_open || o.turn !== 'busy' || o.last_hook_ms === null) continue
    const at = o.last_hook_ms + STALE_TURN_MS + 1
    if (at > now && (next === null || at < next)) next = at
  }
  return next
}

// The shared clock, running while anything uses it.
const now = ref(Date.now())
const sources = shallowReactive(new Set<() => Iterable<OwnerStatus>>())
let users = 0
let stop: (() => void) | undefined

function startClock(): () => void {
  now.value = Date.now()
  const tick = () => {
    now.value = Date.now()
  }
  const interval = setInterval(tick, TICK_MS)
  let wake: ReturnType<typeof setTimeout> | undefined
  const scope = effectScope(true)
  scope.run(() => {
    const nextAt = computed(() => {
      const owners: OwnerStatus[] = []
      for (const source of sources) owners.push(...source())
      return nextChangeAt(owners, now.value)
    })
    watch(
      nextAt,
      (at) => {
        if (wake !== undefined) clearTimeout(wake)
        // A timer may fire a little before `at` by Date.now; it still reads
        // as `at`, so the change shows and the next wake-up is set.
        wake =
          at === null
            ? undefined
            : setTimeout(() => {
                now.value = Math.max(Date.now(), at)
              }, Math.max(0, at - Date.now()))
      },
      { immediate: true, flush: 'sync' },
    )
  })
  return () => {
    scope.stop()
    clearInterval(interval)
    if (wake !== undefined) clearTimeout(wake)
  }
}

/**
 * The shared clock, as of its last tick or wake-up. `owners`, if given, are
 * the owners this caller shows: the clock also wakes when one of them goes
 * stale. Both stop being used when the calling scope (a component) ends, so
 * it must be called inside one.
 */
export function useNow(owners?: () => Iterable<OwnerStatus>): Readonly<Ref<number>> {
  if (!getCurrentScope()) throw new Error('useNow needs a component or effect scope')
  users += 1
  if (users === 1) stop = startClock()
  if (owners) sources.add(owners)
  onScopeDispose(() => {
    if (owners) sources.delete(owners)
    users -= 1
    if (users === 0) {
      stop?.()
      stop = undefined
    }
  })
  return readonly(now)
}
