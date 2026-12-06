<script setup lang="ts">
import { computed } from 'vue'
import type { Staged } from '../answer/types'
import { useScopedId } from '../preview/scope'
import { Markdown } from '../text/Markdown'
import MarkTag from './MarkTag.vue'
import type { Question } from './shapes'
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
const otherPicked = computed(() => Object.hasOwn(props.staged.other, key.value))
const sentValue = computed(() => props.submitted?.values[key.value])
const sentOther = computed(() => !!props.submitted && Object.hasOwn(props.submitted.other, key.value))
/** The Submitted tag's id: it describes the control of the pick you sent. */
const sentId = computed(() => scoped(`${key.value}:submitted`))

function choose(optionId: string): void {
  emit('stage', pick(props.staged, key.value, optionId))
}

function chooseOther(): void {
  emit('stage', pickOther(props.staged, key.value))
}

// A click anywhere on an option card picks it, as its radio would. Clicks on
// the card's own controls and links, and drags that select text, are left alone.
function pickCard(e: MouseEvent): void {
  if ((e.target as Element).closest('a, button, input, textarea, select, label')) return
  if (!(window.getSelection()?.isCollapsed ?? true)) return
  const radio = (e.currentTarget as HTMLElement).querySelector<HTMLInputElement>('input[type="radio"]')
  if (!radio || radio.matches(':disabled')) return
  radio.focus({ preventScroll: true, focusVisible: false })
  if (!radio.checked) radio.click()
}

function typeOther(e: Event): void {
  emit('stage', setOther(props.staged, key.value, (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <section class="card question" :class="mark ? `mark-${mark}` : undefined">
    <div class="card-head">
      <h3>{{ question.title }}</h3>
      <span v-if="question.optional" class="tag">Optional</span>
      <MarkTag :mark="mark" />
    </div>
    <Markdown v-if="question.why" class="why" :text="question.why" />
    <fieldset class="choices" :disabled="closed">
      <legend class="sr-only">{{ question.title }}</legend>
      <div
        v-for="o in question.options"
        :key="o.id"
        class="option"
        :class="{ picked: staged.values[key] === o.id }"
        @click="pickCard"
      >
        <div class="option-head">
          <label class="option-label">
            <input
              type="radio"
              :name="scoped(key)"
              :checked="staged.values[key] === o.id"
              :aria-describedby="sentValue === o.id ? sentId : undefined"
              @change="choose(o.id)"
            />
            <span class="option-name">{{ o.name }}</span>
          </label>
          <span v-if="o.recommended" class="tag recommended">Recommended</span>
          <span v-if="sentValue === o.id" :id="sentId" class="tag submitted">Submitted</span>
        </div>
        <Markdown v-if="o.summary" :text="o.summary" />
        <div v-if="o.pros.length > 0 || o.cons.length > 0" class="pros-cons">
          <div v-if="o.pros.length > 0" class="pros">
            <p class="field-label">Pros</p>
            <ul>
              <li v-for="(p, i) in o.pros" :key="i">{{ p }}</li>
            </ul>
          </div>
          <div v-if="o.cons.length > 0" class="cons">
            <p class="field-label">Cons</p>
            <ul>
              <li v-for="(c, i) in o.cons" :key="i">{{ c }}</li>
            </ul>
          </div>
        </div>
        <p v-if="o.cost" class="cost"><span class="field-label">Cost</span> {{ o.cost }}</p>
      </div>
      <div v-if="question.other" class="option other" :class="{ picked: otherPicked }" @click="pickCard">
        <div class="option-head">
          <label class="option-label">
            <input
              type="radio"
              :name="scoped(key)"
              :checked="otherPicked"
              :aria-describedby="sentOther ? sentId : undefined"
              @change="chooseOther"
            />
            <span class="option-name">Other</span>
          </label>
          <span v-if="sentOther" :id="sentId" class="tag submitted">Submitted</span>
        </div>
        <textarea
          v-if="otherPicked"
          :aria-label="`Other answer for ${question.title}`"
          placeholder="What should it be instead?"
          :value="staged.other[key]"
          rows="2"
          @input="typeOther"
        ></textarea>
      </div>
    </fieldset>
  </section>
</template>
