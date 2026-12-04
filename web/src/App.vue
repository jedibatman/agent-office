<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink, RouterView } from 'vue-router'
import { useListing } from './live'
import NotPaired from './views/NotPaired.vue'

const { listing, connected, unpaired } = useListing()
const waitingCount = computed(() => listing.value?.waiting.length ?? 0)
</script>

<template>
  <NotPaired v-if="unpaired" />
  <template v-else>
    <header class="top">
      <RouterLink class="brand" to="/">Agent Office</RouterLink>
      <nav class="nav">
        <RouterLink to="/">All Pages</RouterLink>
        <RouterLink to="/waiting">Waiting on You ({{ waitingCount }})</RouterLink>
        <RouterLink to="/settings">Settings</RouterLink>
      </nav>
      <p v-if="!connected" class="offline" role="status">Reconnecting…</p>
    </header>
    <main class="main">
      <RouterView />
    </main>
  </template>
</template>
