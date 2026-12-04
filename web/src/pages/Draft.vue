<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import type { PageWithAnswers } from '../types'
import MarkTag from './MarkTag.vue'
import QuestionCard from './QuestionCard.vue'
import { draftData, draftIsMarkdown } from './defaults'
import type { Draft } from './shapes'
import { draftKey, editDraft, questionKey, resetDraft, setDraftText, setNote, setVerdict } from './stage'

// Draft cards: the text to post (or your edit of it) with a character
// counter, Edit Text and Reset to Agent Text, a verdict and a note; then any
// questions.
const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean }>()
const emit = defineEmits<{ stage: [s: Staged] }>()

const data = computed(() => draftData(props.page.data))

const VERDICTS = [
  { value: 'approve', label: 'Approve' },
  { value: 'change', label: 'Change' },
  { value: 'skip', label: 'Skip' },
]

const edit = (d: Draft) => props.staged.drafts[draftKey(d.id)]
/** Characters as M1 counts them: Unicode scalar values. */
const count = (d: Draft) => Array.from(edit(d)?.text ?? d.text).length

function typeText(d: Draft, e: Event): void {
  emit('stage', setDraftText(props.staged, draftKey(d.id), (e.target as HTMLTextAreaElement).value, d.text))
}

function typeNote(d: Draft, e: Event): void {
  emit('stage', setNote(props.staged, draftKey(d.id), (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <section
    v-for="d in data.drafts"
    :key="d.id"
    class="card draft"
    :class="marks[draftKey(d.id)] ? `mark-${marks[draftKey(d.id)]}` : undefined"
  >
    <div class="card-head">
      <span class="tag">{{ d.target }}</span>
      <MarkTag :mark="marks[draftKey(d.id)]" />
    </div>
    <h3><SafeLink :href="d.url">{{ d.name }}</SafeLink></h3>
    <Markdown v-if="d.why" class="why" :text="d.why" />
    <textarea
      v-if="edit(d)"
      class="draft-editor"
      :aria-label="`Text of ${d.name}`"
      :value="edit(d)?.text"
      :disabled="closed"
      rows="8"
      @input="typeText(d, $event)"
    ></textarea>
    <Markdown v-else-if="draftIsMarkdown(d)" class="draft-text" :text="d.text" />
    <p v-else class="draft-text plain">{{ d.text }}</p>
    <div class="draft-tools">
      <span class="counter" :class="{ over: d.limit !== undefined && count(d) > d.limit }">
        {{ d.limit !== undefined ? `${count(d)} / ${d.limit}` : `${count(d)} characters` }}
      </span>
      <button
        v-if="d.editable && !edit(d)"
        type="button"
        :disabled="closed"
        @click="emit('stage', editDraft(staged, draftKey(d.id), d.text))"
      >
        Edit Text
      </button>
      <button v-if="edit(d)" type="button" :disabled="closed" @click="emit('stage', resetDraft(staged, draftKey(d.id)))">
        Reset to Agent Text
      </button>
    </div>
    <fieldset class="choices inline" :disabled="closed">
      <legend class="sr-only">Verdict on {{ d.name }}</legend>
      <label
        v-for="v in VERDICTS"
        :key="v.value"
        class="choice"
        :class="{ picked: staged.verdicts[draftKey(d.id)] === v.value }"
      >
        <input
          type="radio"
          :name="`${draftKey(d.id)}:verdict`"
          :checked="staged.verdicts[draftKey(d.id)] === v.value"
          @change="emit('stage', setVerdict(staged, draftKey(d.id), v.value))"
        />
        {{ v.label }}
      </label>
    </fieldset>
    <textarea
      :aria-label="`Note on ${d.name}`"
      placeholder="Note (needed for Change)"
      :value="staged.notes[draftKey(d.id)] ?? ''"
      :disabled="closed"
      rows="2"
      @input="typeNote(d, $event)"
    ></textarea>
  </section>
  <section v-if="data.questions.length > 0" class="plan-section">
    <h2>Questions</h2>
    <QuestionCard
      v-for="q in data.questions"
      :key="q.id"
      :question="q"
      :staged="staged"
      :mark="marks[questionKey(q.id)]"
      :closed="closed"
      @stage="emit('stage', $event)"
    />
  </section>
</template>
