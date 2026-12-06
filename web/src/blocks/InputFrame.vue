<script setup lang="ts">
import Icon from '../icons/Icon.vue'
import MarkTag from '../pages/MarkTag.vue'
import type { BlockInput } from '../pages/shapes'
import { Markdown } from '../text/Markdown'

// One input's frame: its label (tied to the control with `labelFor`, else
// named by id for a group to point at), "Optional" when it is, its help,
// the control in the slot, and its message line.
defineProps<{
  input: BlockInput
  mark?: 'new' | 'changed'
  ids: { label: string; help: string; message: string }
  message?: string
  labelFor?: string
}>()
</script>

<template>
  <div class="block-input" :class="{ invalid: !!message }">
    <div class="block-input-head">
      <label v-if="labelFor" :id="ids.label" :for="labelFor" class="block-label">{{ input.label }}</label>
      <span v-else :id="ids.label" class="block-label">{{ input.label }}</span>
      <span v-if="input.optional" class="block-optional">Optional</span>
      <MarkTag :mark="mark" />
    </div>
    <Markdown v-if="input.help" :id="ids.help" class="block-help" :text="input.help" />
    <slot name="hint" />
    <slot />
    <p v-if="message" :id="ids.message" class="block-message"><Icon name="invalid" /> {{ message }}</p>
  </div>
</template>
