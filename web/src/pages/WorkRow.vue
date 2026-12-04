<script setup lang="ts">
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import { shortTime } from '../text/format'
import type { WorkItem } from './shapes'

// One row of the work board. "Waiting on you" isn't repeated: its section says so.
defineProps<{ item: WorkItem; stale: boolean; done: boolean }>()
</script>

<template>
  <li class="card work-row" :class="{ stale }">
    <div class="card-head">
      <SafeLink class="work-name" :href="item.url">{{ item.name }}</SafeLink>
      <span v-if="item.repo" class="tag">{{ item.repo }}</span>
      <span class="tag" :class="{ ok: done }">{{ item.stage }}</span>
      <span v-if="stale" class="tag stale">Stale</span>
    </div>
    <p v-if="item.pr" class="work-pr">PR <SafeLink :href="item.pr.url">{{ item.pr.name }}</SafeLink></p>
    <p v-if="item.waitingOn && !/^you$/i.test(item.waitingOn.trim())" class="muted">Waiting on {{ item.waitingOn }}</p>
    <Markdown v-if="item.next" class="work-next" :text="item.next" />
    <p class="muted">
      Updated {{ shortTime(item.updated) }}
      <SafeLink v-if="item.pageUrl" :href="item.pageUrl">Open Page</SafeLink>
    </p>
  </li>
</template>
