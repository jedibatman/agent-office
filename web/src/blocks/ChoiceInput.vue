<script setup lang="ts">
import { computed } from 'vue'
import { useOptionMockups } from '../mockups/options'
import OptionCard from '../pages/OptionCard.vue'
import type { ChoiceInput, QuestionOption } from '../pages/shapes'
import { dropInput, pickInputOther, setInput, setInputOther } from '../pages/stage'
import InputFrame from './InputFrame.vue'
import { valueOf } from './context'
import { useInput } from './useInput'

// One pick from option cards, with Other's text box when offered.
const props = defineProps<{ input: ChoiceInput; path: string; mark?: 'new' | 'changed' }>()
const { ctx, key, ids, message, sentValue, describedBy, aria, on } = useInput(props)

const OTHER: QuestionOption = { id: '', name: 'Other', pros: [], cons: [], recommended: false }
const otherPicked = computed(() => Object.hasOwn(ctx.work.value.other, props.input.id))
const picked = computed(() => (otherPicked.value ? undefined : valueOf(ctx, props.input)))
/** An optional choice holding a pick or Other can be cleared back to blank. */
const clearable = computed(
  () => ctx.interactive && !ctx.disabled.value && props.input.optional && (otherPicked.value || picked.value !== undefined),
)
const sentOther = computed(() => !!ctx.submitted.value && Object.hasOwn(ctx.submitted.value.other, key.value))

function choose(id: string): void {
  ctx.stage(setInput(ctx.staged.value, key.value, id))
}
const { cards, enlarge } = useOptionMockups(key.value, {
  options: () => props.input.options,
  pickable: () => ctx.interactive && !ctx.disabled.value,
  picked: (id) => picked.value === id,
  // As a click on its card: a radio picked already stays as it is.
  pick: (id, on) => on || choose(id),
})
function clear(): void {
  ctx.stage(dropInput(ctx.staged.value, key.value))
}
function chooseOther(): void {
  ctx.stage(pickInputOther(ctx.staged.value, key.value))
}
function typeOther(e: Event): void {
  ctx.stage(setInputOther(ctx.staged.value, key.value, (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <InputFrame :input="input" :mark="mark" :ids="ids" :message="message" :clearable="clearable" @clear="clear">
    <fieldset
      class="choices"
      role="radiogroup"
      :aria-labelledby="ids.label"
      :aria-describedby="describedBy()"
      v-bind="aria"
    >
      <OptionCard
        v-for="o in input.options"
        ref="cards"
        :key="o.id"
        :option="o"
        :of="input.id"
        kind="radio"
        :name="ctx.id(path, 'pick')"
        :checked="picked === o.id"
        :sent="sentValue === o.id"
        :sent-id="ids.sent"
        :disabled="ctx.disabled.value"
        :interactive="ctx.interactive"
        @pick="choose"
        @enlarge="enlarge"
      />
      <OptionCard
        v-if="input.other"
        class="other"
        :option="OTHER"
        kind="radio"
        :name="ctx.id(path, 'pick')"
        :checked="otherPicked"
        :sent="sentOther"
        :sent-id="ids.sent"
        :disabled="ctx.disabled.value"
        :interactive="ctx.interactive"
        @pick="chooseOther"
      >
        <textarea
          v-if="otherPicked"
          :aria-label="`Other answer for ${input.label}`"
          placeholder="What should it be instead?"
          :value="ctx.staged.value.other[key]"
          :disabled="ctx.disabled.value"
          rows="2"
          v-on="on({ input: typeOther })"
        ></textarea>
      </OptionCard>
    </fieldset>
  </InputFrame>
</template>
