<script setup lang="ts">
import { computed } from 'vue'

// The reply pill (add-message-replies D4, D12): at the bottom edge of the
// window, apart from the toasts, while the agent's replies wait out of view
// in `count` threads. Screen readers hear replies through one hidden polite
// status, always present, whose text changes only when new replies arrive
// (`arrivals`), in view or not; the pill's own words are hidden from them,
// so a count going down (after Show) announces nothing. It never takes
// focus; Show is the person's own press.
const props = defineProps<{ count: number; arrivals: number }>()
defineEmits<{ show: [] }>()

/** "The agent replied", with a no-break space on every other arrival so the same words are read again. */
const said = computed(() => (props.arrivals === 0 ? '' : `The agent replied${props.arrivals % 2 === 0 ? '\u00a0' : ''}`))
</script>

<template>
  <div class="reply-pill-region">
    <p class="reply-said sr-only" role="status" aria-live="polite">{{ said }}</p>
    <div v-if="count > 0" class="reply-pill">
      <span class="reply-pill-text" aria-hidden="true">{{
        count > 1 ? `The agent replied in ${count} threads` : 'The agent replied'
      }}</span>
      <button type="button" aria-label="Show the agent's reply" @click="$emit('show')">Show</button>
    </div>
  </div>
</template>
