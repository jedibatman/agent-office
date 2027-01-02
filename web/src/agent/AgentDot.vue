<script setup lang="ts">
import { computed } from 'vue'
import Tip from '../icons/Tip.vue'
import type { OwnerStatus } from '../types'
import AgentMark from './AgentMark.vue'
import { INDICATOR_NAMES, INDICATOR_WORDS, indicatorState, pageIndicator, useNow } from './indicator'

// What the owner's session is doing, never by colour alone. In the page
// header it is a mark and its words. `bare` (a list row's agent cell) draws
// the mark alone as an image named by the state, with that name as its
// tooltip; attributes such as `role="cell"` land on the tooltip's anchor,
// so the whole cell answers the pointer. A busy turn reads Idle once it
// goes stale, and an idle session not listening once nothing has reached it
// for 10 s, both woken by the shared clock, with no new event. `undelivered` and
// `closed` are the page's: see `pageIndicator`.
const props = defineProps<{
  owner: OwnerStatus
  /** How many of the page's answers the session hasn't received yet. */
  undelivered: number
  /** The page is closed; only the lists say so. */
  closed?: boolean
  bare?: boolean
}>()
const now = useNow(() => [props.owner])
const state = computed(() => pageIndicator(indicatorState(props.owner, now.value), props))
</script>

<template>
  <Tip v-if="bare" :text="INDICATOR_NAMES[state]">
    <span class="agent-dot" :class="state" role="img" :aria-label="INDICATOR_NAMES[state]"><AgentMark :state="state" /></span>
  </Tip>
  <span v-else class="agent-dot" :class="state"><AgentMark :state="state" />{{ INDICATOR_WORDS[state] }}</span>
</template>
