<script setup lang="ts">
import { computed, nextTick, onBeforeUpdate, onUpdated, reactive, watch } from 'vue'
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

// Any questions first, then draft cards as the it-pages kit draws them. Every
// draft opens as text (add-comments-everywhere D9), a plain one exactly as
// written and a Markdown one rendered. An editable one has Edit Text on its
// title row, which opens its text box, then Show Text (Show Rendered) to go
// back; both show the text as it stands, your edit included. An edit you
// haven't sent opens in the box. After that only those buttons and the form
// becoming read-only open or close it, never a new version. Each has a
// character counter, Reset to Agent Text when editable, Approve, Change or
// Skip, and a note once Change is picked.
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
  /** Your stored work is still being checked: `staged` is empty until it has been. */
  restoring?: boolean
}>()
const emit = defineEmits<{ stage: [s: Staged]; restored: [key: string] }>()

const data = computed(() => draftData(props.page.data))
const scoped = useScopedId()
const comments = useComments()

/** Drafts showing their text box: this tab's view only, never staged. */
const editing = reactive(new Set<string>())

const VERDICTS = [
  { value: 'approve', label: 'Approve' },
  { value: 'change', label: 'Change' },
  { value: 'skip', label: 'Skip' },
]

/** The text on screen: your edit, or the agent's, which is all a fixed draft has. */
const text = (d: Draft) => (d.editable ? props.staged.drafts[draftKey(d.id)]?.text : undefined) ?? d.text
/** Marks the text for comments only while it is the agent's, not your edit. */
const textMark = (d: Draft) => (text(d) === d.text ? comments.part('text') : {})
const showsBox = (d: Draft) => d.editable && editing.has(d.id)
const toggleLabel = (d: Draft) => (!editing.has(d.id) ? 'Edit Text' : draftIsMarkdown(d) ? 'Show Rendered' : 'Show Text')
/** The button's name for a screen reader: its words, and whose text. */
const toggleName = (d: Draft) => `${toggleLabel(d)}${toggleLabel(d) === 'Show Rendered' ? ' Text' : ''} of ${d.name}`

/** Whether a draft holds an edit you haven't sent: not the one in your answer, nor one picked again from an earlier answer. */
function unsent(d: Draft): boolean {
  const sent = props.submitted?.drafts[draftKey(d.id)]?.text
  return props.staged.prefilledFrom === undefined && text(d) !== d.text && text(d) !== sent
}

// How the drafts of a page start, once your stored work is on the form. A
// box opened while that was being checked stays open.
watch(
  [() => `${props.page.id}:${props.page.created_ms}`, () => props.restoring],
  ([page, restoring], [before]) => {
    if (page !== before) editing.clear()
    if (restoring || props.closed) return
    for (const d of data.value.drafts) if (unsent(d)) editing.add(d.id)
  },
  { immediate: true },
)

const cardOf = (el: Element | null) => el?.closest<HTMLElement>('.draft')

// A form that becomes read-only shows every draft as text. Focus that was in
// a box goes to the button that opens it, without scrolling.
watch(
  () => props.closed,
  (closed) => {
    if (!closed) return
    const at = document.activeElement
    const card = at?.matches('.draft-editor') ? cardOf(at) : undefined
    editing.clear()
    if (card) void nextTick(() => card.querySelector<HTMLElement>('.draft-title > button')?.focus({ preventScroll: true }))
  },
)

/** Edit Text puts focus in the box, at the start of the text; Show Text leaves it on the button, as a disabled box does. */
async function toggle(d: Draft, e: Event): Promise<void> {
  const button = e.currentTarget as HTMLElement
  if (editing.has(d.id)) editing.delete(d.id)
  else editing.add(d.id)
  await nextTick()
  const box = cardOf(button)?.querySelector<HTMLTextAreaElement>('.draft-editor:not(:disabled)')
  box?.setSelectionRange(0, 0)
  ;(box ?? button).focus()
}

// A new version can move a card or rewrite the text in an open box, and the
// browser then drops focus or moves the caret. Focus is put back, and the
// caret too while the words before it are the same; in others it goes to the
// end, so what you type next never lands in the middle of a new word.
let held:
  | { box: HTMLTextAreaElement; text: string; start: number; end: number; way: HTMLTextAreaElement['selectionDirection']; top: number }
  | undefined
onBeforeUpdate(() => {
  const box = document.activeElement
  held =
    box instanceof HTMLTextAreaElement && cardOf(box)
      ? { box, text: box.value, start: box.selectionStart, end: box.selectionEnd, way: box.selectionDirection, top: box.scrollTop }
      : undefined
})
onUpdated(() => {
  if (!held?.box.isConnected || held.box.disabled) return
  const { box, text: before, start, end, way, top } = held
  const lost = document.activeElement === document.body
  if (!lost && document.activeElement !== box) return
  if (lost) box.focus({ preventScroll: true })
  const same = box.value === before || box.value.startsWith(before.slice(0, end))
  const [from, to] = same ? [start, end] : [box.value.length, box.value.length]
  if (box.selectionStart !== from || box.selectionEnd !== to) box.setSelectionRange(from, to, way)
  if (box.scrollTop !== top) box.scrollTop = top
})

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
      <button v-if="d.editable" type="button" :aria-label="toggleName(d)" @click="toggle(d, $event)">{{ toggleLabel(d) }}</button>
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
    <p v-else class="draft-text plain" v-bind="textMark(d)">{{ text(d) }}</p>
    <div v-if="earlier(d) !== undefined" class="earlier-edit">
      <p class="field-label">Your edit to the previous version</p>
      <p class="draft-text plain">{{ earlier(d) }}</p>
      <button v-if="d.editable" type="button" :aria-label="`Restore Your Edit of ${d.name}`" :disabled="closed" @click="restore(d)">
        Restore
      </button>
    </div>
    <div class="draft-tools">
      <span class="counter" :class="{ over: d.limit !== undefined && draftLength(text(d)) > d.limit }">
        {{ d.limit !== undefined ? `${draftLength(text(d))} / ${d.limit}` : `${draftLength(text(d))} characters` }}
      </span>
      <button
        v-if="d.editable"
        type="button"
        :aria-label="`Reset to Agent Text of ${d.name}`"
        :disabled="closed"
        @click="emit('stage', resetDraft(staged, draftKey(d.id)))"
      >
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
