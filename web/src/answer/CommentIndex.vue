<script setup lang="ts">
import { computed } from 'vue'
import { type CommentThread, type Sits, indexOrder, stateWord } from '../comment/threads'
import Icon from '../icons/Icon.vue'
import { chipQuote, threadDomId } from './threads'

// The Comments index (add-comment-popover D8, D9, D25): every comment on the
// page, stored or still in the outbox, one row each: those that sit on the
// version shown in page order, then the rest, newest version first. A row
// holds the quote and the comment on one line each, the state in words (the
// clock while the agent has it to answer, unless the words are a refused
// reply's, the dot for a reply you haven't seen), and Show, which opens the thread: pinned at its highlight or its
// item's marker, or beside this row when it has neither. A note beside the state says "Made on version N"
// for another version's, and, once the page is drawn and its text looked for,
// "Outdated" for one that sits nowhere on it, or "Not shown now" for one
// whose item isn't drawn or is in a folded group (add-comments-everywhere D5, D17). An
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
  /** Where each thread sits on the version shown, those with a place first, in page order. */
  places: ReadonlyMap<string, Sits>
  /** Threads with a reply you haven't seen. */
  unseen: ReadonlySet<string>
  /** Whether the page has been drawn, its report too: before then not everything has its place, and no row says it is Outdated. */
  ready: boolean
}>()

const emit = defineEmits<{ show: [id: string, row: HTMLElement]; dismiss: [clientId: string] }>()

const rows = computed(() => {
  const placed = [...props.places].filter(([, sits]) => sits === 'placed' || sits === 'folded')
  return indexOrder(props.threads, props.shown, new Map(placed.map(([id], i) => [id, i])))
})

/** Why a comment can't be seen on the page; nothing for one that can. */
const WHY: Record<Sits, string | undefined> = {
  placed: undefined,
  folded: 'Not shown now',
  hidden: 'Not shown now',
  outdated: 'Outdated',
  gone: 'Outdated',
}

/**
 * What a row says of where its comment is: the version it was made on, if
 * another, and why it can't be seen on this one, if it can't. A comment
 * never sent has no place and says only its state; a refused reply-back
 * leaves its stored comment as it was.
 */
function note(t: CommentThread): string {
  const made = t.version === props.shown ? [] : [`Made on version ${t.version}`]
  const sits = props.places.get(t.id)
  const why = props.ready && sits ? WHY[sits] : undefined
  return [...made, ...(why ? [why] : [])].join(' · ')
}

/** The clock goes with the words beside it, so "Not Sent" has none, though the agent may still have the comment. */
const waits = (t: CommentThread) => t.awaiting && t.state.kind !== 'not_sent'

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
        <span class="comment-index-state" :class="{ unseen: unseen.has(t.id), awaiting: waits(t) }">
          <span v-if="unseen.has(t.id)" class="comment-dot"></span>
          <Icon v-else-if="waits(t)" name="awaiting-reply" />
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
