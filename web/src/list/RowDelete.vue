<script setup lang="ts">
import { type EffectScope, effectScope, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { usePage } from '../live'
import DeleteConfirm from '../pages/DeleteConfirm.vue'
import { deleteFailureLine, deletePage } from '../pages/deletePage'
import type { PageWithAnswers } from '../types'

// The page header's confirm step, opened from a list row. The page is read
// live while the dialog is open, so its counts follow; if the page goes
// meanwhile, the dialog says so and offers Close. It never closes by
// itself.
const emit = defineEmits<{
  /** The page is deleted (or was already gone). */
  acted: [act: { id: string; deleted: true }]
  /** The dialog closed; `deleted` when its page is gone, so the row's Delete is no place for focus. */
  closed: [deleted: boolean]
}>()

const dialog = ref<InstanceType<typeof DeleteConfirm>>()
const id = ref<string>()
/** The page's title as its row showed it. */
const name = ref<string>()
const shown = shallowRef<PageWithAnswers>()
const gone = ref(false)
const busy = ref(false)
const problem = ref('')
/** Set when this dialog's own Delete went through. */
let deleted = false
/** The live read of the open dialog's page. */
let reader: EffectScope | undefined
let reload: () => Promise<void> = () => Promise.resolve()

function stopReading(): void {
  reader?.stop()
  reader = undefined
  reload = () => Promise.resolve()
}
onScopeDispose(stopReading)

/**
 * Opens the step for page `pageId`, named `title` as its row showed it.
 * Only a row's Delete click or key press calls this.
 */
function open(pageId: string, title: string): void {
  stopReading()
  id.value = pageId
  name.value = title
  shown.value = undefined
  gone.value = false
  busy.value = false
  problem.value = ''
  deleted = false
  reader = effectScope(true)
  reader.run(() => {
    const live = usePage(ref(pageId))
    reload = live.reload
    watch(live.page, (p) => {
      if (p) shown.value = p
    })
    watch(live.error, (err) => {
      if (err?.code === 'not_found') gone.value = true
    })
  })
  dialog.value?.open()
}

function onClose(): void {
  stopReading()
  const pageId = id.value
  const wasGone = deleted || gone.value
  id.value = undefined
  // A page deleted elsewhere is gone from these rows too.
  if (pageId && gone.value && !deleted) emit('acted', { id: pageId, deleted: true })
  emit('closed', wasGone)
}

async function confirm(heldShown: number): Promise<void> {
  const pageId = id.value
  if (busy.value || !pageId) return
  busy.value = true
  problem.value = ''
  try {
    const out = await deletePage(pageId, heldShown)
    if (id.value !== pageId) return
    if (out.ok || out.code === 'not_found') {
      deleted = true
      emit('acted', { id: pageId, deleted: true })
      // Focus goes to the list view's heading, not back to the row.
      dialog.value?.close(false)
      return
    }
    const line = deleteFailureLine(out.code)
    // A changed count: reading the page again shows the new one.
    if (line === undefined) await reload()
    else problem.value = line
  } finally {
    busy.value = false
  }
}

defineExpose({ open })
</script>

<template>
  <DeleteConfirm
    ref="dialog"
    :page="shown"
    :name="name"
    :gone="gone"
    :busy="busy"
    :problem="problem"
    @confirm="confirm"
    @close="onClose"
  />
</template>
