<script setup lang="ts">
import CodeView from '../code/CodeView.vue'
import type { CodeBlock } from '../pages/shapes'
import { useBlocks } from './context'

// A `code` block (add-code-blocks D8): the code view with line numbers and
// its title; still in a preview.
defineProps<{ block: CodeBlock }>()
const ctx = useBlocks()
</script>

<template>
  <CodeView :code="block.source" :language="block.language" :title="block.title" :numbers="true" :interactive="ctx.interactive" />
</template>
