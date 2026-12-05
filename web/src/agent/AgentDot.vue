<script setup lang="ts">
import { computed } from 'vue'
import type { OwnerStatus } from '../types'
import { INDICATOR_WORDS, indicatorState, useNow } from './indicator'

// What the owner's session is doing: a dot and its word, never the colour
// alone. A busy turn reads Idle once it goes stale, woken by the shared
// clock, with no new event.
const props = defineProps<{ owner: OwnerStatus }>()
const now = useNow(() => [props.owner])
const state = computed(() => indicatorState(props.owner, now.value))
</script>

<template>
  <span class="agent-dot" :class="state"><span class="dot" aria-hidden="true"></span>{{ INDICATOR_WORDS[state] }}</span>
</template>
