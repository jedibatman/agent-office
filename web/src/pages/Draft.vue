<script setup lang="ts">
import { computed, reactive } from 'vue'
import type { Marks, Staged } from '../answer/types'
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { draftInfo, nameOf } from '../comment/items'
import { useScopedId } from '../preview/scope'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import type { PageWithAnswers } from '../types'
import MarkTag from './MarkTag.vue'
import QuestionCard from './QuestionCard.vue'
import { draftData, draftIsMarkdown, draftLength } from './defaults'
import type { Draft } from './shapes'
import { draftKey, questionKey, resetDraft, setDraftText, setNote, setVerdict } from './stage'

// Any questions first, then draft cards as the it-pages kit draws them. An
// editable plain draft is its text box; an editable Markdown draft opens
// rendered, with Edit Text and Show Rendered on its title row; a fixed draft is shown as it
// will appear. Each has a character counter, Reset to Agent Text when
// editable, Approve, Change or Skip, and a note once Change is picked.
// After a new version changed a draft's agent text, your edit of the old
// text is offered back with Restore (`earlierEdits`, never staged).
const props = defineProps<{
  page: PageWithAnswers
  staged: Staged
  marks: Marks
  closed: boolean
  earlierEdits?: Record<string, string>
  /** Your answer to the version shown: its picks are tagged. */
  submitted?: Staged
}>()
const emit = defineEmits<{ stage: [s: Staged]; restored: [key: string] }>()

const data = computed(() => draftData(props.page.data))
const scoped = useScopedId()
const comments = useComments()

/** Editable Markdown drafts showing their text box: this tab's view only, never staged. */
const editing = reactive(new Set<string>())

const VERDICTS = [
  { value: 'approve', label: 'Approve' },
  { value: 'change', label: 'Change' },
  { value: 'skip', label: 'Skip' },
]

/** The text on screen: your edit, or the agent's. */
const text = (d: Draft) => props.staged.drafts[draftKey(d.id)]?.text ?? d.text
/** Marks the text for comments only while it is the agent's, not your edit. */
const textMark = (d: Draft) => (text(d) === d.text ? comments.part('text') : {})
const showsBox = (d: Draft) => d.editable && (!draftIsMarkdown(d) || editing.has(d.id))

function toggle(d: Draft): void {
  if (editing.has(d.id)) editing.delete(d.id)
  else editing.add(d.id)
}

/** The edit is staged on the first keystroke, with the agent text it started from. */
function typeText(d: Draft, e: Event): void {
  emit('stage', setDraftText(props.staged, draftKey(d.id), (e.target as HTMLTextAreaElement).value, d.text))
}

const earlier = (d: Draft) => props.earlierEdits?.[draftKey(d.id)]

/** Puts your earlier edit back as an edit of the new agent text. */
function restore(d: Draft): void {
  const text = earlier(d)
  if (text === undefined) return
  emit('stage', setDraftText(props.staged, draftKey(d.id), text, d.text))
  emit('restored', draftKey(d.id))
}

function typeNote(d: Draft, e: Event): void {
  emit('stage', setNote(props.staged, draftKey(d.id), (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <QuestionCard
    v-for="q in data.questions"
    :key="q.id"
    :question="q"
    :staged="staged"
    :mark="marks[questionKey(q.id)]"
    :closed="closed"
    :submitted="submitted"
    @stage="emit('stage', $event)"
  />
  <section
    v-for="d in data.drafts"
    :key="d.id"
    class="card draft"
    :class="marks[draftKey(d.id)] ? `mark-${marks[draftKey(d.id)]}` : undefined"
    v-bind="comments.item({ kind: 'draft', id: d.id })"
  >
    <div class="card-head">
      <span class="tag">{{ d.target }}</span>
      <MarkTag :mark="marks[draftKey(d.id)]" />
      <CommentTools v-if="comments.on" :item="{ kind: 'draft', id: d.id }" :name="nameOf(d.name, () => draftInfo(d))" />
    </div>
    <div class="draft-title">
      <h3><SafeLink :href="d.url" v-bind="comments.part('name')">{{ d.name }}</SafeLink></h3>
      <button v-if="d.editable && draftIsMarkdown(d)" type="button" @click="toggle(d)">
        {{ editing.has(d.id) ? 'Show Rendered' : 'Edit Text' }}
      </button>
    </div>
    <Markdown v-if="d.why" class="why" :text="d.why" v-bind="comments.part('why')" />
    <textarea
      v-if="showsBox(d)"
      class="draft-editor"
      :aria-label="`Text of ${d.name}`"
      :value="text(d)"
      :disabled="closed"
      rows="8"
      @input="typeText(d, $event)"
    ></textarea>
    <Markdown v-else-if="draftIsMarkdown(d)" class="draft-text" :text="text(d)" v-bind="textMark(d)" />
    <p v-else class="draft-text plain" v-bind="comments.part('text')">{{ d.text }}</p>
    <div v-if="earlier(d) !== undefined" class="earlier-edit">
      <p class="field-label">Your edit to the previous version</p>
      <p class="draft-text plain">{{ earlier(d) }}</p>
      <button v-if="d.editable" type="button" :disabled="closed" @click="restore(d)">Restore</button>
    </div>
    <div class="draft-tools">
      <span class="counter" :class="{ over: d.limit !== undefined && draftLength(text(d)) > d.limit }">
        {{ d.limit !== undefined ? `${draftLength(text(d))} / ${d.limit}` : `${draftLength(text(d))} characters` }}
      </span>
      <button v-if="d.editable" type="button" :disabled="closed" @click="emit('stage', resetDraft(staged, draftKey(d.id)))">
        Reset to Agent Text
      </button>
    </div>
    <fieldset class="choices inline" :disabled="closed">
      <legend class="sr-only">Verdict on {{ d.name }}</legend>
      <template v-for="v in VERDICTS" :key="v.value">
        <label class="choice" :class="{ picked: staged.verdicts[draftKey(d.id)] === v.value }">
          <input
            type="radio"
            :name="scoped(`${draftKey(d.id)}:verdict`)"
            :checked="staged.verdicts[draftKey(d.id)] === v.value"
            :aria-describedby="
              submitted?.verdicts[draftKey(d.id)] === v.value ? scoped(`${draftKey(d.id)}:submitted`) : undefined
            "
            @change="emit('stage', setVerdict(staged, draftKey(d.id), v.value))"
          />
          {{ v.label }}
        </label>
        <span
          v-if="submitted?.verdicts[draftKey(d.id)] === v.value"
          :id="scoped(`${draftKey(d.id)}:submitted`)"
          class="tag submitted"
        >Submitted</span>
      </template>
    </fieldset>
    <textarea
      v-if="staged.verdicts[draftKey(d.id)] === 'change'"
      :aria-label="`Note on ${d.name}`"
      placeholder="What should change? I’ll redraft it and ask again."
      :value="staged.notes[draftKey(d.id)] ?? ''"
      :disabled="closed"
      rows="2"
      @input="typeNote(d, $event)"
    ></textarea>
  </section>
</template>
