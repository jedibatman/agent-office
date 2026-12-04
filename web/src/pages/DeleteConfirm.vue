<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { focusInOrLost } from '../text/focus'
import type { PageWithAnswers } from '../types'

// The step between the header's Delete and the delete itself. The counts
// come from the page's answers, which the page view reads again on every
// answer change, so they follow live while this is open. Confirming sends
// the Held count shown: the service refuses if it no longer matches.
const props = defineProps<{ page: PageWithAnswers; busy: boolean; problem: string }>()
const emit = defineEmits<{ confirm: [heldShown: number]; cancel: [] }>()

const held = computed(() => props.page.answers.filter((a) => a.status === 'held').length)
const heldLine = computed(() =>
  held.value === 1
    ? "1 answer, message or comment hasn't reached the session yet. It'll be discarded."
    : `${held.value} answers, messages or comments haven't reached the session yet. They'll be discarded.`,
)
const claimed = computed(() => props.page.answers.filter((a) => a.status === 'claimed').length)
const work = computed(() => props.page.page_type === 'work')
const canDelete = computed(() => claimed.value === 0 && !props.busy)

const region = ref<HTMLElement>()
// Focus moves here, and back to what opened the step when it closes, if
// that is still on the page and focus is in the step or nowhere (a button
// disabled while busy drops it): a step closed while you are elsewhere (its
// row removed by a live change) leaves focus be.
const opener = document.activeElement instanceof HTMLElement ? document.activeElement : undefined
onMounted(() => region.value?.focus())
onBeforeUnmount(() => {
  if (opener?.isConnected && focusInOrLost(region.value)) opener.focus()
})

function confirm(): void {
  if (canDelete.value) emit('confirm', held.value)
}
</script>

<template>
  <section
    ref="region"
    class="card delete-confirm"
    role="alertdialog"
    aria-labelledby="delete-confirm-title"
    tabindex="-1"
    @keydown.esc="emit('cancel')"
  >
    <h2 id="delete-confirm-title">Delete this page?</h2>
    <p>This can't be undone.</p>
    <p v-if="held > 0">
      {{ heldLine }}
    </p>
    <p v-if="work">Other sessions write rows on this page.</p>
    <p v-if="claimed > 0" class="muted">An answer is being delivered. Try again in a moment.</p>
    <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
    <div class="confirm-actions">
      <button type="button" @click="emit('cancel')">Cancel</button>
      <button type="button" class="danger" :disabled="!canDelete" @click="confirm">Delete</button>
    </div>
  </section>
</template>
