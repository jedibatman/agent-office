<script setup lang="ts">
import { computed } from 'vue'
import { type CommentThread, indexOrder, stateWord } from '../comment/threads'
import Icon from '../icons/Icon.vue'
import { chipQuote, threadDomId } from './threads'

// The Comments index (add-comment-popover D8, D9, D25): every comment on the
// page, stored or still in the outbox, one row each: those that sit on the
// version shown in page order, then the rest, newest version first. A row
// holds the quote and the comment on one line each, the state in words (the
// clock while the agent has it to answer, the dot for a reply you haven't
// seen), and Show, which opens the thread: pinned at its highlight, or beside
// this row when it has none. A note beside the state says "Made on version N"
// for another version's, and, once the page is drawn and its text looked for,
// "Outdated" for one that sits nowhere on it, or "Not shown now" for one
// whose item isn't drawn (add-comments-everywhere D5, D17). An
// unseen reply is said in words too (", new reply", as the marker's name
// says it). An Ask's row has the Ask tag before its state
// (add-comments-everywhere D2). A comment the outbox gave up on has Dismiss, named for its quote
// as Show is. Each row
// is the thread's place on the page for the reply pill: it carries
// `data-comment-thread`, which the page's observer watches, and the thread's
// id, which takes focus when the pill goes.
const props = defineProps<{
  threads: CommentThread[]
  /** The version shown. */
  shown: number
  /** The threads that sit on the version shown, by their place on the page. */
  located: ReadonlyMap<string, number>
  /** Threads with a reply you haven't seen. */
  unseen: ReadonlySet<string>
  /** The threads whose item is on the version shown but isn't drawn now. */
  hidden?: ReadonlySet<string>
  /** Whether the page has been drawn, its report too: before then not everything is located, and no row says it is Outdated. */
  ready: boolean
}>()

const emit = defineEmits<{ show: [id: string, row: HTMLElement]; dismiss: [clientId: string] }>()

const rows = computed(() => indexOrder(props.threads, props.shown, props.located))

/**
 * What a row says of where its comment is: the version it was made on, if
 * another, and why it sits nowhere on this one, if it doesn't. A comment
 * never sent sits nowhere and says only its state; a refused reply-back
 * leaves its stored comment as it was.
 */
function note(t: CommentThread): string {
  const made = t.version === props.shown ? [] : [`Made on version ${t.version}`]
  const lost = props.ready && !props.located.has(t.id) && t.entries[0]?.state?.kind !== 'not_sent'
  return [...made, ...(lost ? [props.hidden?.has(t.id) ? 'Not shown now' : 'Outdated'] : [])].join(' · ')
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
        <span v-if="t.ask" class="tag ask">Ask</span>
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
