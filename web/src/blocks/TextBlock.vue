<script setup lang="ts">
import { useComments } from '../comment/context'
import type { TextBlock } from '../pages/shapes'
import { Markdown } from '../text/Markdown'

defineProps<{ block: TextBlock }>()
const comments = useComments()
</script>

<template>
  <Markdown class="block-text" :text="block.body" v-bind="comments.part('body')" />
</template>
