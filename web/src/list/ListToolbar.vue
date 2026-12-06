<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import Icon from '../icons/Icon.vue'
import LayoutSwitch from './LayoutSwitch.vue'
import { type ListQuery, type Show, type Sort, toQuery } from './model'

// Search, filter and sort for the page list, kept in the URL: typing
// replaces the current entry, a filter or sort pushes one, so Back
// restores them. Clear Closed Pages opens its confirm step. The Layout
// switch sits at the right end.
const props = defineProps<{ query: ListQuery; canClear: boolean }>()
const emit = defineEmits<{ clear: [] }>()
const router = useRouter()

const search = ref<HTMLInputElement>()
const text = ref(props.query.q)
/** Searches typed here whose navigation hasn't settled: the URL lags them. */
let typing = 0
watch(
  () => props.query.q,
  (q) => {
    // Back, forward or Clear Search changed it.
    if (typing === 0) text.value = q
  },
)

function onInput(e: Event): void {
  text.value = (e.target as HTMLInputElement).value
  typing += 1
  void router.replace({ query: toQuery({ ...props.query, q: text.value }) }).finally(() => {
    typing -= 1
  })
}

function onShow(e: Event): void {
  void router.push({ query: toQuery({ ...props.query, q: text.value, show: (e.target as HTMLSelectElement).value as Show }) })
}

function onSort(e: Event): void {
  void router.push({ query: toQuery({ ...props.query, q: text.value, sort: (e.target as HTMLSelectElement).value as Sort }) })
}

defineExpose({
  /** Puts focus in the search box (from a click elsewhere). */
  focusSearch: () => search.value?.focus(),
})
</script>

<template>
  <div class="list-toolbar">
    <span class="tool tool-search">
      <Icon name="find" />
      <input
        ref="search"
        class="list-search"
        type="search"
        aria-label="Search pages"
        placeholder="Search pages"
        :value="text"
        @input="onInput"
      />
    </span>
    <span class="tool">
      <Icon name="filter" />
      <select aria-label="Filter" :value="query.show" @change="onShow">
        <option value="all">All</option>
        <option value="waiting">Waiting</option>
        <option value="open">Open</option>
        <option value="closed">Closed</option>
      </select>
      <Icon name="dropdown" class="tool-caret" />
    </span>
    <span class="tool">
      <Icon name="sort" />
      <select aria-label="Sort" :value="query.sort" @change="onSort">
        <option value="changed">Recently Changed</option>
        <option value="newest">Newest</option>
        <option value="oldest">Oldest</option>
        <option value="title">A to Z</option>
      </select>
      <Icon name="dropdown" class="tool-caret" />
    </span>
    <button type="button" :disabled="!canClear" @click="emit('clear')"><Icon name="clearClosed" />Clear Closed Pages</button>
    <LayoutSwitch />
  </div>
</template>
