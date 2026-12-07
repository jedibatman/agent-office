<script setup lang="ts">
import type { TableBlock } from '../pages/shapes'
import { cellText } from './context'

// Cells are plain text; numbers are formatted and right-aligned.
defineProps<{ block: TableBlock }>()
</script>

<template>
  <div class="block-table-wrap">
    <table class="block-table">
      <caption v-if="block.caption">{{ block.caption }}</caption>
      <thead>
        <tr>
          <th v-for="(column, c) in block.columns" :key="c" scope="col">{{ column }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, r) in block.rows" :key="r">
          <td v-for="(cell, c) in row" :key="c" :class="{ num: typeof cell === 'number' }">{{ cellText(cell) }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
