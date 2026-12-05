<script setup lang="ts">
import { ref, shallowRef, toRef, watch } from 'vue'
import { usePage } from '../live'
import DeleteConfirm from '../pages/DeleteConfirm.vue'
import { deleteFailureLine, deletePage } from '../pages/deletePage'
import type { PageWithAnswers } from '../types'

// The page header's confirm step, opened from a list row. The page is read
// live, so its counts follow while the step is open; the last read stays
// shown if the page goes meanwhile, so the step never closes by itself.
const props = defineProps<{ id: string }>()
const emit = defineEmits<{
  close: []
  /** The page is deleted (or was already gone). */
  acted: [act: { id: string; deleted: true }]
}>()

const { page, reload, error } = usePage(toRef(() => props.id))
const shown = shallowRef<PageWithAnswers>()
watch(page, (p) => {
  if (p) shown.value = p
})
const busy = ref(false)
const problem = ref('')

// Gone before its first read: there is nothing to confirm.
watch(error, (err) => {
  if (err?.code === 'not_found' && !shown.value) {
    emit('acted', { id: props.id, deleted: true })
    emit('close')
  }
})

async function confirm(heldShown: number): Promise<void> {
  if (busy.value) return
  const id = props.id
  busy.value = true
  problem.value = ''
  try {
    const out = await deletePage(id, heldShown)
    if (out.ok || out.code === 'not_found') {
      emit('acted', { id, deleted: true })
      emit('close')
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
</script>

<template>
  <DeleteConfirm v-if="shown" :page="shown" :busy="busy" :problem="problem" @confirm="confirm" @cancel="emit('close')" />
  <p v-else class="muted">Loading…</p>
</template>
