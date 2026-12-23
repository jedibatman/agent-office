<script setup lang="ts">
import { useComments } from '../comment/context'
import { blockItem } from '../comment/items'
import MarkTag from '../pages/MarkTag.vue'
import type { Block } from '../pages/shapes'
import CalloutBlock from './CalloutBlock.vue'
import CodeBlock from './CodeBlock.vue'
import ChoiceInput from './ChoiceInput.vue'
import DateInput from './DateInput.vue'
import DiffBlock from './DiffBlock.vue'
import FieldInput from './FieldInput.vue'
import GroupBlock from './GroupBlock.vue'
import ImageBlock from './ImageBlock.vue'
import MultiInput from './MultiInput.vue'
import NumberInput from './NumberInput.vue'
import RowsInput from './RowsInput.vue'
import TableBlock from './TableBlock.vue'
import TextBlock from './TextBlock.vue'
import ToggleInput from './ToggleInput.vue'
import { useBlocks } from './context'
import { blockKey, isContentBlock } from './items'
import { showIfHolds } from './showIf'

// The blocks of one group (or the page), in order, each shown while its
// condition holds. `path` is the group's position (empty at the top); a
// block's own is its index after it, and names its element ids.
const props = defineProps<{ blocks: Block[]; path: string; parentKey: string; depth: number }>()
const ctx = useBlocks()
const comments = useComments()

const pathOf = (index: number) => (props.path === '' ? `${index}` : `${props.path}-${index}`)
/** Marks a block's element as its item (add-comments-everywhere D11). */
const itemMark = (block: Block, index: number) => comments.item(blockItem(block, pathOf(index).split('-').map(Number)))
const shown = (block: Block) =>
  !block.showIf || showIfHolds(block.showIf, ctx.work.value.values, ctx.work.value.other, ctx.visible.value)
const markOf = (block: Block, index: number) => ctx.marks.value[blockKey(block, props.parentKey, index)]
</script>

<template>
  <template v-for="(block, i) in blocks" :key="blockKey(block, parentKey, i)">
    <div v-if="shown(block)" :id="ctx.id(pathOf(i))" class="block" :data-type="block.type" v-bind="itemMark(block, i)">
      <GroupBlock
        v-if="block.type === 'group'"
        :block="block"
        :path="pathOf(i)"
        :item-key="blockKey(block, parentKey, i)"
        :depth="depth"
        :mark="markOf(block, i)"
      />
      <template v-else-if="isContentBlock(block)">
        <MarkTag :mark="markOf(block, i)" />
        <TextBlock v-if="block.type === 'text'" :block="block" />
        <CalloutBlock v-else-if="block.type === 'callout'" :block="block" />
        <TableBlock v-else-if="block.type === 'table'" :block="block" />
        <CodeBlock v-else-if="block.type === 'code'" :block="block" />
        <DiffBlock v-else-if="block.type === 'diff'" :block="block" />
        <ImageBlock v-else :block="block" :item-key="blockKey(block, parentKey, i)" />
      </template>
      <ChoiceInput v-else-if="block.type === 'choice'" :input="block" :path="pathOf(i)" :mark="markOf(block, i)" />
      <MultiInput v-else-if="block.type === 'multi'" :input="block" :path="pathOf(i)" :mark="markOf(block, i)" />
      <FieldInput v-else-if="block.type === 'field'" :input="block" :path="pathOf(i)" :mark="markOf(block, i)" />
      <NumberInput v-else-if="block.type === 'number'" :input="block" :path="pathOf(i)" :mark="markOf(block, i)" />
      <DateInput v-else-if="block.type === 'date'" :input="block" :path="pathOf(i)" :mark="markOf(block, i)" />
      <ToggleInput v-else-if="block.type === 'toggle'" :input="block" :path="pathOf(i)" :mark="markOf(block, i)" />
      <RowsInput v-else-if="block.type === 'rows'" :input="block" :path="pathOf(i)" :mark="markOf(block, i)" />
    </div>
  </template>
</template>
