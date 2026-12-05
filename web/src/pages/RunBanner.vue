<script setup lang="ts">
import { nextTick, ref } from 'vue'
import Icon from '../icons/Icon.vue'
import { clockTime } from '../text/format'
import type { RunBrief } from '../types'

// Shown while the page's owner session has an open unattended run that no
// Stop has landed on (the server marks such a run `stopped`, so a reload or
// another tab doesn't bring it back during the kill grace). Stop asks
// first (the page view clears the last Stop's problem then); confirming
// hands the request to the page view, which shows the result after the
// banner has gone. Keyed by run, so a new run starts with the confirm step
// closed.
defineProps<{ run: RunBrief; busy: boolean; problem: string }>()
const emit = defineEmits<{ stop: []; confirming: [] }>()

const confirming = ref(false)
const region = ref<HTMLElement>()
const stopButton = ref<HTMLButtonElement>()

async function open(): Promise<void> {
  emit('confirming')
  confirming.value = true
  await nextTick()
  region.value?.focus()
}

async function cancel(): Promise<void> {
  confirming.value = false
  await nextTick()
  stopButton.value?.focus()
}
</script>

<template>
  <section class="card run-banner" aria-label="Unattended run">
    <div class="run-row">
      <p class="run-line"><Icon name="unattended" />Running unattended since {{ clockTime(run.started_ms) }}</p>
      <button v-if="!confirming" ref="stopButton" type="button" @click="open"><Icon name="stop" />Stop</button>
    </div>
    <section
      v-if="confirming"
      ref="region"
      class="stop-confirm"
      role="alertdialog"
      aria-label="Stop this run?"
      aria-describedby="stop-run-ask"
      tabindex="-1"
      @keydown.esc="cancel"
    >
      <p id="stop-run-ask">
        Stop this run? The answers it started with, and any still waiting for this session, are set aside.
      </p>
      <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
      <div class="confirm-actions">
        <button type="button" @click="cancel">Cancel</button>
        <button type="button" class="danger" :disabled="busy" @click="emit('stop')">Stop Run</button>
      </div>
    </section>
  </section>
</template>
