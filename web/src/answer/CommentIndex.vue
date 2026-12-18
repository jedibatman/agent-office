<script setup lang="ts">
import { computed } from 'vue'
import Icon from '../icons/Icon.vue'
import { type CommentThread, indexOrder, stateWord } from '../report/comments'
import { chipQuote, threadDomId } from './threads'

// The Comments index (add-comment-popover D8, D9, D25): every comment on the
// page, stored or still in the outbox, one row each, in report order, then
// the comments on other versions, newest version first. A row holds the
// quote and the comment on one line each, the state in words (the clock
// while the agent has it to answer, the dot for a reply you haven't seen),
// and Show, which opens the thread: pinned at its highlight, or beside this
// row when it has none, as the note beside the state says ("On version N",
// "Text not found", once the report is drawn and its text looked for). An
// unseen reply is said in words too (", new reply", as the marker's name
// says it). A comment the outbox gave up on has Dismiss, named for its quote
// as Show is. Each row
// is the thread's place on the page for the reply pill: it carries
// `data-comment-thread`, which the page's observer watches, and the thread's
// id, which takes focus when the pill goes.
const props = defineProps<{
  threads: CommentThread[]
  /** The version shown. */
  shown: number
  /** The threads painted on the version shown, by their place in the report. */
  located: ReadonlyMap<string, number>
  /** Threads with a reply you haven't seen. */
  unseen: ReadonlySet<string>
  /** Whether the report has been drawn: before then nothing is located, and no row says its text wasn't found. */
  ready: boolean
}>()

const emit = defineEmits<{ show: [id: string, row: HTMLElement]; dismiss: [clientId: string] }>()

const rows = computed(() => indexOrder(props.threads, props.shown, props.located))

/**
 * Why a thread has no highlight, if it has none: another version, or its
 * quote isn't found here. A comment never sent is neither; a refused
 * reply-back leaves its stored comment as it was.
 */
function note(t: CommentThread): string | undefined {
  if (t.version !== props.shown) return `On version ${t.version}`
  if (t.entries[0]?.state?.kind === 'not_sent' || props.located.has(t.id) || !props.ready) return undefined
  return 'Text not found'
}

function show(t: CommentThread, e: MouseEvent): void {
  const row = (e.currentTarget as HTMLElement).closest<HTMLElement>('[data-comment-thread]')
  if (row) emit('show', t.id, row)
}
</script>

<template>
  <h3 class="answers-sub">Comments ({{ threads.length }})</h3>
  <ul class="comment-index">
    <li
      v-for="t in rows"
      :id="threadDomId(t.id)"
      :key="t.id"
      class="comment-index-row"
      tabindex="-1"
      :data-comment-thread="t.id"
    >
      <span class="comment-index-quote" :title="t.anchor.quote">{{ t.anchor.quote }}</span>
      <span class="comment-index-text">{{ t.entries[0]?.text }}</span>
      <span class="comment-index-status">
        <span class="comment-index-state" :class="{ unseen: unseen.has(t.id), awaiting: t.awaiting }">
          <span v-if="unseen.has(t.id)" class="comment-dot"></span>
          <Icon v-else-if="t.awaiting" name="awaiting-reply" />
          {{ stateWord(t.state)
          }}<span v-if="unseen.has(t.id)" class="sr-only">, new reply</span>
        </span>
        <span v-if="note(t)" class="comment-index-note muted">{{ note(t) }}</span>
      </span>
      <span class="comment-index-actions">
        <button
          v-if="t.state.kind === 'not_sent'"
          type="button"
          class="comment-index-dismiss"
          :aria-label="`Dismiss: ${chipQuote(t.anchor.quote)}`"
          @click="t.state.kind === 'not_sent' && emit('dismiss', t.state.clientId)"
        >
          Dismiss
        </button>
        <button type="button" class="comment-index-show" :aria-label="`Show: ${chipQuote(t.anchor.quote)}`" @click="show(t, $event)">Show</button>
      </span>
    </li>
  </ul>
</template>
