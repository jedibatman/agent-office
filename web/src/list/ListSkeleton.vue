<script setup lang="ts">
import ListHead from './ListHead.vue'

// The list's shape until the first listing arrives (add-visual-identity D13):
// the heading row and six striped rows of blocks, hidden from assistive
// technology, which hears "Loading pages" instead.
</script>

<template>
  <div class="list-skeleton">
    <p class="sr-only" role="status">Loading pages</p>
    <div class="list-table" aria-hidden="true">
      <ListHead />
      <div class="list-body">
        <div v-for="n in 6" :key="n" class="skeleton-row">
          <span class="skeleton-block skeleton-type"></span>
          <span class="skeleton-block skeleton-title"></span>
          <span class="skeleton-block skeleton-repo"></span>
          <span></span>
          <span></span>
          <span class="skeleton-block skeleton-age"></span>
        </div>
      </div>
    </div>
  </div>
</template>
