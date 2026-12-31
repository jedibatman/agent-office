<script lang="ts">
/** What a clear did: how many pages went, and which were refused, with the reason. */
export interface ClearResult {
  deleted: number
  refused: { id: string; title: string; reason: string }[]
  /** Focus was still on Clear Closed Pages (or nowhere) when it finished: the result may take it. */
  focusResult: boolean
}
</script>

<script setup lang="ts">
import { ref, shallowRef, useId } from 'vue'
import { RouterLink } from 'vue-router'
import type { Listing } from '../live'
import type { PageSummary } from '../types'
import { deletePage } from '../pages/deletePage'
import { focusInOrLost } from '../text/focus'
import ConfirmDialog from '../ui/ConfirmDialog.vue'
import { holdReload } from '../update/reload'
import { DEFAULT_QUERY, visibleRows } from './model'

// The confirm step for Clear Closed Pages, as a modal dialog. It lists the
// closed and unpinned pages it will delete (nothing Held or Claimed) and,
// apart, the ones it keeps because an answer hasn't reached their session,
// both as they were when it opened, so nothing an agent does moves it.
// Confirming closes the dialog (focus goes back to Clear Closed Pages) and
// deletes the pages listed, one request each with `held_shown: 0`, except
// any the latest listing shows reopened, republished or pinned since, which
// are kept and named. A page that has gained an answer since is refused by
// the service; the refusal is reported, never retried with a new count.
const props = defineProps<{ listing: Listing }>()
const emit = defineEmits<{ done: [result: ClearResult]; sending: [on: boolean] }>()

const NOT_REACHED = "an answer hasn't reached its session yet"
const CHANGED = 'it changed after this step opened'

const dialog = ref<InstanceType<typeof ConfirmDialog>>()
/** The body, which describes the dialog: its warning and the kept pages are read with its name. */
const bodyId = useId()
const doomed = shallowRef<PageSummary[]>([])
const kept = shallowRef<PageSummary[]>([])
/** The deletes are going out. */
let sending = false
/** What had focus when the step opened: Clear Closed Pages. */
let opener: Element | null = null

const doomedLine = () =>
  doomed.value.length === 1
    ? "This page will be deleted. This can't be undone."
    : `These ${doomed.value.length} pages will be deleted. This can't be undone.`

/**
 * Opens the step over the listing as it is now. Only the Clear Closed Pages
 * click or key press calls this; it does nothing while a clear is still
 * going, and says whether it opened.
 */
function open(): boolean {
  if (sending) return false
  const closedUnpinned = visibleRows(props.listing, { ...DEFAULT_QUERY, show: 'closed' }).filter(
    (p) => p.pinned_ms === null,
  )
  doomed.value = closedUnpinned.filter((p) => p.held === 0 && p.claimed === 0)
  kept.value = closedUnpinned.filter((p) => p.held > 0 || p.claimed > 0)
  opener = document.activeElement
  dialog.value?.open()
  return true
}

/** True when the latest listing shows `page` reopened, republished or pinned since the step opened. */
function changedSince(page: PageSummary): boolean {
  const now = props.listing.pages.find((p) => p.id === page.id)
  return now !== undefined && (!now.closed || now.pinned_ms !== null || now.version !== page.version)
}

async function confirm(): Promise<void> {
  const pages = doomed.value
  if (sending || pages.length === 0) return
  sending = true
  // Until the last one has gone out, on whatever screen you are by then: a reload would cut them short.
  const letReload = holdReload('unsent', () => true)
  dialog.value?.close()
  // Clear Closed Pages is disabled until the deletes are done.
  emit('sending', true)
  const result: ClearResult = { deleted: 0, refused: [], focusResult: false }
  try {
    for (const page of pages) {
      if (changedSince(page)) {
        result.refused.push({ id: page.id, title: page.title, reason: CHANGED })
        continue
      }
      const out = await deletePage(page.id, 0)
      // A page already gone counts as deleted.
      if (out.ok || out.code === 'not_found') result.deleted += 1
      else result.refused.push({ id: page.id, title: page.title, reason: out.code === 'answers_pending' ? NOT_REACHED : out.code })
    }
  } finally {
    letReload()
    sending = false
    emit('sending', false)
  }
  // You may have moved on while the deletes went out: then focus stays there.
  result.focusResult = focusInOrLost(undefined) || document.activeElement === opener
  opener = null
  emit('done', result)
}

defineExpose({ open })
</script>

<template>
  <ConfirmDialog ref="dialog" class="delete-confirm clear-confirm" title="Clear closed pages?" :described-by="bodyId">
    <div :id="bodyId">
      <template v-if="doomed.length > 0">
        <p id="clear-closed-doomed">{{ doomedLine() }}</p>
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
    </div>
    <template #actions>
      <button type="button" class="danger" :disabled="doomed.length === 0" @click="confirm">Delete Pages</button>
    </template>
  </ConfirmDialog>
</template>
