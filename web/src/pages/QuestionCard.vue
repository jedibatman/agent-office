<script setup lang="ts">
import { computed } from 'vue'
import type { Staged } from '../answer/types'
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { nameOf, questionInfo } from '../comment/items'
import { useOptionMockups } from '../mockups/options'
import { useScopedId } from '../preview/scope'
import { Markdown } from '../text/Markdown'
import MarkTag from './MarkTag.vue'
import OptionCard from './OptionCard.vue'
import type { Question, QuestionOption } from './shapes'
import { pick, pickOther, questionKey, setOther } from './stage'

// One question: option cards (pros, cons, cost, Recommended) and Other with its
// text box. `submitted` is your answer to the version shown: its pick is tagged.
const props = defineProps<{
  question: Question
  staged: Staged
  mark?: 'new' | 'changed'
  closed: boolean
  submitted?: Staged
}>()
const emit = defineEmits<{ stage: [s: Staged] }>()

const key = computed(() => questionKey(props.question.id))
const scoped = useScopedId()
const comments = useComments()
const otherPicked = computed(() => Object.hasOwn(props.staged.other, key.value))
const sentValue = computed(() => props.submitted?.values[key.value])
const sentOther = computed(() => !!props.submitted && Object.hasOwn(props.submitted.other, key.value))
/** The Submitted tag's id: it describes the control of the pick you sent. */
const sentId = computed(() => scoped(`${key.value}:submitted`))
/** The Other card, drawn as an option with no id of its own. */
const OTHER: QuestionOption = { id: '', name: 'Other', pros: [], cons: [], recommended: false }

function choose(optionId: string): void {
  emit('stage', pick(props.staged, key.value, optionId))
}

const { cards, enlarge } = useOptionMockups(key.value, {
  options: () => props.question.options,
  pickable: () => !props.closed,
  picked: (id) => props.staged.values[key.value] === id,
  // As a click on its card: a radio picked already stays as it is.
  pick: (id, picked) => picked || choose(id),
})

function chooseOther(): void {
  emit('stage', pickOther(props.staged, key.value))
}

function typeOther(e: Event): void {
  emit('stage', setOther(props.staged, key.value, (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <section
    class="card question"
    :class="mark ? `mark-${mark}` : undefined"
    v-bind="comments.item({ kind: 'question', id: question.id })"
  >
    <div class="card-head">
      <h3 v-bind="comments.part('title')">{{ question.title }}</h3>
      <span v-if="question.optional" class="tag">Optional</span>
      <MarkTag :mark="mark" />
      <CommentTools
        v-if="comments.on"
        :item="{ kind: 'question', id: question.id }"
        :name="nameOf(question.title, () => questionInfo(question))"
      />
    </div>
    <Markdown v-if="question.why" class="why" :text="question.why" v-bind="comments.part('why')" />
    <!-- Its controls are disabled one by one: a disabled fieldset would take the mock-ups' buttons with it. -->
    <fieldset class="choices">
      <legend class="sr-only">{{ question.title }}</legend>
      <OptionCard
        v-for="o in question.options"
        ref="cards"
        :key="o.id"
        :option="o"
        :of="question.id"
        kind="radio"
        :name="scoped(key)"
        :checked="staged.values[key] === o.id"
        :sent="sentValue === o.id"
        :sent-id="sentId"
        :disabled="closed"
        @pick="choose"
        @enlarge="enlarge"
      />
      <OptionCard
        v-if="question.other"
        class="other"
        :option="OTHER"
        kind="radio"
        :name="scoped(key)"
        :checked="otherPicked"
        :sent="sentOther"
        :sent-id="sentId"
        :disabled="closed"
        @pick="chooseOther"
      >
        <textarea
          v-if="otherPicked"
          :aria-label="`Other answer for ${question.title}`"
          placeholder="What should it be instead?"
          :value="staged.other[key]"
          :disabled="closed"
          rows="2"
          @input="typeOther"
        ></textarea>
      </OptionCard>
    </fieldset>
  </section>
</template>
