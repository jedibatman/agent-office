<script setup lang="ts">
import DiffView from '../code/DiffView.vue'
import type { DiffBlock } from '../pages/shapes'
import { useBlocks } from './context'

// A `diff` block (add-code-blocks D8): the diff view, file by file; still in a preview.
defineProps<{ block: DiffBlock }>()
const ctx = useBlocks()
</script>

<template>
  <DiffView :patch="block.patch" :title="block.title" :interactive="ctx.interactive" />
</template>
