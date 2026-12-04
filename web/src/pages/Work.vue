<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import { shortTime } from '../text/format'
import type { PageWithAnswers } from '../types'
import { workData, workState } from './defaults'
import type { WorkItem } from './shapes'

// The work board: Waiting on You (`waitingOn` is "you"), In Progress, and
// Done (a done stage, shown for `doneDays` after its last update). A row not
// done and not updated for `staleHours` is tagged Stale. Newest first.
const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean }>()
defineEmits<{ stage: [s: Staged] }>()

const DONE = /^(done|closed|merged|completed?)$/i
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
    const updatedMs = Date.parse(item.updated)
    const age = Number.isNaN(updatedMs) ? 0 : now - updatedMs
    if (DONE.test(item.stage.trim())) {
      if (age <= data.doneDays * 24 * HOUR_MS) done.push({ key, item, updatedMs, stale: false })
      continue
    }
    const row = { key, item, updatedMs, stale: age > data.staleHours * HOUR_MS }
    if (item.waitingOn?.trim().toLowerCase() === 'you') waiting.push(row)
    else inProgress.push(row)
  }
  const newest = (a: Row, b: Row) => (b.updatedMs || 0) - (a.updatedMs || 0)
  return [
    { title: 'Waiting on You', rows: waiting.sort(newest) },
    { title: 'In Progress', rows: inProgress.sort(newest) },
    { title: 'Done', rows: done.sort(newest) },
  ]
})
</script>

<template>
  <section v-for="group in board" :key="group.title" class="work-group">
    <h2>{{ group.title }}</h2>
    <p v-if="group.rows.length === 0" class="muted">None.</p>
    <ul v-else class="work-rows">
      <li v-for="row in group.rows" :key="row.key" class="card work-row" :class="{ stale: row.stale }">
        <div class="card-head">
          <SafeLink class="work-name" :href="row.item.url">{{ row.item.name }}</SafeLink>
          <span v-if="row.item.repo" class="tag">{{ row.item.repo }}</span>
          <span class="tag">{{ row.item.stage }}</span>
          <span v-if="row.stale" class="tag stale">Stale</span>
        </div>
        <p v-if="row.item.pr" class="work-pr">PR <SafeLink :href="row.item.pr.url">{{ row.item.pr.name }}</SafeLink></p>
        <p v-if="row.item.waitingOn" class="muted">Waiting on {{ row.item.waitingOn }}</p>
        <Markdown v-if="row.item.next" class="work-next" :text="row.item.next" />
        <p class="muted">
          Updated {{ shortTime(row.item.updated) }}
          <SafeLink v-if="row.item.pageUrl" :href="row.item.pageUrl">Open Page</SafeLink>
        </p>
      </li>
    </ul>
  </section>
</template>
