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
</script>

<template>
  <section class="section">
    <h2>Waiting on You</h2>
    <p v-if="!listing" class="muted">Loading…</p>
    <p v-else-if="waitingPages.length === 0" class="muted">Nothing is waiting on you.</p>
    <ul v-else class="pages">
      <li v-for="p in waitingPages" :key="p.id">
        <RouterLink :to="{ name: 'page', params: { id: p.id } }">{{ p.title }}</RouterLink>
        <span class="tag">{{ p.page_type }}</span>
      </li>
    </ul>
  </section>
</template>
