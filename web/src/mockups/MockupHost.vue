<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import MockupViewer from './MockupViewer.vue'
import { useMockupPage } from './scope'

// The page's one full-size view, showing the list it was opened from
// (`useMockupList`). It is drawn beside the page, as the confirm steps are,
// so it stays open when that list, or the page, goes meanwhile.
const page = useMockupPage()
const viewer = ref<InstanceType<typeof MockupViewer>>()
const key = ref('')
const list = computed(() => page?.lists.get(key.value))

if (page) {
  page.open = async (from, id) => {
    key.value = from
    // The view reads the list it opens on.
    await nextTick()
    await viewer.value?.open(id)
  }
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
