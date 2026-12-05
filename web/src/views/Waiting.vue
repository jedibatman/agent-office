<script setup lang="ts">
import HeldList, { type HeldSection } from '../list/HeldList.vue'
import { DEFAULT_QUERY } from '../list/model'
import { useListing } from '../live'

const { listing } = useListing()
// Oldest first, as the service lists them (pinned pages first, as everywhere).
const SECTIONS: HeldSection[] = [
  { key: 'waiting', heading: 'Waiting on You', icon: 'waitingOnYou', query: { ...DEFAULT_QUERY, show: 'waiting', sort: 'oldest' } },
]
</script>

<template>
  <h1 class="sr-only">Waiting on You</h1>
  <p v-if="!listing" class="muted">Loading…</p>
  <HeldList v-else :listing="listing" :sections="SECTIONS">
    <template #empty>
      <p class="muted">Nothing is waiting on you.</p>
    </template>
  </HeldList>
</template>
