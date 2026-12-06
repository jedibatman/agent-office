<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import { useScopedId } from '../preview/scope'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import type { PageWithAnswers } from '../types'
import MarkTag from './MarkTag.vue'
import { decisionsData } from './defaults'
import { askKey, pick, setNote } from './stage'

// Decision cards: each proposed change with its choices and its own note.
const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean; submitted?: Staged }>()
const emit = defineEmits<{ stage: [s: Staged] }>()

const data = computed(() => decisionsData(props.page.data))
const scoped = useScopedId()

function typeNote(key: string, e: Event): void {
  emit('stage', setNote(props.staged, key, (e.target as HTMLTextAreaElement).value))
}
</script>

<template>
  <p v-if="data.asks.length === 0" class="muted">{{ data.emptyText ?? 'Nothing to decide right now.' }}</p>
  <section
    v-for="a in data.asks"
    :key="a.id"
    class="card ask"
    :class="marks[askKey(a.id)] ? `mark-${marks[askKey(a.id)]}` : undefined"
  >
    <div class="card-head">
      <h3><SafeLink :href="a.url">{{ a.name }}</SafeLink></h3>
      <span v-if="a.kind" class="tag">{{ a.kind }}</span>
      <MarkTag :mark="marks[askKey(a.id)]" />
    </div>
    <div class="field">
      <p class="field-label">Change</p>
      <Markdown :text="a.change" />
    </div>
    <div v-if="a.reason" class="field">
      <p class="field-label">Reason</p>
      <Markdown :text="a.reason" />
    </div>
    <div v-if="a.risk" class="field">
      <p class="field-label">Risk</p>
      <Markdown :text="a.risk" />
    </div>
    <fieldset class="choices inline" :disabled="closed">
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
