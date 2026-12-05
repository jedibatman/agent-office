<script setup lang="ts">
import { ref, useId } from 'vue'
import ConfirmDialog from '../ui/ConfirmDialog.vue'

// Stop's confirm step, as a modal dialog. The page view keeps it outside
// the run banner, so it stays open if the run ends by itself meanwhile:
// then it says so, with one Close. Confirming hands the request to the
// page view, which closes it once the reply is in.
defineProps<{
  busy: boolean
  problem: string
  /** The run it was opened for is no longer open. */
  ended: boolean
  /** Takes focus on close (the page's heading, once Stop has gone). */
  restoreTo?: HTMLElement
}>()
const emit = defineEmits<{ stop: []; close: [] }>()

const dialog = ref<InstanceType<typeof ConfirmDialog>>()
const askId = useId()

defineExpose({
  /** Only Stop's click or key press calls this. */
  open: () => dialog.value?.open(),
  close: (focus?: boolean) => dialog.value?.close(focus),
})
</script>

<template>
  <ConfirmDialog
    ref="dialog"
    class="stop-confirm"
    label="Stop this run?"
    :described-by="askId"
    :cancel-label="ended ? 'Close' : 'Cancel'"
    :restore-to="restoreTo"
    @close="emit('close')"
  >
    <p v-if="ended" :id="askId">This run has already ended.</p>
    <template v-else>
      <p :id="askId">
        Stop this run? The answers it started with, and any still waiting for this session, are set aside.
      </p>
      <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
    </template>
    <template #actions>
      <button v-if="!ended" type="button" class="danger" :disabled="busy" @click="emit('stop')">Stop Run</button>
    </template>
  </ConfirmDialog>
</template>
