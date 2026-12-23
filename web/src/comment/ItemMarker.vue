<script setup lang="ts">
import { computed } from 'vue'
import { chipQuote } from '../answer/threads'
import Icon from '../icons/Icon.vue'
import type { ItemMark } from './layer'
import { stateWord } from './threads'

// The one marker of an item whose comments have no highlight: those on the
// whole item, and Outdated ones (add-comments-everywhere D5, D18). It shows
// the state as a highlight's marker does, unseen before awaiting, but its idle
// speech bubble always, since no highlight says it is there; from two
// comments up, their number; and a dashed `muted` edge when all of them are
// Outdated. It is named with the item, the number and the states. The comment
// layer places it and hears its presses.

const props = defineProps<{
  of: ItemMark
  mark: 'awaiting' | 'unseen' | 'idle'
  /** Inside the layer; undefined while the item isn't drawn, as in a folded group. */
  at: { x: number; y: number } | undefined
}>()

const count = computed(() => props.of.threads.length)
const name = computed(() =>
  [
    `Comment: ${chipQuote(props.of.name)}`,
    ...(count.value > 1 ? [`${count.value} comments`] : []),
    ...new Set(props.of.threads.map((t) => stateWord(t.state))),
    ...(props.of.outdated ? ['Outdated'] : []),
    ...(props.mark === 'unseen' ? ['new reply'] : []),
  ].join(', '),
)
</script>

<template>
  <button
    type="button"
    class="item-marker"
    :class="{ outdated: of.outdated, counted: count > 1 }"
    :data-item="of.key"
    :data-threads="of.threads.map((t) => t.id).join(' ')"
    :data-mark="mark"
    :aria-label="name"
    :hidden="!at"
    :style="at ? { left: `${at.x}px`, top: `${at.y}px` } : undefined"
  >
    <span v-if="mark === 'unseen'" class="comment-dot"></span>
    <Icon v-else :name="mark === 'awaiting' ? 'awaiting-reply' : 'comment-idle'" />
    <span v-if="count > 1" class="item-marker-count">{{ count > 9 ? '9+' : count }}</span>
  </button>
</template>
