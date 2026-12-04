<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { usePage } from '../live'

const route = useRoute()
const id = computed(() => String(route.params.id ?? ''))
const { page, error } = usePage(id)
</script>

<template>
  <p v-if="error?.code === 'not_found'" class="muted">This page doesn't exist, or no longer does.</p>
  <p v-else-if="error && !page" class="muted">The page couldn't be read ({{ error.code }}).</p>
  <p v-else-if="!page" class="muted">Loading…</p>
  <article v-else class="page">
    <h1>{{ page.title }}</h1>
    <p class="tag">{{ page.page_type }}</p>
  </article>
</template>
