// When a list row's page card opens and closes (add-visual-identity D7). Only
// the person opens one: their pointer resting on the row (not on its open
// button, Pin or Delete), their focus resting on its title link, or their click on its type,
// state or agent cell, which also keeps it open. Only a real move of the
// pointer starts the rest: a row that arrives under a still pointer (an agent
// published a page) opens nothing. It closes when the pointer has left the row
// and the card for a moment (unless kept open), when focus leaves both, on
// Escape, on a click outside, when you scroll the list, and from its close
// button. One card is open at a time, app-wide. Nothing here moves focus,
// except putting it back on the title link when Escape or the close button
// shuts a card that held it.

import { type Ref, computed, onScopeDispose, shallowRef, useId, watch } from 'vue'
import { onTopInset, topInset } from '../top/inset'
import { realMove, trackPointer } from '../ui/pointer'

/** Rest before a card opens (design.md Global Constraints). */
export const CARD_DELAY_MS = 500
/** Grace after the pointer leaves before an unkept card closes. */
export const CARD_CLOSE_GRACE_MS = 250

/** The open card, if any: its row's key and element, and whether a click keeps it open. */
const openCard = shallowRef<{ key: string; pinned: boolean; row: HTMLElement | undefined }>()

/** Bumped when rows may have moved under the open card, which then places itself again. */
export const cardPlace = shallowRef(0)

/** Rows were redrawn (a held list released): the open card follows its row. */
export function cardMoved(): void {
  if (openCard.value) cardPlace.value += 1
}

/** The scroll and the height pinned at the window's top, as they were when the card opened or last followed them. */
let stood = { scroll: 0, inset: 0 }
/** The scroll was moved for what is pinned at the top, and its event hasn't come yet: that one isn't yours. */
let ours = false

function stand(): void {
  stood = { scroll: window.scrollY, inset: topInset() }
}

/**
 * What is pinned at the window's top changed height (reload-after-update D2).
 * The card is placed again only when that moved its row in the window: on a
 * scrolled page it didn't, and the card could flip to the row's other side.
 */
function followInset(): void {
  const { scroll, inset } = stood
  stand()
  if (stood.scroll !== scroll) ours = true
  if (Math.abs(stood.inset - inset - (stood.scroll - scroll)) >= 1) cardMoved()
}

/** Whether the open card belongs to a row inside `el` (a list holds still while it does). */
export function cardOpenIn(el: HTMLElement | undefined): boolean {
  const row = openCard.value?.row
  return !!el && !!row && el.contains(row)
}

/** Set while the UI itself moves focus: a title link that gets it then doesn't open its card. */
let quiet = false

/**
 * Focuses `el` for the UI's own reasons (putting focus back after a list
 * change or a closed card or finder), so a title link that gets it doesn't
 * count it as the person resting there.
 */
export function focusQuietly(el: HTMLElement, options?: FocusOptions): void {
  quietly(() => el.focus(options))
}

/** Runs `fn`, during which focus moves are the UI's own (closing a dialog puts focus back). */
export function quietly(fn: () => void): void {
  quiet = true
  try {
    fn()
  } finally {
    quiet = false
  }
}

/**
 * Counts focus moves as the UI's own until the current task ends: for the
 * browser putting focus back as a dialog closes itself after `cancel`.
 */
export function quietUntilTaskEnds(): void {
  quiet = true
  setTimeout(() => {
    quiet = false
  })
}

/** The cells a click on which opens the card and keeps it open. */
const PIN_CELLS = '.row-type, .row-state, .row-agent'
/** The cells resting on which opens nothing. */
const ACTION_CELLS = '.row-open, .row-pin, .row-delete'

/**
 * A row's card. `row` is the row element (the card lives inside it), and
 * `title` its title link. The handlers go on the row and the title link.
 */
export function useRowCard(row: Ref<HTMLElement | undefined>, title: () => HTMLElement | undefined) {
  const key = useId()
  trackPointer()
  const open = computed(() => openCard.value?.key === key)
  const pinned = computed(() => open.value && !!openCard.value?.pinned)

  let pointerTimer: ReturnType<typeof setTimeout> | undefined
  let focusTimer: ReturnType<typeof setTimeout> | undefined
  let closeTimer: ReturnType<typeof setTimeout> | undefined

  function stop(timer: ReturnType<typeof setTimeout> | undefined): undefined {
    if (timer !== undefined) clearTimeout(timer)
    return undefined
  }

  function show(pin: boolean): void {
    pointerTimer = stop(pointerTimer)
    focusTimer = stop(focusTimer)
    closeTimer = stop(closeTimer)
    if (!open.value) {
      stand()
      ours = false
    }
    openCard.value = { key, pinned: pin || pinned.value, row: row.value }
  }

  function close(): void {
    pointerTimer = stop(pointerTimer)
    focusTimer = stop(focusTimer)
    closeTimer = stop(closeTimer)
    if (open.value) openCard.value = undefined
  }

  /** Closes the card; focus that was inside it goes back to the title link. */
  function dismiss(): void {
    const card = row.value?.querySelector('.page-card')
    const held = !!card && card.contains(document.activeElement)
    close()
    const link = title()
    if (held && link) focusQuietly(link)
  }

  const inside = (target: EventTarget | null) => target instanceof Node && !!row.value?.contains(target)
  const within = (target: EventTarget | null, selector: string) =>
    target instanceof Element && !!target.closest(selector) && !target.closest('.page-card')

  function onPointerOver(e: PointerEvent): void {
    closeTimer = stop(closeTimer)
    if (within(e.target, ACTION_CELLS)) pointerTimer = stop(pointerTimer)
  }

  /**
   * Starts the rest over on each real move. The browser also sends a move
   * when the layout shifts under a still pointer; one at the last place
   * seen is not the person's.
   */
  function onPointerMove(e: PointerEvent): void {
    if (!realMove(e)) return
    pointerTimer = stop(pointerTimer)
    if (open.value || within(e.target, ACTION_CELLS)) return
    pointerTimer = setTimeout(() => {
      pointerTimer = undefined
      show(false)
    }, CARD_DELAY_MS)
  }

  function onPointerLeave(): void {
    pointerTimer = stop(pointerTimer)
    if (!open.value || pinned.value) return
    closeTimer ??= setTimeout(() => {
      closeTimer = undefined
      close()
    }, CARD_CLOSE_GRACE_MS)
  }

  function onClick(e: MouseEvent): void {
    if (within(e.target, PIN_CELLS)) show(true)
  }

  function onTitleFocus(): void {
    if (quiet || open.value || focusTimer !== undefined) return
    focusTimer = setTimeout(() => {
      focusTimer = undefined
      show(false)
    }, CARD_DELAY_MS)
  }

  function onFocusOut(e: FocusEvent): void {
    if (inside(e.relatedTarget)) return
    focusTimer = stop(focusTimer)
    if (open.value) close()
  }

  // While the card is open: Escape, a press outside the row and its card, and scrolling close it.
  function onKey(e: KeyboardEvent): void {
    // A modal dialog over the card (the finder, a confirm step) takes this Escape.
    if (e.key === 'Escape' && !e.defaultPrevented && !document.querySelector('dialog:modal')) dismiss()
  }
  function onPress(e: PointerEvent): void {
    if (!inside(e.target)) close()
  }
  function onScroll(e: Event): void {
    const t = e.target
    if (t === document && ours) {
      ours = false
      return
    }
    if (t === document || (t instanceof Node && row.value && t.contains(row.value))) close()
  }
  let stopInset: (() => void) | undefined
  function listen(on: boolean): void {
    stopInset?.()
    stopInset = on ? onTopInset(followInset) : undefined
    if (on) {
      document.addEventListener('keydown', onKey)
      document.addEventListener('pointerdown', onPress, true)
      document.addEventListener('scroll', onScroll, true)
    } else {
      document.removeEventListener('keydown', onKey)
      document.removeEventListener('pointerdown', onPress, true)
      document.removeEventListener('scroll', onScroll, true)
    }
  }
  watch(open, listen)

  onScopeDispose(() => {
    close()
    listen(false)
  })

  return { open, pinned, dismiss, onPointerOver, onPointerMove, onPointerLeave, onClick, onTitleFocus, onFocusOut }
}
