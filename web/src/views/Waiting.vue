<script setup lang="ts">
import { ref } from 'vue'
import HeldList, { type HeldSection } from '../list/HeldList.vue'
import LayoutSwitch from '../list/LayoutSwitch.vue'
import ListSkeleton from '../list/ListSkeleton.vue'
import TileSkeleton from '../list/TileSkeleton.vue'
import { layout } from '../list/layout'
import { DEFAULT_QUERY } from '../list/model'
import { useListing } from '../live'

const { listing } = useListing()
// Oldest first, as the service lists them (pinned pages first, as everywhere).
const SECTIONS: HeldSection[] = [
  { key: 'waiting', heading: 'Waiting on You', icon: 'waitingOnYou', query: { ...DEFAULT_QUERY, show: 'waiting', sort: 'oldest' } },
]
const heading = ref<HTMLElement>()
</script>

<template>
  <h1 ref="heading" class="sr-only" tabindex="-1">Waiting on You</h1>
  <!-- A slim toolbar of its own: only the Layout switch, at the right end. -->
  <div class="list-toolbar list-toolbar-slim">
    <LayoutSwitch />
  </div>
  <TileSkeleton v-if="!listing && layout === 'cards'" />
  <ListSkeleton v-else-if="!listing" />
  <HeldList v-else :listing="listing" :sections="SECTIONS" :layout="layout" :hold-on-pointer="layout === 'list'" @focus-heading="heading?.focus()">
    <template #empty>
      <p class="muted">Nothing is waiting on you.</p>
    </template>
  </HeldList>
</template>
