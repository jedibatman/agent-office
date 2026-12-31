<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { askInfo, nameOf } from '../comment/items'
import MockupThumb from '../mockups/MockupThumb.vue'
import { useMockupList } from '../mockups/scope'
import { useScopedId } from '../preview/scope'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import type { PageWithAnswers } from '../types'
import MarkTag from './MarkTag.vue'
import OptionCard from './OptionCard.vue'
import { decisionsData } from './defaults'
import type { NamedChoice, QuestionOption } from './shapes'
import { askKey, pick, setNote } from './stage'

// Decision cards: each proposed change with its mock-up's thumbnail, its
// choices and its own note. A yes or no (`ifRejected`) says why the agent
// recommends approving and what rejecting does; named choices are option
// cards, each with what it does. An ask with neither recommends nothing
// (separate-yes-no-from-choices).
const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean; submitted?: Staged }>()
const emit = defineEmits<{ stage: [s: Staged] }>()

const data = computed(() => decisionsData(props.page.data))
const scoped = useScopedId()
const comments = useComments()

/** Each ask's card, by the ask's id. */
const cards = new Map<string, Element>()
function keepCard(id: string, card: unknown): void {
  if (card instanceof Element) cards.set(id, card)
  else cards.delete(id)
}

/** Focus back from the full-size view: on the ask's thumbnail, or on its choices if the thumbnail can't take it. */
function focusAsk(id: string): void {
  const find = (selector: string) => cards.get(id)?.querySelector<HTMLElement>(selector)
  const target = find('.mockup-open:enabled') ?? find('.choices input:checked') ?? find('.choices input')
  target?.focus()
}

// The full-size view steps through the asks. It never decides: an ask has several choices, not one to pick.
const enlarge = useMockupList('asks', {
  items: () => data.value.asks.map(({ id, name, images = [] }) => ({ id, name, images })),
  pickable: () => false,
  picked: () => false,
  pick: () => undefined,
  closed: focusAsk,
})

/** A named choice as an option card draws it; its name is its id, as in an answer. */
function asOption({ name, effect, recommended, why }: NamedChoice): QuestionOption {
  return { id: name, name, summary: effect, pros: [], cons: [], recommended, why }
}

function typeNote(key: string, e: Event): void {
  emit('stage', setNote(props.staged, key, (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <p v-if="data.asks.length === 0" class="muted">{{ data.emptyText ?? 'Nothing to decide right now.' }}</p>
  <section
    v-for="a in data.asks"
    :key="a.id"
    :ref="(card) => keepCard(a.id, card)"
    class="card ask"
    :class="marks[askKey(a.id)] ? `mark-${marks[askKey(a.id)]}` : undefined"
    v-bind="comments.item({ kind: 'ask', id: a.id })"
  >
    <div class="card-head">
      <h3><SafeLink :href="a.url" v-bind="comments.part('name')">{{ a.name }}</SafeLink></h3>
      <span v-if="a.kind" class="tag">{{ a.kind }}</span>
      <MarkTag :mark="marks[askKey(a.id)]" />
      <CommentTools v-if="comments.on" :item="{ kind: 'ask', id: a.id }" :name="nameOf(a.name, () => askInfo(a))" />
    </div>
    <MockupThumb v-if="a.images" :name="a.name" :images="a.images" @open="enlarge(a.id)" />
    <div class="field">
      <p class="field-label">{{ a.named ? 'The Choice' : 'Change' }}</p>
      <Markdown :text="a.change" v-bind="comments.part('change')" />
    </div>
    <div v-if="a.reason" class="field">
      <p class="field-label">{{ a.ifRejected === undefined ? 'Reason' : 'Why I Recommend Approving' }}</p>
      <Markdown :text="a.reason" v-bind="comments.part('reason')" />
    </div>
    <div v-if="a.ifRejected" class="field">
      <p class="field-label">If You Reject</p>
      <Markdown :text="a.ifRejected" v-bind="comments.part('ifRejected')" />
    </div>
    <div v-if="a.risk" class="field">
      <p class="field-label">Risk</p>
      <Markdown :text="a.risk" v-bind="comments.part('risk')" />
    </div>
    <fieldset v-if="a.named" class="choices">
      <legend class="sr-only">Decision on {{ a.name }}</legend>
      <OptionCard
        v-for="c in a.named"
        :key="c.name"
        :option="asOption(c)"
        part-of="choices"
        kind="radio"
        :name="scoped(askKey(a.id))"
        :checked="staged.values[askKey(a.id)] === c.name"
        :sent="submitted?.values[askKey(a.id)] === c.name"
        :sent-id="scoped(`${askKey(a.id)}:submitted`)"
        :disabled="closed"
        @pick="emit('stage', pick(staged, askKey(a.id), c.name))"
      />
    </fieldset>
    <fieldset v-else class="choices inline" :disabled="closed">
      <legend class="sr-only">Decision on {{ a.name }}</legend>
      <template v-for="(c, i) in a.choices" :key="i">
        <label class="choice" :class="{ picked: staged.values[askKey(a.id)] === c }">
          <input
            type="radio"
            :name="scoped(askKey(a.id))"
            :checked="staged.values[askKey(a.id)] === c"
            :aria-describedby="submitted?.values[askKey(a.id)] === c ? scoped(`${askKey(a.id)}:submitted`) : undefined"
            @change="emit('stage', pick(staged, askKey(a.id), c))"
          />
          {{ c }}
          <span v-if="a.ifRejected !== undefined && c === 'Approve'" class="tag recommended">Recommended</span>
        </label>
        <span
          v-if="submitted?.values[askKey(a.id)] === c"
          :id="scoped(`${askKey(a.id)}:submitted`)"
          class="tag submitted"
        >Submitted</span>
      </template>
    </fieldset>
    <textarea
      :aria-label="`Note on ${a.name}`"
      :placeholder="data.notePlaceholder ?? 'Note (optional)'"
      :value="staged.notes[askKey(a.id)] ?? ''"
      :disabled="closed"
      rows="2"
      @input="typeNote(askKey(a.id), $event)"
    ></textarea>
  </section>
</template>
