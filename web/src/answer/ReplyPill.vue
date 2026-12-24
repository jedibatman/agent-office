<script setup lang="ts">
import { computed, onScopeDispose, watch } from 'vue'
import type { Pill } from './replyNotes'

// The pill at the bottom edge of the window (add-message-replies D4, D12;
// add-comments-everywhere D22), apart from the toasts: the agent's replies
// that wait out of view, or, for your Asks, the wait and then the answer.
// Which of them it says is `pillOf`'s. Screen readers hear replies through
// one hidden polite status, always present, whose text changes only when new
// replies arrive (`arrivals`), in view or not; the pill's own words are
// hidden from them, so a count going down (after Show) announces nothing, and
// describe Hide instead. It never takes focus; Show and Hide are the person's
// own presses. Hide is the same button while the pill waits and once it is
// answered, so an answer takes no focus from it. There is no Show while a
// compose box holds the bottom sheet (`boxed`): nothing can open behind it.
const props = defineProps<{ pill: Pill; arrivals: number; boxed?: boolean }>()
defineEmits<{ show: []; hide: [] }>()

/** "The agent replied", with a no-break space on every other arrival so the same words are read again. */
const said = computed(() => (props.arrivals === 0 ? '' : `The agent replied${props.arrivals % 2 === 0 ? '\u00a0' : ''}`))

// What a key moves focus to stops above the pill, by scroll padding that is
// there only while that key press is handled: left on, it would also scroll
// the page as you type near the window's edge, because a pill came.
const CLEAR = 'clear-of-pill'
const typesIn = (el: Element | null) => el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && el.type !== 'radio' && el.type !== 'checkbox')
let clearing: ReturnType<typeof setTimeout> | undefined

function unclear(): void {
  clearTimeout(clearing)
  document.documentElement.classList.remove(CLEAR)
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Tab' && (!e.key.startsWith('Arrow') || typesIn(document.activeElement))) return
  unclear()
  document.documentElement.classList.add(CLEAR)
  // After the browser has moved focus, which it does before any other task.
  clearing = setTimeout(unclear)
}

function stopClearing(): void {
  document.removeEventListener('keydown', onKeydown, true)
  unclear()
}

watch(
  () => props.pill.kind !== 'none',
  (shows) => (shows ? document.addEventListener('keydown', onKeydown, true) : stopClearing()),
  { immediate: true },
)
onScopeDispose(stopClearing)

const words = computed(() => {
  const { pill } = props
  if (pill.kind === 'none') return ''
  if (pill.kind === 'waiting') return pill.count > 1 ? `Waiting for ${pill.count} answers` : "Waiting for the agent's answer"
  return `The agent ${pill.kind}${pill.count > 1 ? ` in ${pill.count} threads` : ''}`
})
</script>

<template>
  <div class="reply-pill-region">
    <p class="reply-said sr-only" role="status" aria-live="polite">{{ said }}</p>
    <div v-if="pill.kind !== 'none'" class="reply-pill">
      <span id="reply-pill-text" class="reply-pill-text" aria-hidden="true">{{ words }}</span>
      <button v-if="pill.kind !== 'waiting' && !boxed" type="button" aria-label="Show the agent's reply" @click="$emit('show')">Show</button>
      <button v-if="pill.kind !== 'replied'" type="button" aria-describedby="reply-pill-text" @click="$emit('hide')">Hide</button>
    </div>
  </div>
</template>
