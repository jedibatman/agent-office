<script setup lang="ts">
import { computed } from 'vue'
import Tip from '../icons/Tip.vue'
import type { OwnerStatus } from '../types'
import { INDICATOR_NAMES, INDICATOR_WORDS, indicatorState, useNow } from './indicator'

// What the owner's session is doing, never by colour alone. In the page
// header it is a dot and its word. `bare` (a list row's agent cell) draws
// the dot alone as an image named by the state, with that name as its
// tooltip; attributes such as `role="cell"` land on the tooltip's anchor,
// so the whole cell answers the pointer. A busy turn reads Idle once it
// goes stale, woken by the shared clock, with no new event.
const props = defineProps<{ owner: OwnerStatus; bare?: boolean }>()
const now = useNow(() => [props.owner])
const state = computed(() => indicatorState(props.owner, now.value))
</script>

<template>
  <Tip v-if="bare" :text="INDICATOR_NAMES[state]">
    <span class="agent-dot" :class="state" role="img" :aria-label="INDICATOR_NAMES[state]"><span class="dot"></span></span>
  </Tip>
  <span v-else class="agent-dot" :class="state"><span class="dot" aria-hidden="true"></span>{{ INDICATOR_WORDS[state] }}</span>
</template>
