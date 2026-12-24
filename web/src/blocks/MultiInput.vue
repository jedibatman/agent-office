<script setup lang="ts">
import { computed } from 'vue'
import { useOptionMockups } from '../mockups/options'
import OptionCard from '../pages/OptionCard.vue'
import type { MultiInput } from '../pages/shapes'
import { setMulti } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { valueOf } from './context'
import { useInput } from './useInput'

// Several picks from option cards, each with a checkbox; a line says how many when limited,
// and for a required one a hidden line says so.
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

/**
 * Said to assistive technology for a required multi, after the hint: the
 * group itself can't carry `aria-required`, and each checkbox on its own
 * isn't required. The hint states a `min` above one already.
 */
const required = computed(() => {
  const { optional, min } = props.input
  if (optional) return undefined
  return min > 1 ? 'Required.' : 'Required. Pick at least 1.'
})

function toggle(id: string, on: boolean): void {
  const listed = props.input.options.map((o) => o.id)
  ctx.stage(setMulti(ctx.staged.value, key.value, listed, id, on))
}

const { cards, enlarge } = useOptionMockups(key.value, {
  options: () => props.input.options,
  pickable: () => ctx.interactive && !ctx.disabled.value,
  picked: (id) => picked.value.includes(id),
  pick: (id, on) => toggle(id, !on),
})
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message">
    <template #hint>
      <p v-if="hint" :id="ids.hint" class="block-hint">
        {{ hint }}<span v-if="required" class="sr-only">{{ ` ${required}` }}</span>
      </p>
      <span v-else-if="required" :id="ids.hint" class="sr-only">{{ required }}</span>
    </template>
    <fieldset
      class="choices"
      :aria-labelledby="ids.label"
      :aria-describedby="describedBy(!!hint || !!required)"
      :aria-invalid="aria['aria-invalid']"
    >
      <OptionCard
        v-for="(o, i) in input.options"
        ref="cards"
        :key="o.id"
        :option="o"
        :of="input.id"
        kind="checkbox"
        :checked="picked.includes(o.id)"
        :sent="sent.includes(o.id)"
        :sent-id="ctx.id(path, `sent-${i}`)"
        :disabled="ctx.disabled.value"
        :interactive="ctx.interactive"
        @pick="toggle"
        @enlarge="enlarge"
      />
    </fieldset>
  </InputFrame>
</template>
