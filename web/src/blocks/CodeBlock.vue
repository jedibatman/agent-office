<script setup lang="ts">
import CodeView from '../code/CodeView.vue'
import { useComments } from '../comment/context'
import type { CodeBlock } from '../pages/shapes'
import { useBlocks } from './context'

// A `code` block (add-code-blocks D8): the code view with line numbers and
// its title; still in a preview.
defineProps<{ block: CodeBlock }>()
const ctx = useBlocks()
const comments = useComments()
</script>

<template>
  <CodeView
    :code="block.source"
    :language="block.language"
    :title="block.title"
    :numbers="true"
    :interactive="ctx.interactive"
    v-bind="comments.part('source')"
  />
</template>
