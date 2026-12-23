<script setup lang="ts">
import { computed } from 'vue'
import type { CommentThread } from '../comment/threads'
import { shortTime } from '../text/format'
import { Markdown } from '../text/Markdown'
import type { AnswerView, PageType, ReplyView } from '../types'
import AnswerEntry from './AnswerEntry.vue'
import CommentIndex from './CommentIndex.vue'
import { groupThreads, splitComments, threadDomId, threadQuote } from './threads'
import type { PageData } from './types'

// Every answer and message on the page, oldest first, with where each one is
// on its way to the agent. The page view reads its answers and replies again
// on every change, so statuses and threads follow live. A message the agent
// replied to is a thread: one group with its first entry, then the agent's
// replies (marked Agent, drawn as Markdown, with no status) and your
// reply-backs, indented under it, and a Reply button that hands the thread to
// the message box. Each agent reply carries `data-reply-id`, which the page's
// reply pill watches.
//
// Comments and their threads are not rows here (add-comment-popover
// D8): when the page has comments, the section starts with the Comments index,
// then the message rows under "Messages". Without them it is drawn as before.
const props = defineProps<{
  answers: AnswerView[]
  replies: ReplyView[]
  version?: number
  type: PageType
  data: PageData | undefined
  /** The page's comment threads, stored or on their way, for the Comments index. */
  comments?: CommentThread[]
  /** The comments that sit on the version shown, by their place on the page. */
  located?: ReadonlyMap<string, number>
  /** The comments whose item is on the version shown but isn't drawn now. */
  hidden?: ReadonlySet<string>
  /** Threads with a reply you haven't seen. */
  unseen?: ReadonlySet<string>
  /** Whether the page has been drawn, so `located` is complete. */
  ready?: boolean
}>()

const emit = defineEmits<{
  reply: [target: { thread: string; quote: string }]
  /** Show in the Comments index. */
  show: [id: string, row: HTMLElement]
  /** Dismiss on a comment the outbox gave up on. */
  dismiss: [clientId: string]
}>()

const none = new Map<string, number>()
const noneUnseen: ReadonlySet<string> = new Set()
const rows = computed(() => splitComments(groupThreads(props.answers, props.replies)).messages)
const comments = computed(() => props.comments ?? [])
</script>

<template>
  <section v-if="rows.length > 0 || comments.length > 0" class="answers" aria-label="Answers and Messages">
    <h2>Answers and Messages</h2>
    <template v-if="comments.length > 0">
      <CommentIndex
        :threads="comments"
        :shown="version ?? 0"
        :located="located ?? none"
        :hidden="hidden"
        :unseen="unseen ?? noneUnseen"
        :ready="ready ?? false"
        @show="(id: string, row: HTMLElement) => emit('show', id, row)"
        @dismiss="emit('dismiss', $event)"
      />
      <h3 v-if="rows.length > 0" class="answers-sub">Messages</h3>
    </template>
    <ul v-if="rows.length > 0" class="answer-rows">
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
