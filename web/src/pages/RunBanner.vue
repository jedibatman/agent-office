<script setup lang="ts">
import { ref, useId } from 'vue'
import Icon from '../icons/Icon.vue'
import { clockTime } from '../text/format'
import type { RunBrief } from '../types'
import ConfirmDialog from '../ui/ConfirmDialog.vue'

// Shown while the page's owner session has an open unattended run that no
// Stop has landed on (the server marks such a run `stopped`, so a reload or
// another tab doesn't bring it back during the kill grace). Stop asks
// first, in a modal dialog (the page view clears the last Stop's problem
// then); confirming hands the request to the page view, which shows the
// result after the banner has gone. Keyed by run, so a new run starts with
// the dialog closed.
defineProps<{ run: RunBrief; busy: boolean; problem: string }>()
const emit = defineEmits<{ stop: []; confirming: [] }>()

const dialog = ref<InstanceType<typeof ConfirmDialog>>()
const askId = useId()

/** Stop was pressed: only its click or key press opens the dialog. */
function open(): void {
  emit('confirming')
  dialog.value?.open()
}
</script>

<template>
  <section class="card run-banner" aria-label="Unattended run">
    <div class="run-row">
      <p class="run-line"><Icon name="unattended" />Running unattended since {{ clockTime(run.started_ms) }}</p>
      <button type="button" @click="open"><Icon name="stop" />Stop</button>
    </div>
    <ConfirmDialog ref="dialog" class="stop-confirm" label="Stop this run?" :described-by="askId">
      <p :id="askId">
        Stop this run? The answers it started with, and any still waiting for this session, are set aside.
      </p>
      <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
      <template #actions>
        <button type="button" class="danger" :disabled="busy" @click="emit('stop')">Stop Run</button>
      </template>
    </ConfirmDialog>
  </section>
</template>
