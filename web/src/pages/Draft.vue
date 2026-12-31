<script setup lang="ts">
import { computed, nextTick, onBeforeUpdate, onUpdated, reactive, watch } from 'vue'
import type { EarlierEdit, EarlierEdits } from '../answer/earlier'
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
// becoming read-only open or close it, never a new version, nor the lock on
// a page being rewritten, which only disables it. Each has a character
// counter, Reset to Agent Text when editable, Approve, Change or Skip, and a
// note once Change is picked. The verdict the agent recommends has the
// Recommended tag inside it, and the draft's why says it argues for that.
// After a new version changed a draft's agent text, your edit of the old
// text is an earlier edit (`earlierEdits`, never staged). A draft with any
// has two tabs, itself and the list of them, each with Restore, which swaps
// it with what you have typed since (fix-lost-draft-edits D1, D3). The verdict
// is on the Draft tab only, so you never approve a text the list hides (D6).
const props = defineProps<{
  page: PageWithAnswers
  staged: Staged
  marks: Marks
  closed: boolean
  /** Closed only while the agent rewrites the page: an open box stays open, disabled. */
  rewriting?: boolean
  earlierEdits?: EarlierEdits
  /** Your answer to the version shown: its picks are tagged. */
  submitted?: Staged
  /** Your stored work is still being checked: `staged` is empty until it has been. */
  restoring?: boolean
}>()
const emit = defineEmits<{ stage: [s: Staged]; restored: [key: string, edit: EarlierEdit, typed: string | undefined] }>()

const data = computed(() => draftData(props.page.data))
const scoped = useScopedId()
const comments = useComments()

/** Drafts showing their text box: this tab's view only, never staged. */
const editing = reactive(new Set<string>())
/** Drafts showing their earlier edits: likewise. */
const listing = reactive(new Set<string>())

const VERDICTS = [
  { value: 'approve', label: 'Approve' },
  { value: 'change', label: 'Change' },
  { value: 'skip', label: 'Skip' },
]
const WHY_LABELS = { approve: 'Why I Recommend Approving', skip: 'Why I Recommend Skipping' }

/** The text on screen: your edit, or the agent's, which is all a fixed draft has. */
const text = (d: Draft) => (d.editable ? props.staged.drafts[draftKey(d.id)]?.text : undefined) ?? d.text
/** Whether that text is yours, sent or not, rather than the agent's. */
const edited = (d: Draft) => text(d) !== d.text
/** Marks the text for comments only while it is the agent's. */
const textMark = (d: Draft) => (edited(d) ? {} : comments.part('text'))
const showsBox = (d: Draft) => d.editable && editing.has(d.id)
const toggleLabel = (d: Draft) => (!editing.has(d.id) ? 'Edit Text' : draftIsMarkdown(d) ? 'Show Rendered' : 'Show Text')
/** The button's name for a screen reader: its words, and whose text. */
const toggleName = (d: Draft) => `${toggleLabel(d)}${toggleLabel(d) === 'Show Rendered' ? ' Text' : ''} of ${d.name}`

/** Whether a draft holds an edit you haven't sent: not the one in your answer, nor one picked again from an earlier answer. */
function unsent(d: Draft): boolean {
  const sent = props.submitted?.drafts[draftKey(d.id)]?.text
  return props.staged.prefilledFrom === undefined && edited(d) && text(d) !== sent
}

// How the drafts of a page start, once your stored work is on the form. A
// box opened while that was being checked stays open.
watch(
  [() => `${props.page.id}:${props.page.created_ms}`, () => props.restoring],
  ([page, restoring], [before]) => {
    if (page !== before) {
      editing.clear()
      listing.clear()
    }
    if (restoring || props.closed) return
    for (const d of data.value.drafts) if (unsent(d)) editing.add(d.id)
  },
  { immediate: true },
)

const cardOf = (el: Element | null) => el?.closest<HTMLElement>('.draft')

// A form that becomes read-only shows every draft as text. Focus that was in
// a box goes to the button that opens it, without scrolling. A page being
// rewritten is only locked for a while, so its boxes stay as they are.
watch(
  () => props.closed && !props.rewriting,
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
  listing.delete(d.id)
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

const earlier = (d: Draft): EarlierEdit[] => props.earlierEdits?.[draftKey(d.id)] ?? []
const lists = (d: Draft) => listing.has(d.id) && earlier(d).length > 0
const tabId = (d: Draft, tab: 'draft' | 'earlier') => scoped(`${draftKey(d.id)}:${tab}-tab`)

/** Opens one of a draft's tabs; a list of one shows its edit at once. */
async function openTab(d: Draft, tab: 'draft' | 'earlier', card: HTMLElement | null | undefined): Promise<void> {
  if (tab === 'draft') listing.delete(d.id)
  else listing.add(d.id)
  await nextTick()
  const edits = card?.querySelectorAll<HTMLDetailsElement>('.earlier-edit')
  if (edits?.length === 1) edits[0]!.open = true
}

/** The arrow keys, Home and End move between the two tabs, opening the one they reach. */
function tabKey(d: Draft, e: KeyboardEvent): void {
  if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || !['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) return
  e.preventDefault()
  const tab = e.key === 'Home' || (e.key !== 'End' && lists(d)) ? 'draft' : 'earlier'
  void openTab(d, tab, cardOf(e.currentTarget as HTMLElement))
  document.getElementById(tabId(d, tab))?.focus()
}

/** Puts focus on a draft's text box, or on the button that opens it. */
function focusDraft(card: HTMLElement | null | undefined): void {
  const to = card?.querySelector<HTMLElement>('.draft-editor:not(:disabled)') ?? card?.querySelector<HTMLElement>('.draft-title > button')
  to?.focus({ preventScroll: true })
}

// Once a draft has no earlier edits left its tabs go, and one set aside
// later doesn't open the list by itself. Focus that was in there goes to the draft.
watch(
  () => data.value.drafts.filter((d) => earlier(d).length > 0).map((d) => d.id),
  (now) => {
    for (const id of listing) if (!now.includes(id)) listing.delete(id)
    const at = document.activeElement
    if (!at?.closest('.draft-tabs, .earlier-edit')) return
    const card = cardOf(at)
    void nextTick(() => {
      if (!at.isConnected) focusDraft(card)
    })
  },
)

/** Puts an earlier edit back as an edit of the current agent text, in place of what you have typed since. */
async function restore(d: Draft, edit: EarlierEdit, e: Event): Promise<void> {
  const card = cardOf(e.currentTarget as HTMLElement)
  const typed = edited(d) ? text(d) : undefined
  emit('stage', setDraftText(props.staged, draftKey(d.id), edit.text, d.text))
  emit('restored', draftKey(d.id), edit, typed)
  listing.delete(d.id)
  await nextTick()
  focusDraft(card)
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
      <span v-if="edited(d)" class="tag edited">Edited</span>
      <MarkTag :mark="marks[draftKey(d.id)]" />
      <CommentTools v-if="comments.on" :item="{ kind: 'draft', id: d.id }" :name="nameOf(d.name, () => draftInfo(d))" />
    </div>
    <div class="draft-title">
      <h3><SafeLink :href="d.url" v-bind="comments.part('name')">{{ d.name }}</SafeLink></h3>
      <button v-if="d.editable" type="button" :aria-label="toggleName(d)" @click="toggle(d, $event)">{{ toggleLabel(d) }}</button>
    </div>
    <p v-if="d.why && d.recommend" class="field-label">{{ WHY_LABELS[d.recommend] }}</p>
    <Markdown v-if="d.why" class="why" :text="d.why" v-bind="comments.part('why')" />
    <div v-if="earlier(d).length > 0" class="draft-tabs" role="tablist" :aria-label="`Views of ${d.name}`" @keydown="tabKey(d, $event)">
      <button
        v-for="tab in (['draft', 'earlier'] as const)"
        :id="tabId(d, tab)"
        :key="tab"
        type="button"
        role="tab"
        :aria-selected="(tab === 'earlier') === lists(d)"
        :aria-controls="scoped(`${draftKey(d.id)}:panel`)"
        :tabindex="(tab === 'earlier') === lists(d) ? 0 : -1"
        @click="openTab(d, tab, cardOf($event.currentTarget as HTMLElement))"
      >
        {{ tab === 'draft' ? 'Draft' : `Earlier Edits (${earlier(d).length})` }}
      </button>
    </div>
    <!-- Always there, so a text box you are typing in stays the same one when the tabs appear. -->
    <div
      :id="scoped(`${draftKey(d.id)}:panel`)"
      :role="earlier(d).length > 0 ? 'tabpanel' : undefined"
      :aria-labelledby="earlier(d).length > 0 ? tabId(d, lists(d) ? 'earlier' : 'draft') : undefined"
    >
      <template v-if="lists(d)">
        <details v-for="(e, i) in earlier(d)" :key="e.text" class="earlier-edit">
          <summary :id="scoped(`${draftKey(d.id)}:earlier-${i}`)">
            <span>Your edit to version {{ e.version }}</span>
            <span class="earlier-start">{{ e.text.trim().split('\n', 1)[0] }}</span>
          </summary>
          <p class="draft-text plain">{{ e.text }}</p>
          <button
            v-if="d.editable"
            type="button"
            :aria-label="`Restore Your Edit to Version ${e.version} of ${d.name}`"
            :aria-describedby="scoped(`${draftKey(d.id)}:earlier-${i}`)"
            :disabled="closed"
            @click="restore(d, e, $event)"
          >
            Restore
          </button>
        </details>
      </template>
      <template v-else>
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
              <span v-if="v.value === d.recommend" class="tag recommended">Recommended</span>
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
      </template>
    </div>
  </section>
</template>
