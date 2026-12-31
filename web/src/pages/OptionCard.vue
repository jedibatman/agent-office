<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { nameOf, optionInfo } from '../comment/items'
import MockupThumb from '../mockups/MockupThumb.vue'
import type { QuestionOption } from './shapes'
import { Markdown } from '../text/Markdown'

// One option card: its radio or checkbox and name, Recommended and Submitted
// tags, its mock-up's thumbnail, the summary, why it is recommended, pros, cons and cost. A click
// anywhere on the card picks it, as its control would; it emits the option's
// id. The thumbnail is a button of its own: it emits `enlarge` and never
// picks. A slot after the body holds more, such as Other's text box. Not
// `interactive` (a preview): no listeners at all. `of`, the question or input
// it answers, marks its words for comments; Other has none, being no item.
// One of an ask's named choices is no item either: `partOf` names the part of
// the ask that all its words belong to, and a comment's highlight can run from
// one to the next, so what stands between them is `data-ao-ui`, never painted.
const props = withDefaults(
  defineProps<{
    option: QuestionOption
    of?: string
    partOf?: string
    kind: 'radio' | 'checkbox'
    /** The radio group's name; unused for a checkbox. */
    name?: string
    checked: boolean
    /** Whether your submitted answer picked it: a Submitted tag with id `sentId` describes the control. */
    sent?: boolean
    sentId?: string
    /** More ids describing the control, before its tags. */
    describedBy?: string
    disabled?: boolean
    interactive?: boolean
  }>(),
  { of: undefined, partOf: undefined, name: undefined, sent: false, sentId: undefined, describedBy: undefined, disabled: false, interactive: true },
)
const emit = defineEmits<{ pick: [id: string, on: boolean]; enlarge: [id: string] }>()
const control = ref<HTMLInputElement>()
const thumb = ref<InstanceType<typeof MockupThumb>>()
const comments = useComments()
/** The Recommended tag's id: it describes the control, so it is heard with it. One per card, even where two draw the same option. */
const recommendedId = useId()
function part(name: string) {
  if (props.partOf !== undefined) return comments.part(props.partOf)
  return props.of === undefined ? {} : comments.part(name)
}

function describedBy(): string | undefined {
  const ids = [props.describedBy, props.option.recommended ? recommendedId : undefined, props.sent ? props.sentId : undefined].filter((id) => id !== undefined && id !== '')
  return ids.length > 0 ? ids.join(' ') : undefined
}

// Clicks on the card's own controls and links, on its comment icons and the margin around them, and
// drags that select text, are left alone.
function pickCard(e: MouseEvent): void {
  if ((e.target as Element).closest('a, button, input, textarea, select, label, .comment-tools')) return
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
  <div
    class="option"
    :class="{ picked: checked, disabled }"
    v-bind="of === undefined ? {} : comments.item({ kind: 'option', of, id: option.id })"
    v-on="interactive ? { click: pickCard } : {}"
  >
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
        <span class="option-name" v-bind="part('name')">{{ option.name }}</span>
      </label>
      <span v-if="option.recommended" :id="recommendedId" class="tag recommended" data-ao-ui>Recommended</span>
      <span v-if="sent" :id="sentId" class="tag submitted" data-ao-ui>Submitted</span>
      <CommentTools
        v-if="of !== undefined && comments.on"
        :item="{ kind: 'option', of, id: option.id }"
        :name="nameOf(option.name, () => optionInfo(of ?? '', option))"
      />
    </div>
    <MockupThumb v-if="option.images" ref="thumb" :name="option.name" :images="option.images" @open="emit('enlarge', option.id)" />
    <Markdown v-if="option.summary" :text="option.summary" v-bind="part('summary')" />
    <div v-if="option.recommended && option.why" class="pick-why">
      <p class="field-label" data-ao-ui>Why I Recommend This</p>
      <Markdown :text="option.why" v-bind="part('why')" />
    </div>
    <div v-if="option.pros.length > 0 || option.cons.length > 0" class="pros-cons">
      <div v-if="option.pros.length > 0" class="pros">
        <p class="field-label">Pros</p>
        <ul>
          <li v-for="(p, i) in option.pros" :key="i" v-bind="part('pros')">{{ p }}</li>
        </ul>
      </div>
      <div v-if="option.cons.length > 0" class="cons">
        <p class="field-label">Cons</p>
        <ul>
          <li v-for="(c, i) in option.cons" :key="i" v-bind="part('cons')">{{ c }}</li>
        </ul>
      </div>
    </div>
    <p v-if="option.cost" class="cost"><span class="field-label">Cost</span> <span v-bind="part('cost')">{{ option.cost }}</span></p>
    <slot />
  </div>
</template>
