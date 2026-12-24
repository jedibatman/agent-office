<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useComments } from '../comment/context'
import type { InputRow, RowPick, RowsInput } from '../pages/shapes'
import { clearRow, setRowChoice, setRowNote } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { cellText, rowName, valueOf } from './context'
import { useInput } from './useInput'
import { rowsAtFault } from './validate'

// A table with a pick per row (a segmented group of radios) and, with
// `note`, a note box under each row. While the input shows a message, the
// rows at fault (or every row, when none is) are marked invalid and
// described by it. An optional input's rows can each be cleared.
const props = defineProps<{ input: RowsInput; path: string; mark?: 'new' | 'changed' }>()
const comments = useComments()
const { ctx, key, ids, message, sentValue, describedBy, aria, on } = useInput(props)

const asPicks = (v: unknown): Record<string, RowPick> =>
  v !== null && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, RowPick>) : {}
const picks = computed(() => asPicks(valueOf(ctx, props.input)))
const sent = computed(() => asPicks(sentValue.value))
// Row ids are the agent's own: read only keys of the map itself (`__proto__` too).
const pickOf = (row: InputRow) => (Object.hasOwn(picks.value, row.id) ? picks.value[row.id] : undefined)
const sentOf = (row: InputRow) => (Object.hasOwn(sent.value, row.id) ? sent.value[row.id] : undefined)
const nameOf = (row: InputRow) => `${props.input.label}: ${rowName(row.cells)}`
const invalidRows = computed(() => {
  if (!message.value) return new Set<string>()
  const atFault = rowsAtFault(props.input, valueOf(ctx, props.input))
  return atFault.size > 0 ? atFault : new Set(props.input.rows.map((r) => r.id))
})
const rowAria = (row: InputRow) => ({
  'aria-required': aria.value['aria-required'],
  'aria-invalid': invalidRows.value.has(row.id) ? ('true' as const) : ('false' as const),
  'aria-describedby': invalidRows.value.has(row.id) ? ids.value.message : undefined,
})
const clearable = (row: InputRow) => ctx.interactive && !ctx.disabled.value && props.input.optional && pickOf(row) !== undefined
const table = ref<HTMLTableElement>()

function choose(row: InputRow, choice: string): void {
  ctx.stage(setRowChoice(ctx.staged.value, key.value, row.id, choice))
}
function typeNote(row: InputRow, e: Event): void {
  ctx.stage(setRowNote(ctx.staged.value, key.value, row.id, (e.target as HTMLInputElement).value))
}
/** Takes the row's pick and note away, then focuses its first choice. */
async function clear(row: InputRow, r: number): Promise<void> {
  ctx.stage(clearRow(ctx.staged.value, key.value, row.id))
  await nextTick()
  table.value?.tBodies[r]?.querySelector<HTMLElement>('input[type="radio"]')?.focus()
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message">
    <div role="group" class="block-rows" :aria-labelledby="ids.label" :aria-describedby="describedBy()">
      <table ref="table" class="block-table rows-table">
        <thead>
          <tr>
            <th v-for="(column, c) in input.columns" :key="c" scope="col" v-bind="comments.part('cells')">{{ column }}</th>
            <th scope="col" data-ao-ui>Pick</th>
          </tr>
        </thead>
        <!-- A body per row, so a row and its note stripe together. -->
        <tbody v-for="(row, r) in input.rows" :key="row.id" :class="{ 'row-invalid': invalidRows.has(row.id) }">
          <tr class="rows-row">
            <td
              v-for="(cell, c) in row.cells"
              :key="c"
              :class="{ num: typeof cell === 'number' }"
              v-bind="comments.part('cells')"
            >{{ cellText(cell) }}</td>
            <td class="row-pick" data-ao-ui>
              <div class="row-pick-line">
                <div role="radiogroup" class="choices inline" :aria-label="nameOf(row)" v-bind="rowAria(row)">
                  <template v-for="(choice, i) in input.choices" :key="i">
                    <label class="choice" :class="{ picked: pickOf(row)?.choice === choice }">
                      <input
                        type="radio"
                        :name="ctx.id(path, `row-${r}`)"
                        :checked="pickOf(row)?.choice === choice"
                        :disabled="ctx.disabled.value"
                        :aria-describedby="sentOf(row)?.choice === choice ? ctx.id(path, `row-${r}-sent`) : undefined"
                        v-on="on({ change: () => choose(row, choice) })"
                      />
                      {{ choice }}
                    </label>
                    <span v-if="sentOf(row)?.choice === choice" :id="ctx.id(path, `row-${r}-sent`)" class="tag submitted">Submitted</span>
                  </template>
                </div>
                <button
                  v-if="clearable(row)"
                  type="button"
                  class="block-clear"
                  :aria-label="`Clear ${nameOf(row)}`"
                  @click="clear(row, r)"
                >
                  Clear
                </button>
              </div>
            </td>
          </tr>
          <tr v-if="input.note" class="rows-note" data-ao-ui>
            <td :colspan="input.columns.length + 1">
              <input
                type="text"
                :aria-label="`Note on ${nameOf(row)}`"
                placeholder="Note (optional)"
                :value="pickOf(row)?.note ?? ''"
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
