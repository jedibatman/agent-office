<script setup lang="ts">
import { useComments } from '../comment/context'
import type { TableBlock } from '../pages/shapes'
import { cellText } from './context'

// Cells are plain text; numbers are formatted and right-aligned.
defineProps<{ block: TableBlock }>()
const comments = useComments()
</script>

<template>
  <div class="block-table-wrap">
    <table class="block-table">
      <caption v-if="block.caption" v-bind="comments.part('caption')">{{ block.caption }}</caption>
      <thead>
        <tr>
          <th v-for="(column, c) in block.columns" :key="c" scope="col" v-bind="comments.part('cells')">{{ column }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, r) in block.rows" :key="r">
          <td v-for="(cell, c) in row" :key="c" :class="{ num: typeof cell === 'number' }" v-bind="comments.part('cells')">{{ cellText(cell) }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
