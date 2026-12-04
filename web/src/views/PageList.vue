<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { useListing } from '../live'
import type { PageSummary } from '../types'

const { listing } = useListing()

const waitingPages = computed<PageSummary[]>(() => {
  const l = listing.value
  if (!l) return []
  const byId = new Map(l.pages.map((p) => [p.id, p]))
  return l.waiting.flatMap((id) => byId.get(id) ?? [])
})

/** Newest first. */
const allPages = computed<PageSummary[]>(() =>
  [...(listing.value?.pages ?? [])].sort((a, b) => b.created_ms - a.created_ms),
)
</script>

<template>
  <p v-if="!listing" class="muted">Loading…</p>
  <template v-else>
    <section v-if="waitingPages.length > 0" class="section">
      <h2>Waiting on You</h2>
      <ul class="pages">
        <li v-for="p in waitingPages" :key="p.id">
          <RouterLink :to="{ name: 'page', params: { id: p.id } }">{{ p.title }}</RouterLink>
          <span class="tag">{{ p.page_type }}</span>
        </li>
      </ul>
    </section>
    <section class="section">
      <h2>All Pages</h2>
      <p v-if="allPages.length === 0" class="muted">No pages yet.</p>
      <ul v-else class="pages">
        <li v-for="p in allPages" :key="p.id">
          <RouterLink :to="{ name: 'page', params: { id: p.id } }">{{ p.title }}</RouterLink>
          <span class="tag">{{ p.page_type }}</span>
          <span v-if="p.closed" class="tag">closed</span>
        </li>
      </ul>
    </section>
  </template>
</template>
