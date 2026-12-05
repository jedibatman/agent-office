<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import ConfirmDialog from '../ui/ConfirmDialog.vue'
import type { PageWithAnswers } from '../types'

// The step between a Delete and the delete itself, as a modal dialog. The
// counts come from the page's answers, which its owner reads again on every
// answer change, so they follow live while this is open. Confirming sends
// the Held count shown: the service refuses if it no longer matches. Until
// the page is read it says so; once the page is gone, or replaced by a new
// page under its id, it says that, with one Close. Opened from a list row,
// it names the page (`name`), since the rows may have moved under the
// click. Its body is its description, so the warning is read with its name.
const props = defineProps<{
  page: PageWithAnswers | undefined
  busy: boolean
  problem: string
  gone?: boolean
  /** The page was deleted and its id published again since this opened. */
  replaced?: boolean
  /** The page's title, shown as plain text when it opens from a list row. */
  name?: string
}>()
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
const ended = computed(() => !!props.gone || !!props.replaced)
const canDelete = computed(() => !!props.page && !ended.value && claimed.value === 0 && !props.busy)
const bodyId = useId()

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
    :described-by="bodyId"
    :cancel-label="ended ? 'Close' : 'Cancel'"
    @close="emit('close')"
  >
    <div :id="bodyId">
      <p v-if="name" class="confirm-subject">{{ name }}</p>
      <p v-if="gone">This page was deleted, or never existed.</p>
      <p v-else-if="replaced">This page was replaced by a new page with the same id. Close this and look again.</p>
      <template v-else-if="page">
        <p>This can't be undone.</p>
        <p v-if="held > 0">{{ heldLine }}</p>
        <p v-if="work">Other sessions write rows on this page.</p>
        <p v-if="claimed > 0" class="muted">An answer is being delivered. Try again in a moment.</p>
        <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
      </template>
      <p v-else class="muted">Loading…</p>
    </div>
    <template #actions>
      <button v-if="!ended" type="button" class="danger" :disabled="!canDelete" @click="confirm">Delete</button>
    </template>
  </ConfirmDialog>
</template>
