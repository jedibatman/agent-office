<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { useComments } from '../comment/context'
import Icon from '../icons/Icon.vue'
import MarkTag from '../pages/MarkTag.vue'
import type { BlockInput } from '../pages/shapes'
import { Markdown } from '../text/Markdown'

// One input's frame: its label (tied to the control with `labelFor`, else
// named by id for a group to point at), "Optional" when it is, its help,
// the control in the slot, and its message line. `clearable` adds a Clear
// button after the label (an optional input holding a value, on a form you
// can change); pressed, it emits `clear` and focus moves to the control.
defineProps<{
  input: BlockInput
  mark?: 'new' | 'changed'
  ids: { label: string; help: string; message: string }
  message?: string
  labelFor?: string
  clearable?: boolean
}>()
const emit = defineEmits<{ clear: [] }>()
const frame = ref<HTMLElement>()
const comments = useComments()

async function clear(): Promise<void> {
  emit('clear')
  await nextTick()
  frame.value?.querySelector<HTMLElement>('input:not(:disabled), textarea:not(:disabled)')?.focus()
}
</script>

<template>
  <div ref="frame" class="block-input" :class="{ invalid: !!message }">
    <div class="block-input-head">
      <label v-if="labelFor" :id="ids.label" :for="labelFor" class="block-label" v-bind="comments.part('label')">{{ input.label }}</label>
      <span v-else :id="ids.label" class="block-label" v-bind="comments.part('label')">{{ input.label }}</span>
      <span v-if="input.optional" class="block-optional">Optional</span>
      <MarkTag :mark="mark" />
      <button v-if="clearable" type="button" class="block-clear" :aria-label="`Clear ${input.label}`" @click="clear">Clear</button>
    </div>
    <Markdown v-if="input.help" :id="ids.help" class="block-help" :text="input.help" v-bind="comments.part('help')" />
    <slot name="hint" />
    <slot />
    <p v-if="message" :id="ids.message" class="block-message"><Icon name="invalid" /> {{ message }}</p>
  </div>
</template>
