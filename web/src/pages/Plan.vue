<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { nameOf, sectionInfo } from '../comment/items'
import { useScopedId } from '../preview/scope'
import { Markdown } from '../text/Markdown'
import type { PageWithAnswers } from '../types'
import MarkTag from './MarkTag.vue'
import QuestionCard from './QuestionCard.vue'
import { planData } from './defaults'
import type { Question } from './shapes'
import { PAGE, questionKey, sectionKey, setNote, setVerdict } from './stage'

// Plan sections with their questions inline, any other questions under
// "Other Decisions", then the verdict: Approve Plan or Request Changes.
const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean; submitted?: Staged }>()
const emit = defineEmits<{ stage: [s: Staged] }>()

const data = computed(() => planData(props.page.data))
const scoped = useScopedId()
const comments = useComments()
const noteId = scoped('page-note')
const byId = computed(() => new Map(data.value.questions.map((q) => [q.id, q])))
const inSections = computed(() => new Set(data.value.sections.flatMap((s) => s.questions)))
const others = computed(() => data.value.questions.filter((q) => !inSections.value.has(q.id)))

function sectionQuestions(ids: string[]): Question[] {
  return ids.flatMap((id) => byId.value.get(id) ?? [])
}

const VERDICTS = [
  { value: 'approve', label: 'Approve Plan' },
  { value: 'changes', label: 'Request Changes' },
]

function typeNote(e: Event): void {
  emit('stage', setNote(props.staged, PAGE, (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <section
    v-for="(s, i) in data.sections"
    :key="i"
    class="plan-section"
    :class="marks[sectionKey(i)] ? `mark-${marks[sectionKey(i)]}` : undefined"
    v-bind="comments.item({ kind: 'section', index: i, heading: s.heading })"
  >
    <div class="card-head">
      <h2 v-bind="comments.part('heading')">{{ s.heading }}</h2>
      <MarkTag :mark="marks[sectionKey(i)]" />
      <CommentTools
        v-if="comments.on"
        :item="{ kind: 'section', index: i, heading: s.heading }"
        :name="nameOf(s.heading, () => sectionInfo(s, i))"
      />
    </div>
    <Markdown :text="s.body" v-bind="comments.part('body')" />
    <QuestionCard
      v-for="q in sectionQuestions(s.questions)"
      :key="q.id"
      :question="q"
      :staged="staged"
      :mark="marks[questionKey(q.id)]"
      :closed="closed"
      :submitted="submitted"
      @stage="emit('stage', $event)"
    />
  </section>
  <section v-if="others.length > 0" class="plan-section">
    <h2>Other Decisions</h2>
    <QuestionCard
      v-for="q in others"
      :key="q.id"
      :question="q"
      :staged="staged"
      :mark="marks[questionKey(q.id)]"
      :closed="closed"
      :submitted="submitted"
      @stage="emit('stage', $event)"
    />
  </section>
  <section class="card verdict">
    <h2>Your Verdict</h2>
    <fieldset class="choices inline" :disabled="closed">
      <legend class="sr-only">Verdict</legend>
      <template v-for="v in VERDICTS" :key="v.value">
        <label class="choice" :class="{ picked: staged.verdicts[PAGE] === v.value }">
          <input
            type="radio"
            :name="scoped('page-verdict')"
            :checked="staged.verdicts[PAGE] === v.value"
            :aria-describedby="submitted?.verdicts[PAGE] === v.value ? scoped('page-verdict:submitted') : undefined"
            @change="emit('stage', setVerdict(staged, PAGE, v.value))"
          />
          {{ v.label }}
        </label>
        <span
          v-if="submitted?.verdicts[PAGE] === v.value"
          :id="scoped('page-verdict:submitted')"
          class="tag submitted"
        >Submitted</span>
      </template>
    </fieldset>
    <label :for="noteId" class="field-label">Note</label>
    <textarea
      :id="noteId"
      placeholder="What should change (optional when approving)"
      :value="staged.notes[PAGE] ?? ''"
      :disabled="closed"
      rows="3"
      @input="typeNote"
    ></textarea>
  </section>
</template>
