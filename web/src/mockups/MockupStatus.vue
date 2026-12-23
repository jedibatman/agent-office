<script setup lang="ts">
// Why an image isn't drawn. A lost one gives its `alt` as text; one that
// failed offers Try Again.
defineProps<{ state: 'missing' | 'failed'; alt?: string }>()
const emit = defineEmits<{ retry: [] }>()
</script>

<template>
  <div class="mockup-status">
    <template v-if="state === 'missing'">
      <p data-ao-ui>Mock-up no longer kept</p>
      <p v-if="alt" class="mockup-status-alt">{{ alt }}</p>
    </template>
    <template v-else>
      <p data-ao-ui>Mock-up didn't load</p>
      <button type="button" data-ao-ui @click="emit('retry')">Try Again</button>
    </template>
  </div>
</template>
