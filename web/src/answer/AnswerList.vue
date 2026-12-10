<script setup lang="ts">
import { computed } from 'vue'
import { shortTime } from '../text/format'
import { Markdown } from '../text/Markdown'
import type { AnswerView, PageType, ReplyView } from '../types'
import AnswerEntry from './AnswerEntry.vue'
import { groupThreads, threadDomId, threadQuote } from './threads'
import type { PageData } from './types'

// Every answer, message and comment on the page, oldest first, with where
// each one is on its way to the agent. The page view reads its answers and
// replies again on every change, so statuses and threads follow live. A
// message or comment the agent replied to is a thread: one group with its
// first entry, then the agent's replies (marked Agent, drawn as Markdown,
// with no status) and your reply-backs, indented under it, and a Reply
// button that hands the thread to the message box. Each agent reply carries
// `data-reply-id`, which the page's reply pill watches.
const props = defineProps<{
  answers: AnswerView[]
  replies: ReplyView[]
  version?: number
  type: PageType
  data: PageData | undefined
}>()

const emit = defineEmits<{ reply: [target: { thread: string; quote: string }] }>()

const rows = computed(() => groupThreads(props.answers, props.replies))
</script>

<template>
  <section v-if="rows.length > 0" class="answers" aria-label="Answers and Messages">
    <h2>Answers and Messages</h2>
    <ul class="answer-rows">
      <template v-for="r in rows" :key="r.kind === 'answer' ? r.answer.id : `thread:${r.thread.first.id}`">
        <li v-if="r.kind === 'answer'" class="answer-row">
          <AnswerEntry :answer="r.answer" :version="version" :type="type" :data="data" />
        </li>
        <li v-else class="answer-thread">
          <div
            :id="threadDomId(r.thread.first.id)"
            class="thread"
            role="group"
            tabindex="-1"
            :aria-label="`Thread: ${threadQuote(r.thread.first)}`"
          >
            <div class="answer-row thread-first">
              <AnswerEntry :answer="r.thread.first" :version="version" :type="type" :data="data" />
            </div>
            <ul class="thread-entries">
              <template v-for="e in r.thread.entries" :key="e.kind === 'reply' ? `reply:${e.reply.id}` : e.answer.id">
                <li v-if="e.kind === 'reply'" class="answer-row thread-entry thread-reply" :data-reply-id="e.reply.id">
                  <span class="tag thread-agent">Agent</span>
                  <span class="muted">{{ shortTime(e.reply.made_ms) }}</span>
                  <Markdown class="thread-reply-text" :text="e.reply.text" />
                </li>
                <li v-else class="answer-row thread-entry">
                  <AnswerEntry :answer="e.answer" :version="version" :type="type" :data="data" />
                </li>
              </template>
            </ul>
            <div class="thread-actions">
              <button
                type="button"
                :aria-label="`Reply: ${threadQuote(r.thread.first)}`"
                @click="emit('reply', { thread: r.thread.first.id, quote: threadQuote(r.thread.first) })"
              >
                Reply
              </button>
            </div>
          </div>
        </li>
      </template>
    </ul>
  </section>
</template>
