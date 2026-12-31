<script setup lang="ts">
import { computed } from 'vue'
import { shortTime } from '../text/format'
import type { AnswerStatus, AnswerView } from '../types'
import { commentQuote, kindWord, madeBy, sentText, statusWord } from './status'
import { answerLines } from './submitted'
import type { PageData } from './types'

// One answer, message or comment, as its row in Answers and Messages shows
// it: kind, version, when, who, where it is on its way to the agent, a
// comment's quote, and what it sent. A comment made on a version other than
// `version` (the one shown) says so, since the report highlights only the
// version shown. An answer lists what it sent by the rules of its own type,
// one plain-text line per item, named from `data` (the version that names it,
// which the list finds); an item that version lacks shows as its id. Drawn as
// a fragment inside the caller's row.
const props = defineProps<{ answer: AnswerView; version?: number; data: PageData | undefined }>()

/** The result tones the pages use: taken is done, set aside is refused, the rest are on their way. */
const TONES: Record<AnswerStatus, string> = { held: 'warn', claimed: 'warn', taken: 'ok', set_aside: 'bad' }

const row = computed(() => {
  const a = props.answer
  let text: string | undefined
  if (a.kind !== 'answer') text = sentText(a)
  else {
    const lines = answerLines(a.page_type, props.data, a.data)
    text = lines.length > 0 ? lines.join('\n') : undefined
  }
  return {
    kind: kindWord(a.kind),
    version: a.version,
    made: shortTime(a.made_ms),
    by: madeBy(a),
    status: statusWord(a),
    tone: TONES[a.status],
    text,
    quote: commentQuote(a),
    older: a.kind === 'comment' && props.version !== undefined && a.version !== props.version,
  }
})
</script>

<template>
  <span class="tag">{{ row.kind }}</span>
  <span class="muted">Version {{ row.version }} · {{ row.made }} · {{ row.by }}</span>
  <span class="tag answer-status" :class="row.tone">{{ row.status }}</span>
  <span v-if="row.older" class="muted">on version {{ row.version }}</span>
  <blockquote v-if="row.quote !== undefined" class="answer-quote">{{ row.quote }}</blockquote>
  <p v-if="row.text !== undefined" class="answer-text">{{ row.text }}</p>
</template>
