<script setup lang="ts">
// A view's shape while its data is on its way (add-visual-identity D13), in the
// list skeleton's blocks: the page view's header and three cards, the
// finder's five rows, or one line. The shape is hidden from assistive
// technology, which hears `label` instead (the finder has its own status
// line, so it passes none).
defineProps<{ kind: 'page' | 'finder' | 'line'; label?: string }>()
</script>

<template>
  <div class="skeleton" :class="`skeleton-${kind}`">
    <p v-if="label" class="sr-only" role="status">{{ label }}</p>
    <div v-if="kind === 'page'" aria-hidden="true">
      <div class="page-head skeleton-head">
        <span class="skeleton-block skeleton-heading"></span>
        <span class="skeleton-block skeleton-text skeleton-short"></span>
      </div>
      <div v-for="n in 3" :key="n" class="card skeleton-card">
        <span class="skeleton-block skeleton-subheading"></span>
        <span class="skeleton-block skeleton-text"></span>
        <span class="skeleton-block skeleton-text skeleton-short"></span>
      </div>
    </div>
    <div v-else-if="kind === 'finder'" aria-hidden="true">
      <div v-for="n in 5" :key="n" class="skeleton-finder-row">
        <span class="skeleton-block skeleton-type"></span>
        <span class="skeleton-block skeleton-title"></span>
        <span></span>
        <span class="skeleton-block skeleton-owner"></span>
        <span class="skeleton-block skeleton-age"></span>
      </div>
    </div>
    <div v-else aria-hidden="true" class="skeleton-line-row">
      <span class="skeleton-block skeleton-text"></span>
    </div>
  </div>
</template>
