<script lang="ts">
/** What a clear did: how many pages went, and which were refused, with the reason. */
export interface ClearResult {
  deleted: number
  refused: { id: string; title: string; reason: string }[]
  /** Focus was still in the step (or nowhere) when it finished: the result may take it. */
  focusResult: boolean
}
</script>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { RouterLink } from 'vue-router'
import type { Listing } from '../live'
import type { PageSummary } from '../types'
import { deletePage } from '../pages/deletePage'
import { focusInOrLost } from '../text/focus'
import { DEFAULT_QUERY, visibleRows } from './model'

// The confirm step for Clear Closed Pages. It lists the closed and unpinned
// pages it will delete (nothing Held or Claimed) and, apart, the ones it
// keeps because an answer hasn't reached their session, both as they were
// when it opened, so nothing an agent does moves it. Confirming deletes the
// pages listed, one request each with `held_shown: 0`, except any the
// latest listing shows reopened, republished or pinned since, which are
// kept and named. A page that has gained an answer since is refused by the
// service; the refusal is reported, never retried with a new count.
const props = defineProps<{ listing: Listing }>()
const emit = defineEmits<{ done: [result: ClearResult]; cancel: [] }>()

const NOT_REACHED = "an answer hasn't reached its session yet"
const CHANGED = 'it changed after this step opened'

const closedUnpinned = visibleRows(props.listing, { ...DEFAULT_QUERY, show: 'closed' }).filter(
  (p) => p.pinned_ms === null,
)
const doomed = closedUnpinned.filter((p) => p.held === 0 && p.claimed === 0)
const kept = closedUnpinned.filter((p) => p.held > 0 || p.claimed > 0)
const doomedLine =
  doomed.length === 1
    ? "This page will be deleted. This can't be undone."
    : `These ${doomed.length} pages will be deleted. This can't be undone.`

/** True when the latest listing shows `page` reopened, republished or pinned since the step opened. */
function changedSince(page: PageSummary): boolean {
  const now = props.listing.pages.find((p) => p.id === page.id)
  return now !== undefined && (!now.closed || now.pinned_ms !== null || now.version !== page.version)
}

const sending = ref(false)
const region = ref<HTMLElement>()
// Focus moves here, and back to what opened the step if it is cancelled
// while focus is in it (or nowhere).
const opener = document.activeElement instanceof HTMLElement ? document.activeElement : undefined
let finished = false
onMounted(() => region.value?.focus())
onBeforeUnmount(() => {
  if (!finished && opener?.isConnected && focusInOrLost(region.value)) opener.focus()
})

function cancel(): void {
  if (!sending.value) emit('cancel')
}

async function confirm(): Promise<void> {
  if (sending.value || doomed.length === 0) return
  sending.value = true
  const result: ClearResult = { deleted: 0, refused: [], focusResult: false }
  for (const page of doomed) {
    if (changedSince(page)) {
      result.refused.push({ id: page.id, title: page.title, reason: CHANGED })
      continue
    }
    const out = await deletePage(page.id, 0)
    // A page already gone counts as deleted.
    if (out.ok || out.code === 'not_found') result.deleted += 1
    else result.refused.push({ id: page.id, title: page.title, reason: out.code === 'answers_pending' ? NOT_REACHED : out.code })
  }
  // You may have moved on while the deletes went out: then focus stays there.
  result.focusResult = focusInOrLost(region.value)
  finished = true
  emit('done', result)
}
</script>

<template>
  <section
    ref="region"
    class="card delete-confirm clear-confirm"
    role="alertdialog"
    aria-labelledby="clear-closed-title"
    tabindex="-1"
    @keydown.esc="cancel"
  >
    <h2 id="clear-closed-title">Clear closed pages?</h2>
    <template v-if="doomed.length > 0">
      <p id="clear-closed-doomed">{{ doomedLine }}</p>
      <ul class="clear-list" aria-labelledby="clear-closed-doomed">
        <li v-for="p in doomed" :key="p.id">{{ p.title }}</li>
      </ul>
    </template>
    <p v-else>None can be deleted now.</p>
    <template v-if="kept.length > 0">
      <p id="clear-closed-kept">Kept, because an answer hasn't reached its session yet:</p>
      <ul class="clear-list" aria-labelledby="clear-closed-kept">
        <li v-for="p in kept" :key="p.id">
          <RouterLink :to="{ name: 'page', params: { id: p.id } }">{{ p.title }}</RouterLink>
        </li>
      </ul>
    </template>
    <div class="confirm-actions">
      <button type="button" :disabled="sending" @click="cancel">Cancel</button>
      <button type="button" class="danger" :disabled="sending || doomed.length === 0" @click="confirm">Delete Pages</button>
    </div>
  </section>
</template>
