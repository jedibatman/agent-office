<script setup lang="ts">
import { computed } from 'vue'
import type { FieldInput } from '../pages/shapes'
import { dropInput, setInput } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { valueOf } from './context'
import { useInput } from './useInput'

// A text box, or a text area when `multiline`.
const props = defineProps<{ input: FieldInput; path: string; mark?: 'new' | 'changed' }>()
const { ctx, key, ids, message, sentValue, controlDescribedBy, aria, on } = useInput(props)

const text = computed(() => {
  const v = valueOf(ctx, props.input)
  return typeof v === 'string' ? v : ''
})

function typed(e: Event): void {
  const value = (e.target as HTMLInputElement | HTMLTextAreaElement).value
  ctx.stage(value === '' ? dropInput(ctx.staged.value, key.value) : setInput(ctx.staged.value, key.value, value))
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message" :label-for="ids.control">
    <div class="block-control">
      <textarea
        v-if="input.multiline"
        :id="ids.control"
        class="block-field"
        :value="text"
        :placeholder="input.placeholder"
        :disabled="ctx.disabled.value"
        :aria-describedby="controlDescribedBy(sentValue !== undefined)"
        v-bind="aria"
        rows="4"
        v-on="on({ input: typed })"
      ></textarea>
      <input
        v-else
        :id="ids.control"
        type="text"
        class="block-field"
        :value="text"
        :placeholder="input.placeholder"
        :disabled="ctx.disabled.value"
        :aria-describedby="controlDescribedBy(sentValue !== undefined)"
        v-bind="aria"
        v-on="on({ input: typed })"
      />
      <span v-if="sentValue !== undefined" :id="ids.sent" class="tag submitted">Submitted</span>
    </div>
  </InputFrame>
</template>
