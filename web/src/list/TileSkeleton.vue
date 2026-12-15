<script setup lang="ts">
// The card grid's shape until the first listing arrives (add-card-layout D3):
// six tiles of blocks (preview, title, meta and footer), hidden from
// assistive technology, which hears "Loading pages" instead.
</script>

<template>
  <div class="tile-skeleton">
    <p class="sr-only" role="status">Loading pages</p>
    <div class="tile-grid" aria-hidden="true">
      <div v-for="n in 6" :key="n" class="page-tile skeleton-tile">
        <div class="tile-face"><span class="skeleton-block skeleton-frame"></span></div>
        <span class="skeleton-block skeleton-title"></span>
        <p class="tile-undelivered"></p>
        <p class="tile-meta">
          <span class="skeleton-block skeleton-repo"></span>
          <span class="skeleton-block skeleton-tile-age"></span>
        </p>
        <div class="tile-footer">
          <span class="skeleton-block skeleton-type"></span>
        </div>
      </div>
    </div>
  </div>
</template>
