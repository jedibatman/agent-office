<script setup lang="ts">
import { computed } from 'vue'
import { tableOf } from './layout'
import type { ChartSpec, Series } from './spec'

// A chart's points as a table (add-report-charts D5): one row per x position
// (category for bar), one column per series, every point, never thinned.
// It is the keyboard and screen reader route to the data, so it is built
// only while it is open.
const props = defineProps<{ spec: ChartSpec; series: Series[] }>()

const table = computed(() => tableOf(props.spec, props.series))
</script>

<template>
  <table class="ao-chart-table">
    <caption>{{ table.caption }}</caption>
    <thead>
      <tr>
        <th v-for="(name, j) in table.head" :key="j" scope="col">{{ name }}</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="(row, i) in table.rows" :key="i">
        <th scope="row">{{ row[0] }}</th>
        <td v-for="j in row.length - 1" :key="j">{{ row[j] }}</td>
      </tr>
    </tbody>
  </table>
</template>
