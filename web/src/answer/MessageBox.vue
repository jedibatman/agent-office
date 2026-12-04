<script setup lang="ts">
import { ulid } from 'ulid'
import { computed, ref } from 'vue'
import type { PageWithAnswers } from '../types'
import { forget, send, useOutbox } from './outbox'
import { outboxWord } from './status'

// A box for telling the agent something, on every page, closed ones too. It
// sends a Message for the version on screen through the outbox, which keeps
// trying while the service is away. Messages are never version-gated: M1
// accepts one for any version that still exists.
const props = defineProps<{ page: PageWithAnswers }>()

/** M1's limit, counted as the service counts it: Unicode scalar values. */
const LIMIT = 4_000

const text = ref('')
const box = ref<HTMLTextAreaElement>()
const trimmed = computed(() => text.value.trim())
const count = computed(() => Array.from(trimmed.value).length)
const over = computed(() => count.value > LIMIT)
const canSend = computed(() => count.value > 0 && !over.value)

const outbox = useOutbox(() => props.page.id)
/** This page's messages still on their way, or refused. */
const pending = computed(() => outbox.value.filter((i) => i.body.kind === 'message'))

function messageText(data: unknown): string {
  const t = (data as { text?: unknown } | null)?.text
  return typeof t === 'string' ? t : ''
}

/** Puts focus in the text box, leaving the scroll where the caller put it. */
function focus(): void {
  box.value?.focus({ preventScroll: true })
}
defineExpose({ focus })

function sendMessage(): void {
  if (!canSend.value) return
  const clientId = ulid()
  void send({
    clientId,
    pageId: props.page.id,
    body: { kind: 'message', version: props.page.version, client_id: clientId, data: { text: trimmed.value } },
  })
  text.value = ''
}
</script>

<template>
  <section class="message-box" aria-label="Message the Agent">
    <h2>Message the Agent</h2>
    <textarea ref="box" v-model="text" aria-label="Message" rows="3" placeholder="Anything else the agent should know?"></textarea>
    <div class="message-tools">
      <span class="counter" :class="{ over }">{{ count.toLocaleString() }} / {{ LIMIT.toLocaleString() }}</span>
      <button type="button" :disabled="!canSend" @click="sendMessage">Send Message</button>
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
