<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, nextTick, ref } from 'vue'
import type { PageWithAnswers } from '../types'
import { messageKey } from './messageKeys'
import { forget, send, useOutbox } from './outbox'
import { outboxWord } from './status'

// A box for telling the agent something, on every page, closed ones too. It
// sends a Message for the version on screen through the outbox, which keeps
// trying while the service is away. Messages are never version-gated: M1
// accepts one for any version that still exists. Reply on a thread sets the
// Replying To chip: the next message names that thread (`data.thread`) and
// the chip clears once it is handed to the outbox. The chip describes the
// text box, so a screen reader hears it on focus. Enter sends, and Enter
// with a modifier is a new line (`messageKeys.ts`); the hint beside the
// counter says so and describes the box too.
const props = defineProps<{ page: PageWithAnswers }>()

/** M1's limit, counted as the service counts it: Unicode scalar values. */
const LIMIT = 4_000

const text = ref('')
const box = ref<HTMLTextAreaElement>()
const section = ref<HTMLElement>()
/** The thread the next message replies in, with the quote the chip shows. */
const chip = ref<{ thread: string; quote: string }>()
const trimmed = computed(() => text.value.trim())
const count = computed(() => Array.from(trimmed.value).length)
const over = computed(() => count.value > LIMIT)
const canSend = computed(() => count.value > 0 && !over.value)

const outbox = useOutbox(() => props.page.id)
/** The page's comments: a reply-back to one shows in its thread card, not here (add-comment-popover D21). */
const comments = computed(() => new Set<unknown>(props.page.answers.filter((a) => a.kind === 'comment').map((a) => a.id)))
/** This page's messages still on their way, or refused. */
const pending = computed(() =>
  outbox.value.filter((i) => i.body.kind === 'message' && !comments.value.has((i.body.data as { thread?: unknown } | null)?.thread)),
)

function messageText(data: unknown): string {
  const t = (data as { text?: unknown } | null)?.text
  return typeof t === 'string' ? t : ''
}

/** Puts focus in the text box, leaving the scroll where the caller put it. */
function focus(): void {
  box.value?.focus({ preventScroll: true })
}

/**
 * Reply was pressed on a thread: set the chip, bring the box into view and
 * focus it. Only that click or key press calls this.
 */
function replyTo(target: { thread: string; quote: string }): void {
  chip.value = { ...target }
  void nextTick(() => {
    section.value?.scrollIntoView({ block: 'center' })
    focus()
  })
}

/** Clear was pressed: the next message names no thread, and focus goes back to the box. */
function clearChip(): void {
  chip.value = undefined
  focus()
}
defineExpose({ focus, replyTo })

function sendMessage(): void {
  if (!canSend.value) return
  const clientId = ulid()
  const thread = chip.value?.thread
  const data = thread === undefined ? { text: trimmed.value } : { text: trimmed.value, thread }
  void send({
    clientId,
    pageId: props.page.id,
    body: { kind: 'message', version: props.page.version, client_id: clientId, data },
  })
  text.value = ''
  chip.value = undefined
}

/**
 * Enter sends and never adds a line, even when there is nothing to send.
 * Enter with any modifier is a new line, which the box adds itself, so every
 * mix of modifiers behaves the same. It goes through the browser's own
 * editing, so Undo takes it back and `v-model` hears the input event;
 * setting the text directly is only the fallback. The browser doesn't scroll
 * to a caret moved this way, so a new line at the end scrolls the box to its
 * bottom.
 */
function onKeydown(e: KeyboardEvent): void {
  const action = messageKey(e)
  if (action === 'default') return
  e.preventDefault()
  if (action === 'send') {
    // One held down since before the box had focus isn't a press here (rewriting-state-and-sent-threads D7).
    if (!e.repeat) sendMessage()
    return
  }
  const el = e.target as HTMLTextAreaElement
  if (!document.execCommand('insertText', false, '\n')) {
    el.setRangeText('\n', el.selectionStart, el.selectionEnd, 'end')
    el.dispatchEvent(new Event('input', { bubbles: true }))
  }
  if (el.selectionEnd === el.value.length) el.scrollTop = el.scrollHeight
}

/** The ids that describe the text box: the chip while it is set, and the hint. */
const describedBy = computed(() => (chip.value ? 'reply-chip-text message-hint' : 'message-hint'))
</script>

<template>
  <section ref="section" class="message-box" aria-label="Message the Agent">
    <h2>Message the Agent</h2>
    <div v-if="chip" class="reply-chip">
      <!-- One line, so the description reads "Replying To <quote>" with the space kept. -->
      <p id="reply-chip-text" class="reply-chip-text"><span class="reply-chip-label">Replying To</span> <span class="reply-chip-quote">{{ chip.quote }}</span></p>
      <button type="button" class="reply-chip-clear" @click="clearChip">Clear</button>
    </div>
    <textarea
      ref="box"
      v-model="text"
      aria-label="Message"
      :aria-describedby="describedBy"
      rows="3"
      placeholder="Anything else the agent should know?"
      @keydown="onKeydown"
    ></textarea>
    <div class="message-tools">
      <span class="message-meta">
        <span class="counter" :class="{ over }">{{ count.toLocaleString() }} / {{ LIMIT.toLocaleString() }}</span>
        <span id="message-hint" class="message-hint">Enter to send, Shift or Cmd with Enter for a new line</span>
      </span>
      <button type="button" :disabled="!canSend" @click="sendMessage">{{ chip ? 'Send Reply' : 'Send Message' }}</button>
    </div>
    <p v-if="over" class="problem" role="alert">Messages are limited to {{ LIMIT.toLocaleString() }} characters.</p>
    <ul v-if="pending.length > 0" class="message-outbox">
      <li v-for="item in pending" :key="item.clientId">
        <span class="answer-text">{{ messageText(item.body.data) }}</span>
        <span class="muted outbox-state">{{ outboxWord(item.state, item.code) }}</span>
        <button v-if="item.state === 'failed'" type="button" @click="forget(item.clientId)">Dismiss</button>
      </li>
    </ul>
  </section>
</template>
