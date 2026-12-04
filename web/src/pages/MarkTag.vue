<script setup lang="ts">
// How a new version changed an item, if it did.
defineProps<{ mark?: 'new' | 'changed' }>()
</script>

<template>
  <span v-if="mark" class="tag mark">{{ mark === 'new' ? 'New' : 'Changed' }}</span>
</template>
