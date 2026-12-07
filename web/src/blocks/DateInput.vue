<script setup lang="ts">
import { computed } from 'vue'
import type { DateInput } from '../pages/shapes'
import { clearInput, dropInput, setInput } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { valueOf } from './context'
import { useInput } from './useInput'

// The browser's date box, from `min` to `max`.
const props = defineProps<{ input: DateInput; path: string; mark?: 'new' | 'changed' }>()
const { ctx, key, ids, message, sentValue, controlDescribedBy, aria, on } = useInput(props)

const date = computed(() => {
  const v = valueOf(ctx, props.input)
  return typeof v === 'string' ? v : ''
})

function picked(e: Event): void {
  const value = (e.target as HTMLInputElement).value
  const s = ctx.staged.value
  // Emptied: blank, and a default doesn't come back.
  if (value === '') ctx.stage(props.input.default === undefined ? dropInput(s, key.value) : clearInput(s, key.value))
  else ctx.stage(setInput(s, key.value, value))
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message" :label-for="ids.control">
    <div class="block-control">
      <input
        :id="ids.control"
        type="date"
        class="date-box"
        :value="date"
        :min="input.min"
        :max="input.max"
        :disabled="ctx.disabled.value"
        :aria-describedby="controlDescribedBy(sentValue !== undefined)"
        v-bind="aria"
        v-on="on({ input: picked })"
      />
      <span v-if="sentValue !== undefined" :id="ids.sent" class="tag submitted">Submitted</span>
    </div>
  </InputFrame>
</template>
