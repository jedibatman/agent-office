<script setup lang="ts">
import { computed } from 'vue'
import Icon from '../icons/Icon.vue'
import MarkTag from '../pages/MarkTag.vue'
import type { GroupBlock } from '../pages/shapes'
import BlockList from './BlockList.vue'
import { useBlocks } from './context'
import { isAnswered } from './validate'
import { blockInputs } from './values'

// A titled box around its blocks. A folded one is a disclosure, closed at
// first, whose header says how many shown required inputs inside are
// still unanswered.
const props = defineProps<{ block: GroupBlock; path: string; itemKey: string; depth: number; mark?: 'new' | 'changed' }>()
const ctx = useBlocks()

const open = computed(() => ctx.isOpen(props.itemKey, props.block.folded))
const heading = computed(() => `h${Math.min(3 + props.depth, 6)}`)
const unanswered = computed(() => {
  const { values, other } = ctx.work.value
  return blockInputs(props.block.blocks).filter(
    (input) =>
      !input.optional &&
      ctx.visible.value.has(input.id) &&
      !Object.hasOwn(other, input.id) &&
      !isAnswered(input, Object.hasOwn(values, input.id) ? values[input.id] : undefined),
  ).length
})
</script>

<template>
  <section class="block-group">
    <div class="block-group-head">
      <component :is="heading" class="block-group-title">
        <button
          v-if="block.folded"
          type="button"
          class="group-toggle"
          :class="{ open }"
          :aria-expanded="open ? 'true' : 'false'"
          :aria-controls="ctx.id(path, 'body')"
          :aria-describedby="unanswered > 0 ? ctx.id(path, 'count') : undefined"
          :disabled="!ctx.interactive || undefined"
          v-on="ctx.interactive ? { click: () => ctx.toggle(itemKey, block.folded) } : {}"
        >
          <Icon name="expand" />
          {{ block.title }}
        </button>
        <template v-else>{{ block.title }}</template>
      </component>
      <span v-if="block.folded && unanswered > 0" :id="ctx.id(path, 'count')" class="group-count">{{ unanswered }} unanswered</span>
      <MarkTag :mark="mark" />
    </div>
    <div :id="ctx.id(path, 'body')" class="block-group-body" :hidden="!open">
      <BlockList :blocks="block.blocks" :path="path" :parent-key="itemKey" :depth="depth + 1" />
    </div>
  </section>
</template>
