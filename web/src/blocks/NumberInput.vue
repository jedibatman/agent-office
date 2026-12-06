<script setup lang="ts">
import { computed } from 'vue'
import type { NumberInput } from '../pages/shapes'
import { clearInput, dropInput, setInput } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { numberText, valueOf } from './context'
import { useInput } from './useInput'

// A number box with its unit after it, or a slider with its value and unit
// beside it and `min` and `max` at its ends.
const props = defineProps<{ input: NumberInput; path: string; mark?: 'new' | 'changed' }>()
const { ctx, key, ids, message, sentValue, controlDescribedBy, aria, on } = useInput(props)

const value = computed(() => {
  const v = valueOf(ctx, props.input)
  return typeof v === 'number' ? v : undefined
})
const step = computed(() => props.input.step ?? 'any')
const withUnit = (n: number) => (props.input.unit ? `${numberText(n)} ${props.input.unit}` : numberText(n))
const readout = computed(() => (value.value === undefined ? 'Not set' : withUnit(value.value)))

function typed(e: Event): void {
  const el = e.target as HTMLInputElement
  const s = ctx.staged.value
  // Empty, or not a number yet: blank, and a default doesn't come back.
  if (el.value === '' || !Number.isFinite(el.valueAsNumber)) {
    ctx.stage(props.input.default === undefined ? dropInput(s, key.value) : clearInput(s, key.value))
  } else {
    ctx.stage(setInput(s, key.value, el.valueAsNumber))
  }
}

function slid(e: Event): void {
  ctx.stage(setInput(ctx.staged.value, key.value, Number((e.target as HTMLInputElement).value)))
}

/** A click on a slider with no value yet takes the value under the thumb. */
function clicked(e: Event): void {
  if (value.value === undefined) slid(e)
}

/** Keys that move a slider: one pressed on a slider with no value yet takes the thumb's value first, so `min` can be picked. */
const MOVES = new Set(['Home', 'End', 'PageUp', 'PageDown', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'])
function keyed(e: Event): void {
  if (MOVES.has((e as KeyboardEvent).key)) clicked(e)
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message" :label-for="ids.control">
    <div v-if="input.control === 'slider'" class="block-control block-slider">
      <span class="slider-end">{{ numberText(input.min ?? 0) }}</span>
      <input
        :id="ids.control"
        type="range"
        :min="input.min"
        :max="input.max"
        :step="step"
        :value="value ?? input.min"
        :disabled="ctx.disabled.value"
        :aria-valuetext="readout"
        :aria-describedby="controlDescribedBy(sentValue !== undefined)"
        v-bind="aria"
        v-on="on({ input: slid, click: clicked, keydown: keyed })"
      />
      <span class="slider-end">{{ numberText(input.max ?? 0) }}</span>
      <span class="slider-value" aria-hidden="true">{{ readout }}</span>
      <span v-if="sentValue !== undefined" :id="ids.sent" class="tag submitted">Submitted</span>
    </div>
    <div v-else class="block-control">
      <input
        :id="ids.control"
        type="number"
        class="number-box"
        :value="value ?? ''"
        :min="input.min"
        :max="input.max"
        :step="step"
        :disabled="ctx.disabled.value"
        :aria-describedby="controlDescribedBy(sentValue !== undefined, !!input.unit)"
        v-bind="aria"
        v-on="on({ input: typed })"
      />
      <span v-if="input.unit" :id="ids.unit" class="number-unit">{{ input.unit }}</span>
      <span v-if="sentValue !== undefined" :id="ids.sent" class="tag submitted">Submitted</span>
    </div>
  </InputFrame>
</template>
