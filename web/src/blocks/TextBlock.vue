<script setup lang="ts">
import type { TextBlock } from '../pages/shapes'
import { Markdown } from '../text/Markdown'

defineProps<{ block: TextBlock }>()
</script>

<template>
  <Markdown class="block-text" :text="block.body" />
</template>
