<script setup lang="ts">
// The preview frame's shape while its read is on its way (add-visual-identity
// D13): a heading and two cards in the skeleton blocks, at the frame's own
// size. It sits inside the frame, which is hidden from assistive technology.
</script>

<template>
  <div class="preview-skeleton">
    <span class="skeleton-block skeleton-heading"></span>
    <div v-for="n in 2" :key="n" class="card skeleton-card">
      <span class="skeleton-block skeleton-subheading"></span>
      <span class="skeleton-block skeleton-text"></span>
      <span class="skeleton-block skeleton-text skeleton-short"></span>
    </div>
  </div>
</template>
