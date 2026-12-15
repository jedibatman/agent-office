<script lang="ts">
/** Pointer rest before a tooltip shows (design.md Global Constraints). */
export const TIP_DELAY_MS = 150
</script>

<script setup lang="ts">
import { computed, onScopeDispose, ref, watch } from 'vue'
import { keyboardFocus } from '../text/focus'
import { realMove, trackPointer } from '../ui/pointer'

// A tooltip for the control or cell in the slot (add-visual-identity D5). It
// shows after the pointer rests on it, or at once when the control takes
// keyboard focus; it hides when the pointer leaves, focus leaves, or Escape is
// pressed, and it stays while the pointer is on the tip itself (WCAG 1.4.13).
// The rest starts only on a real move of the pointer over it, so a control
// sliding in under a still pointer (a card grid tile) shows nothing. It
// repeats the accessible name the slot already carries, so it is hidden from
// assistive technology and never the only copy of anything.
defineProps<{ text: string }>()
trackPointer()

/** The pointer has rested on the anchor or the tip. */
const rested = ref(false)
/** Keyboard focus is inside the anchor. */
const focused = ref(false)
/** Escape was pressed; cleared when the pointer and focus have both left. */
const dismissed = ref(false)
const shown = computed(() => (rested.value || focused.value) && !dismissed.value)

let timer: ReturnType<typeof setTimeout> | undefined

function clearTimer(): void {
  if (timer !== undefined) clearTimeout(timer)
  timer = undefined
}

/** Each real move over the anchor starts the rest over, until the tip shows. */
function onMove(e: PointerEvent): void {
  if (rested.value || !realMove(e)) return
  clearTimer()
  timer = setTimeout(() => {
    timer = undefined
    rested.value = true
  }, TIP_DELAY_MS)
}

function onLeave(): void {
  clearTimer()
  rested.value = false
  if (!focused.value) dismissed.value = false
}

// A click's focus doesn't open the tip.
function onFocusIn(e: FocusEvent): void {
  if (!keyboardFocus(e.target)) return
  focused.value = true
}

function onFocusOut(e: FocusEvent): void {
  const next = e.relatedTarget
  if (next instanceof Node && (e.currentTarget as HTMLElement).contains(next)) return
  focused.value = false
  if (!rested.value && timer === undefined) dismissed.value = false
}

// An Escape something else already took (an open confirm dialog closing
// itself) is not for the tip: one press does one thing.
function onKey(e: KeyboardEvent): void {
  if (e.key === 'Escape' && !e.defaultPrevented) dismissed.value = true
}

// Escape works wherever focus is, while the tip shows.
watch(shown, (now) => {
  if (now) document.addEventListener('keydown', onKey)
  else document.removeEventListener('keydown', onKey)
})
onScopeDispose(() => {
  clearTimer()
  document.removeEventListener('keydown', onKey)
})
</script>

<template>
  <span class="tip-anchor" @pointermove="onMove" @pointerleave="onLeave" @focusin="onFocusIn" @focusout="onFocusOut">
    <slot />
    <span v-if="shown" class="tip" aria-hidden="true">{{ text }}</span>
  </span>
</template>

<style>
.tip-anchor {
  position: relative;
  display: inline-flex;
}

/* Below the anchor. The ::before strip fills the gap between them, so the
   pointer can move onto the tip without leaving the anchor. */
.tip {
  position: absolute;
  top: 100%;
  left: 50%;
  z-index: 10;
  transform: translateX(-50%);
  margin-top: var(--ao-spacing-xs);
  padding: 2px var(--ao-spacing-sm);
  border-radius: var(--ao-rounded-sm);
  background-color: var(--ao-ink);
  color: var(--ao-surface);
  font-family: var(--ao-font-family);
  font-size: 13px;
  font-weight: 400;
  line-height: 18px;
  white-space: nowrap;
  pointer-events: auto;
  animation: ao-tip-in var(--ao-motion-fast);
}

.tip::before {
  content: '';
  position: absolute;
  right: 0;
  bottom: 100%;
  left: 0;
  height: var(--ao-spacing-xs);
}

@keyframes ao-tip-in {
  from {
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .tip {
    animation: none;
    transition: none;
  }
}
</style>
