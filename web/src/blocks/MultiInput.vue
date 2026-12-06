<script setup lang="ts">
import { computed } from 'vue'
import OptionCard from '../pages/OptionCard.vue'
import type { MultiInput } from '../pages/shapes'
import { setMulti } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { valueOf } from './context'
import { useInput } from './useInput'

// Several picks from option cards, each with a checkbox; a line says how many when limited.
const props = defineProps<{ input: MultiInput; path: string; mark?: 'new' | 'changed' }>()
const { ctx, key, ids, message, sentValue, describedBy, aria } = useInput(props)

const picked = computed(() => {
  const v = valueOf(ctx, props.input)
  return Array.isArray(v) ? v : []
})
const sent = computed(() => (Array.isArray(sentValue.value) ? sentValue.value : []))
/** How many to pick, when `min` or `max` limits it. */
const hint = computed(() => {
  const { min, max } = props.input
  const count = props.input.options.length
  if (min <= 1 && max >= count) return undefined
  if (min === max) return `Pick ${min}.`
  if (min <= 1) return `Pick up to ${max}.`
  return max >= count ? `Pick at least ${min}.` : `Pick ${min} to ${max}.`
})

function toggle(id: string, on: boolean): void {
  const listed = props.input.options.map((o) => o.id)
  ctx.stage(setMulti(ctx.staged.value, key.value, listed, id, on))
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message">
    <template #hint>
      <p v-if="hint" :id="ids.hint" class="block-hint">{{ hint }}</p>
    </template>
    <fieldset
      class="choices"
      :aria-labelledby="ids.label"
      :aria-describedby="describedBy(!!hint)"
      :aria-invalid="aria['aria-invalid']"
      :disabled="ctx.disabled.value"
    >
      <OptionCard
        v-for="(o, i) in input.options"
        :key="o.id"
        :option="o"
        kind="checkbox"
        :checked="picked.includes(o.id)"
        :sent="sent.includes(o.id)"
        :sent-id="ctx.id(path, `sent-${i}`)"
        :required="!input.optional"
        :interactive="ctx.interactive"
        @pick="toggle"
      />
    </fieldset>
  </InputFrame>
</template>
