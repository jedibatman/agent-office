<script setup lang="ts">
import { computed } from 'vue'
import type { ToggleInput } from '../pages/shapes'
import { clearInput, dropInput, setInput } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { valueOf } from './context'
import { useInput } from './useInput'

// A checkbox drawn as a switch. With no value yet it is unset (the
// checkbox's `indeterminate`), never No unseen; the word beside it says
// which, and is hidden from assistive technology, which reads the state.
const props = defineProps<{ input: ToggleInput; path: string; mark?: 'new' | 'changed' }>()
const { ctx, key, ids, message, sentValue, controlDescribedBy, aria, on } = useInput(props)

const value = computed(() => {
  const v = valueOf(ctx, props.input)
  return typeof v === 'boolean' ? v : undefined
})
const word = computed(() => (value.value === undefined ? 'Not set' : value.value ? 'Yes' : 'No'))

/** An optional toggle that is set can go back to unset; one with a default stays unset (`null`). */
const clearable = computed(() => ctx.interactive && !ctx.disabled.value && props.input.optional && value.value !== undefined)
function clear(): void {
  const s = ctx.staged.value
  ctx.stage(props.input.default === undefined ? dropInput(s, key.value) : clearInput(s, key.value))
}

function flipped(e: Event): void {
  ctx.stage(setInput(ctx.staged.value, key.value, (e.target as HTMLInputElement).checked))
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message" :label-for="ids.control" :clearable="clearable" @clear="clear">
    <div class="block-control">
      <input
        :id="ids.control"
        type="checkbox"
        class="switch"
        :checked="value === true"
        :indeterminate="value === undefined"
        :disabled="ctx.disabled.value"
        :aria-describedby="controlDescribedBy(sentValue !== undefined)"
        v-bind="aria"
        v-on="on({ change: flipped })"
      />
      <span class="toggle-word" aria-hidden="true">{{ word }}</span>
      <span v-if="sentValue !== undefined" :id="ids.sent" class="tag submitted">Submitted</span>
    </div>
  </InputFrame>
</template>
