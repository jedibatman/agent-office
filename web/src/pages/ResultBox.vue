<script setup lang="ts">
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import type { ResultBlock } from './shapes'

// The outcome the agent reported after acting. Outcome words are coloured as
// the it-pages kit colours them; any other word stays plain.
defineProps<{ result: ResultBlock }>()

const TONES: Record<string, string[]> = {
  ok: ['pass', 'passed', 'done', 'applied', 'approved', 'posted', 'merged', 'created', 'closed', 'ok'],
  bad: ['fail', 'failed', 'error', 'rejected', 'blocked', 'not applied', 'not posted'],
  warn: ['skipped', 'deferred', 'held', 'pending', 'waiting', 'undecided'],
}

function tone(outcome: string): string | undefined {
  const word = outcome.trim().toLowerCase()
  return Object.keys(TONES).find((t) => TONES[t]?.includes(word))
}
</script>

<template>
  <section class="card result">
    <h2>{{ result.heading }}</h2>
    <Markdown :text="result.text" />
    <ul v-if="result.rows.length > 0" class="result-rows" role="list">
      <li v-for="(row, i) in result.rows" :key="i">
        <SafeLink :href="row.url">{{ row.name }}</SafeLink>
        <span class="tag outcome" :class="tone(row.outcome)" :title="row.outcome">{{ row.outcome }}</span>
        <span v-if="row.note" class="muted">{{ row.note }}</span>
      </li>
    </ul>
  </section>
</template>
