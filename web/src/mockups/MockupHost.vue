<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from 'vue'
import MockupViewer from './MockupViewer.vue'
import { type MockupList, useMockupPage } from './scope'

// The page's one full-size view, showing the list it was opened from
// (`useMockupList`). It is drawn beside the page, as the confirm steps are,
// so it stays open when that list, or the page, goes meanwhile.
const page = useMockupPage()
const viewer = ref<InstanceType<typeof MockupViewer>>()
const key = ref('')
const openedFrom = shallowRef<MockupList>()
/** The list it was opened from while that is drawn, else the newest under the same key. */
const list = computed(() => {
  const lists = page?.lists.get(key.value) ?? []
  return lists.find((l) => l === openedFrom.value) ?? lists.at(-1)
})

if (page) {
  page.open = async (under, from, id) => {
    key.value = under
    openedFrom.value = from
    // The view reads the list it opens on.
    await nextTick()
    await viewer.value?.open(id)
  }
  page.isOpen = () => viewer.value?.isOpen ?? false
  // Another page under the same view: this one's mock-up isn't its.
  watch(page.id, () => viewer.value?.close())
}
</script>

<template>
  <MockupViewer
    ref="viewer"
    :items="list?.items() ?? []"
    :pickable="(id) => list?.pickable(id) ?? false"
    :picked="(id) => list?.picked(id) ?? false"
    @pick="list?.pick($event)"
    @closed="list?.closed($event)"
  />
</template>
