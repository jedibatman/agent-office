<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import ClearClosed, { type ClearResult } from '../list/ClearClosed.vue'
import HeldList, { type HeldSection } from '../list/HeldList.vue'
import ListToolbar from '../list/ListToolbar.vue'
import { parseQuery, toQuery } from '../list/model'
import { useListing } from '../live'

const route = useRoute()
const router = useRouter()
const { listing } = useListing()
const query = computed(() => parseQuery(route.query))

// Waiting on You above All Pages, both under the same search and sort.
// Waiting pages are never closed, so the Closed filter leaves it empty.
const sections = computed<HeldSection[]>(() => [
  {
    key: 'waiting',
    heading: 'Waiting on You',
    icon: 'waitingOnYou',
    query: query.value.show === 'closed' ? null : { ...query.value, show: 'waiting' },
    hideWhenEmpty: true,
  },
  { key: 'all', heading: 'All Pages', icon: 'allPages', query: query.value },
])

const canClear = computed(() => listing.value?.pages.some((p) => p.closed && p.pinned_ms === null) ?? false)
const clearing = ref(false)
const clearResult = ref<ClearResult>()
const resultLine = ref<HTMLElement>()
const toolbar = ref<InstanceType<typeof ListToolbar>>()

function openClear(): void {
  clearResult.value = undefined
  clearing.value = true
}

/** The clear is done: say what happened, and focus it unless you moved on meanwhile. */
async function cleared(result: ClearResult): Promise<void> {
  clearing.value = false
  clearResult.value = result
  if (!result.focusResult) return
  await nextTick()
  resultLine.value?.focus()
}

function clearSearch(): void {
  void router.replace({ query: toQuery({ ...query.value, q: '' }) })
  toolbar.value?.focusSearch()
}
</script>

<template>
  <h1 class="sr-only">Pages</h1>
  <p v-if="!listing" class="muted">Loading…</p>
  <template v-else>
    <ListToolbar ref="toolbar" :query="query" :can-clear="canClear" @clear="openClear" />
    <ClearClosed v-if="clearing" :listing="listing" @done="cleared" @cancel="clearing = false" />
    <div v-if="clearResult" ref="resultLine" class="banner clear-result" role="status" tabindex="-1">
      <p>Deleted {{ clearResult.deleted }} {{ clearResult.deleted === 1 ? 'page' : 'pages' }}.</p>
      <p v-for="r in clearResult.refused" :key="r.id">{{ r.title }}: not deleted ({{ r.reason }})</p>
    </div>
    <HeldList :listing="listing" :sections="sections">
      <template #empty>
        <p v-if="listing.pages.length === 0" class="muted">No pages yet.</p>
        <p v-else class="muted">
          No pages match.
          <button v-if="query.q !== ''" type="button" @click="clearSearch">Clear Search</button>
        </p>
      </template>
    </HeldList>
  </template>
</template>
