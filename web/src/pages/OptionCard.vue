<script setup lang="ts">
import { computed, ref } from 'vue'
import MockupThumb from '../mockups/MockupThumb.vue'
import type { QuestionOption } from './shapes'
import { Markdown } from '../text/Markdown'

// One option card: its radio or checkbox and name, Recommended and Submitted
// tags, its mock-up's thumbnail, the summary, pros, cons and cost. A click
// anywhere on the card picks it, as its control would; it emits the option's
// id. The thumbnail is a button of its own: it emits `enlarge` and never
// picks. A slot after the body holds more, such as Other's text box. Not
// `interactive` (a preview): no listeners at all.
const props = withDefaults(
  defineProps<{
    option: QuestionOption
    kind: 'radio' | 'checkbox'
    /** The radio group's name; unused for a checkbox. */
    name?: string
    checked: boolean
    /** Whether your submitted answer picked it: a Submitted tag with id `sentId` describes the control. */
    sent?: boolean
    sentId?: string
    /** More ids describing the control, before the Submitted tag. */
    describedBy?: string
    disabled?: boolean
    interactive?: boolean
  }>(),
  { name: undefined, sent: false, sentId: undefined, describedBy: undefined, disabled: false, interactive: true },
)
const emit = defineEmits<{ pick: [id: string, on: boolean]; enlarge: [id: string] }>()
const control = ref<HTMLInputElement>()
const thumb = ref<InstanceType<typeof MockupThumb>>()

function describedBy(): string | undefined {
  const ids = [props.describedBy, props.sent ? props.sentId : undefined].filter((id) => id !== undefined && id !== '')
  return ids.length > 0 ? ids.join(' ') : undefined
}

// Clicks on the card's own controls and links, and drags that select text, are left alone.
function pickCard(e: MouseEvent): void {
  if ((e.target as Element).closest('a, button, input, textarea, select, label')) return
  if (!(window.getSelection()?.isCollapsed ?? true)) return
  const control = (e.currentTarget as HTMLElement).querySelector<HTMLInputElement>('.option-head input')
  if (!control || control.matches(':disabled')) return
  control.focus({ preventScroll: true, focusVisible: false })
  if (control.type === 'checkbox' || !control.checked) control.click()
}

function changed(e: Event): void {
  emit('pick', props.option.id, (e.target as HTMLInputElement).checked)
}

/** Focus back from the full-size view: on the thumbnail, or on the option's control if the thumbnail can't take it. */
function focusMockup(): void {
  if (!thumb.value?.focus()) control.value?.focus()
}
defineExpose({ optionId: computed(() => props.option.id), focusMockup })
</script>

<template>
  <div class="option" :class="{ picked: checked, disabled }" v-on="interactive ? { click: pickCard } : {}">
    <div class="option-head">
      <label class="option-label">
        <input
          ref="control"
          :type="kind"
          :name="kind === 'radio' ? name : undefined"
          :checked="checked"
          :disabled="disabled || !interactive || undefined"
          :aria-describedby="describedBy()"
          v-on="interactive ? { change: changed } : {}"
        />
        <span class="option-name">{{ option.name }}</span>
      </label>
      <span v-if="option.recommended" class="tag recommended">Recommended</span>
      <span v-if="sent" :id="sentId" class="tag submitted">Submitted</span>
    </div>
    <MockupThumb v-if="option.images" ref="thumb" :name="option.name" :images="option.images" @open="emit('enlarge', option.id)" />
    <Markdown v-if="option.summary" :text="option.summary" />
    <div v-if="option.pros.length > 0 || option.cons.length > 0" class="pros-cons">
      <div v-if="option.pros.length > 0" class="pros">
        <p class="field-label">Pros</p>
        <ul>
          <li v-for="(p, i) in option.pros" :key="i">{{ p }}</li>
        </ul>
      </div>
      <div v-if="option.cons.length > 0" class="cons">
        <p class="field-label">Cons</p>
        <ul>
          <li v-for="(c, i) in option.cons" :key="i">{{ c }}</li>
        </ul>
      </div>
    </div>
    <p v-if="option.cost" class="cost"><span class="field-label">Cost</span> {{ option.cost }}</p>
    <slot />
  </div>
</template>
