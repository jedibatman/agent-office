<script setup lang="ts">
import { computed } from 'vue'
import type { InputRow, RowPick, RowsInput } from '../pages/shapes'
import { setRowChoice, setRowNote } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { cellText, rowName, valueOf } from './context'
import { useInput } from './useInput'

// A table with a pick per row (a segmented group of radios) and, with
// `note`, a note box under each row.
const props = defineProps<{ input: RowsInput; path: string; mark?: 'new' | 'changed' }>()
const { ctx, key, ids, message, sentValue, describedBy, aria, on } = useInput(props)

const asPicks = (v: unknown): Record<string, RowPick> =>
  v !== null && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, RowPick>) : {}
const picks = computed(() => asPicks(valueOf(ctx, props.input)))
const sent = computed(() => asPicks(sentValue.value))
const nameOf = (row: InputRow) => `${props.input.label}: ${rowName(row.cells)}`

function choose(row: InputRow, choice: string): void {
  ctx.stage(setRowChoice(ctx.staged.value, key.value, row.id, choice))
}
function typeNote(row: InputRow, e: Event): void {
  ctx.stage(setRowNote(ctx.staged.value, key.value, row.id, (e.target as HTMLInputElement).value))
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message">
    <div role="group" class="block-rows" :aria-labelledby="ids.label" :aria-describedby="describedBy()">
      <table class="block-table rows-table">
        <thead>
          <tr>
            <th v-for="(column, c) in input.columns" :key="c" scope="col">{{ column }}</th>
            <th scope="col">Pick</th>
          </tr>
        </thead>
        <!-- A body per row, so a row and its note stripe together. -->
        <tbody v-for="(row, r) in input.rows" :key="row.id">
          <tr class="rows-row">
            <td v-for="(cell, c) in row.cells" :key="c" :class="{ num: typeof cell === 'number' }">{{ cellText(cell) }}</td>
            <td class="row-pick">
              <div role="radiogroup" class="choices inline" :aria-label="nameOf(row)" v-bind="aria">
                <template v-for="(choice, i) in input.choices" :key="i">
                  <label class="choice" :class="{ picked: picks[row.id]?.choice === choice }">
                    <input
                      type="radio"
                      :name="ctx.id(path, `row-${r}`)"
                      :checked="picks[row.id]?.choice === choice"
                      :disabled="ctx.disabled.value"
                      :aria-describedby="sent[row.id]?.choice === choice ? ctx.id(path, `row-${r}-sent`) : undefined"
                      v-on="on({ change: () => choose(row, choice) })"
                    />
                    {{ choice }}
                  </label>
                  <span v-if="sent[row.id]?.choice === choice" :id="ctx.id(path, `row-${r}-sent`)" class="tag submitted">Submitted</span>
                </template>
              </div>
            </td>
          </tr>
          <tr v-if="input.note" class="rows-note">
            <td :colspan="input.columns.length + 1">
              <input
                type="text"
                :aria-label="`Note on ${nameOf(row)}`"
                placeholder="Note (optional)"
                :value="picks[row.id]?.note ?? ''"
                :disabled="ctx.disabled.value"
                v-on="on({ input: (e: Event) => typeNote(row, e) })"
              />
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </InputFrame>
</template>
