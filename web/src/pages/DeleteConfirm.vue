<script setup lang="ts">
import { computed, ref } from 'vue'
import ConfirmDialog from '../ui/ConfirmDialog.vue'
import type { PageWithAnswers } from '../types'

// The step between a Delete and the delete itself, as a modal dialog. The
// counts come from the page's answers, which its owner reads again on every
// answer change, so they follow live while this is open. Confirming sends
// the Held count shown: the service refuses if it no longer matches. Until
// the page is read it says so; once the page is gone it says that, with
// one Close.
const props = defineProps<{ page: PageWithAnswers | undefined; busy: boolean; problem: string; gone?: boolean }>()
const emit = defineEmits<{ confirm: [heldShown: number]; close: [] }>()

const answers = computed(() => props.page?.answers ?? [])
const held = computed(() => answers.value.filter((a) => a.status === 'held').length)
const heldLine = computed(() =>
  held.value === 1
    ? "1 answer, message or comment hasn't reached the session yet. It'll be discarded."
    : `${held.value} answers, messages or comments haven't reached the session yet. They'll be discarded.`,
)
const claimed = computed(() => answers.value.filter((a) => a.status === 'claimed').length)
const work = computed(() => props.page?.page_type === 'work')
const canDelete = computed(() => !!props.page && !props.gone && claimed.value === 0 && !props.busy)

const dialog = ref<InstanceType<typeof ConfirmDialog>>()

function confirm(): void {
  if (canDelete.value) emit('confirm', held.value)
}

defineExpose({
  open: () => dialog.value?.open(),
  close: (focus?: boolean) => dialog.value?.close(focus),
})
</script>

<template>
  <ConfirmDialog
    ref="dialog"
    class="delete-confirm"
    title="Delete this page?"
    :cancel-label="gone ? 'Close' : 'Cancel'"
    @close="emit('close')"
  >
    <p v-if="gone">This page was deleted, or never existed.</p>
    <template v-else-if="page">
      <p>This can't be undone.</p>
      <p v-if="held > 0">{{ heldLine }}</p>
      <p v-if="work">Other sessions write rows on this page.</p>
      <p v-if="claimed > 0" class="muted">An answer is being delivered. Try again in a moment.</p>
      <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
    </template>
    <p v-else class="muted">Loading…</p>
    <template #actions>
      <button v-if="!gone" type="button" class="danger" :disabled="!canDelete" @click="confirm">Delete</button>
    </template>
  </ConfirmDialog>
</template>
