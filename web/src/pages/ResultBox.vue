<script setup lang="ts">
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { nameOf, resultInfo } from '../comment/items'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import type { ResultBlock } from './shapes'

// The outcome the agent reported after acting. Outcome words are coloured as
// the it-pages kit colours them; any other word stays plain.
defineProps<{ result: ResultBlock }>()
const comments = useComments()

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
  <section class="card result" v-bind="comments.item({ kind: 'result' })">
    <CommentTools v-if="comments.on" :item="{ kind: 'result' }" :name="nameOf(result.heading, () => resultInfo(result))" />
    <h2 v-bind="comments.part('heading')">{{ result.heading }}</h2>
    <Markdown :text="result.text" v-bind="comments.part('text')" />
    <ul v-if="result.rows.length > 0" class="result-rows" role="list">
      <li v-for="(row, i) in result.rows" :key="i">
        <SafeLink :href="row.url" v-bind="comments.part('rows')">{{ row.name }}</SafeLink>
        <span class="tag outcome" :class="tone(row.outcome)" :title="row.outcome" v-bind="comments.part('rows')">{{ row.outcome }}</span>
        <span v-if="row.note" class="muted" v-bind="comments.part('rows')">{{ row.note }}</span>
      </li>
    </ul>
  </section>
</template>
