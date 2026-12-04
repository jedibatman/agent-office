<script setup lang="ts">
import { computed } from 'vue'
import { shortTime } from '../text/format'
import type { AnswerStatus, AnswerView } from '../types'
import { commentQuote, kindWord, madeBy, sentText, statusWord } from './status'

// Every answer, message and comment on the page, oldest first, with where
// each one is on its way to the agent. The page view reads its answers again
// on every change, so the statuses follow live. A comment shows the text it
// quotes; one made on a version other than `version` (the one shown) says
// so, since the report highlights only the version shown.
const props = defineProps<{ answers: AnswerView[]; version?: number }>()

/** The result tones the pages use: taken is done, set aside is refused, the rest are on their way. */
const TONES: Record<AnswerStatus, string> = { held: 'warn', claimed: 'warn', taken: 'ok', set_aside: 'bad' }

const rows = computed(() =>
  [...props.answers]
    .sort((a, b) => a.made_ms - b.made_ms)
    .map((a) => ({
      id: a.id,
      kind: kindWord(a.kind),
      version: a.version,
      made: shortTime(a.made_ms),
      by: madeBy(a),
      status: statusWord(a),
      tone: TONES[a.status],
      text: sentText(a),
      quote: commentQuote(a),
      older: a.kind === 'comment' && props.version !== undefined && a.version !== props.version,
    })),
)
</script>

<template>
  <section v-if="rows.length > 0" class="answers" aria-label="Answers and Messages">
    <h2>Answers and Messages</h2>
    <ul class="answer-rows">
      <li v-for="r in rows" :key="r.id" class="answer-row">
        <span class="tag">{{ r.kind }}</span>
        <span class="muted">Version {{ r.version }} · {{ r.made }} · {{ r.by }}</span>
        <span class="tag answer-status" :class="r.tone">{{ r.status }}</span>
        <span v-if="r.older" class="muted">on version {{ r.version }}</span>
        <blockquote v-if="r.quote !== undefined" class="answer-quote">{{ r.quote }}</blockquote>
        <p v-if="r.text !== undefined" class="answer-text">{{ r.text }}</p>
      </li>
    </ul>
  </section>
</template>
