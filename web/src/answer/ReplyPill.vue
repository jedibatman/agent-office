<script setup lang="ts">
// The reply pill (add-message-replies D4, D12): at the bottom edge of the
// window, apart from the toasts, while the agent's replies wait out of view
// in `count` threads. Its region is always there and empty when nothing
// waits, so the text is announced politely when it appears. It never takes
// focus; Show is the person's own press.
defineProps<{ count: number }>()
defineEmits<{ show: [] }>()
</script>

<template>
  <div class="reply-pill-region" role="status" aria-live="polite">
    <div v-if="count > 0" class="reply-pill">
      <span class="reply-pill-text">{{ count > 1 ? `The agent replied in ${count} threads` : 'The agent replied' }}</span>
      <button type="button" @click="$emit('show')">Show</button>
    </div>
  </div>
</template>
