<script setup lang="ts">
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import type { ResultBlock } from './shapes'

// The outcome the agent reported after acting.
defineProps<{ result: ResultBlock }>()
</script>

<template>
  <section class="card result">
    <h2>{{ result.heading }}</h2>
    <Markdown :text="result.text" />
    <ul v-if="result.rows.length > 0" class="result-rows">
      <li v-for="(row, i) in result.rows" :key="i">
        <SafeLink :href="row.url">{{ row.name }}</SafeLink>
        <span class="tag outcome">{{ row.outcome }}</span>
        <span v-if="row.note" class="muted">{{ row.note }}</span>
      </li>
    </ul>
  </section>
</template>
