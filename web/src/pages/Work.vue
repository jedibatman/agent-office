<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import type { PageWithAnswers } from '../types'
import WorkRow from './WorkRow.vue'
import { workData, workState } from './defaults'
import type { WorkItem } from './shapes'

// The work board, grouped as the it-pages kit groups it: Waiting on You
// (`waitingOn` is "you"), In Progress, and Done (stage Done, Closed, Merged
// and Closed, or Abandoned), folded and shown for `doneDays` after its last
// update. A row not done and not updated for `staleHours` is Stale. An
// unreadable `updated` counts as long ago. Newest first.
const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean }>()
defineEmits<{ stage: [s: Staged] }>()

const DONE = /^(done|closed|merged and closed|abandoned)$/i
const HOUR_MS = 60 * 60 * 1000

interface Row {
  key: string
  item: WorkItem
  updatedMs: number
  stale: boolean
}

const board = computed(() => {
  const data = workData(props.page.data)
  const now = Date.now()
  const waiting: Row[] = []
  const inProgress: Row[] = []
  const done: Row[] = []
  for (const [key, item] of Object.entries(workState(props.page.state).items)) {
    const updatedMs = Date.parse(item.updated) || 0
    const age = now - updatedMs
    if (DONE.test(item.stage.trim())) {
      if (age < data.doneDays * 24 * HOUR_MS) done.push({ key, item, updatedMs, stale: false })
      continue
    }
    const row = { key, item, updatedMs, stale: age > data.staleHours * HOUR_MS }
    if (/^you$/i.test(item.waitingOn?.trim() ?? '')) waiting.push(row)
    else inProgress.push(row)
  }
  const newest = (a: Row, b: Row) => b.updatedMs - a.updatedMs
  return {
    doneDays: data.doneDays,
    waiting: waiting.sort(newest),
    inProgress: inProgress.sort(newest),
    done: done.sort(newest),
  }
})
</script>

<template>
  <section class="work-group">
    <h2>Waiting on You ({{ board.waiting.length }})</h2>
    <p v-if="board.waiting.length === 0" class="muted">Nothing needs you right now.</p>
    <ul v-else class="work-rows">
      <WorkRow v-for="row in board.waiting" :key="row.key" :item="row.item" :stale="row.stale" :done="false" />
    </ul>
  </section>
  <section class="work-group">
    <h2>In Progress ({{ board.inProgress.length }})</h2>
    <p v-if="board.inProgress.length === 0" class="muted">Nothing in progress.</p>
    <ul v-else class="work-rows">
      <WorkRow v-for="row in board.inProgress" :key="row.key" :item="row.item" :stale="row.stale" :done="false" />
    </ul>
  </section>
  <details v-if="board.done.length > 0" class="work-group">
    <summary>Done in the Last {{ board.doneDays }} Days ({{ board.done.length }})</summary>
    <ul class="work-rows">
      <WorkRow v-for="row in board.done" :key="row.key" :item="row.item" :stale="false" :done="true" />
    </ul>
  </details>
</template>
