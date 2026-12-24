<script setup lang="ts">
import Icon from '../icons/Icon.vue'
import type { Indicator } from './indicator'

// An agent state's mark (add-listening-display D8): the dot, or the unplugged
// icon when nothing listens for an idle session, with a warning over its
// corner when an answer is stuck because of that. The warning takes no room,
// so the icon sits at the same point with and without it. It says nothing by
// itself: the words beside it, or the name of the image it is in, do. It
// sits in an `agent-dot`, whose state class colours the dot.
defineProps<{ state: Indicator }>()
</script>

<template>
  <span v-if="state === 'not-listening' || state === 'undelivered'" class="plug" aria-hidden="true">
    <Icon name="not-listening" />
    <Icon v-if="state === 'undelivered'" name="undelivered" :size="12" />
  </span>
  <span v-else class="dot" aria-hidden="true"></span>
</template>
