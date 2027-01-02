// The agent indicator: what a page owner's session is doing, and the one
// shared clock that every indicator and age reads.
//
// The clock is a display timer only: it never reads anything from the
// service. It ticks every 60 s for ages, and one shared timeout wakes it at
// the earliest moment an indicator will change by itself (a busy turn going
// stale, or an idle session out of reach for 10 s), so no indicator
// waits for the next tick.

import { type Ref, computed, effectScope, getCurrentScope, onScopeDispose, readonly, ref, shallowReactive, watch } from 'vue'
import type { OwnerStatus } from '../types'

/**
 * A busy turn with no hook for longer than this reads idle. Mirrors the
 * Rust constant `STALE_TURN_MS` in the ao-core crate's `sessions.rs`.
 */
export const STALE_TURN_MS = 1_800_000

/**
 * An idle session reads not listening once this long has passed with nothing
 * to bring it an answer, neither a connected wait nor the service's wake:
 * longer than an answer's hand-over, a restart, or the time from a turn's end
 * to its new wait (add-listening-display D4).
 */
export const LISTENING_GRACE_MS = 10_000

/** How often the shared clock ticks, for ages. */
export const TICK_MS = 60_000

/** What an agent's mark says. `undelivered` is not listening, with an answer stuck on the page it is shown for. */
export type Indicator = 'running' | 'working' | 'idle' | 'not-listening' | 'undelivered'

/** Each indicator state's word. */
export const INDICATOR_WORDS: Readonly<Record<Indicator, string>> = {
  running: 'Running Unattended',
  working: 'Working',
  idle: 'Idle',
  'not-listening': 'Idle, not listening',
  undelivered: 'Not listening, answer not delivered',
}

/** Each state's name where the mark stands alone (a list row's agent cell). */
export const INDICATOR_NAMES: Readonly<Record<Indicator, string>> = {
  running: 'Running unattended',
  working: 'Agent working',
  idle: 'Agent idle',
  'not-listening': 'Agent idle, not listening',
  undelivered: 'Agent not listening, answer not delivered',
}

/** Whether a busy turn has gone stale at `now`, as the service reads it. */
function stale(lastHookMs: number | null, now: number): boolean {
  return lastHookMs === null || now - lastHookMs > STALE_TURN_MS
}

/** Since when an idle session has been out of reach: the later of the service's time for it and its last hook. Null while an answer would reach it. */
function unheardSince(owner: OwnerStatus): number | null {
  if (owner.not_listening_since_ms === null) return null
  return Math.max(owner.not_listening_since_ms, owner.last_hook_ms ?? 0)
}

/**
 * Running while the session has an open run, else Working while its turn is
 * busy and fresh, else Idle, or not listening once nothing has listened for
 * it for `LISTENING_GRACE_MS`. It knows nothing of pages, so it never gives
 * `undelivered`: `pageIndicator` does.
 */
export function indicatorState(owner: OwnerStatus, now: number): Indicator {
  if (owner.run_open) return 'running'
  if (owner.turn === 'busy' && !stale(owner.last_hook_ms, now)) return 'working'
  const since = unheardSince(owner)
  return since !== null && now - since > LISTENING_GRACE_MS ? 'not-listening' : 'idle'
}

/**
 * The state to show for one page of a session in `state`. Only not listening
 * depends on the page: with `undelivered` answers it says so, and a `closed`
 * page without any keeps the idle mark, since it asks nothing. The lists give
 * `closed`; the page header and the page card never leave the mark out.
 */
export function pageIndicator(state: Indicator, page: { undelivered: number; closed?: boolean }): Indicator {
  if (state !== 'not-listening') return state
  if (page.undelivered > 0) return 'undelivered'
  return page.closed ? 'idle' : state
}

/** When `owner`'s indicator changes with no new event, or null if it won't. May be past. */
function changeAt(owner: OwnerStatus, now: number): number | null {
  if (owner.run_open) return null
  if (owner.turn === 'busy' && owner.last_hook_ms !== null && !stale(owner.last_hook_ms, now)) {
    return owner.last_hook_ms + STALE_TURN_MS + 1
  }
  const since = unheardSince(owner)
  return since === null ? null : since + LISTENING_GRACE_MS + 1
}

/**
 * The earliest moment after `now` at which one of these owners' indicator
 * changes with no new event (a busy turn going stale, or an idle session's
 * 10 s out of reach ending), or null if none will.
 */
export function nextChangeAt(owners: Iterable<OwnerStatus>, now: number): number | null {
  let next: number | null = null
  for (const o of owners) {
    const at = changeAt(o, now)
    if (at !== null && at > now && (next === null || at < next)) next = at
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
 * the owners this caller shows: the clock also wakes when one of their
 * indicators changes by itself. Both stop being used when the calling scope
 * (a component) ends, so it must be called inside one.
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
