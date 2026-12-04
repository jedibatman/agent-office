<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import type { PageWithAnswers } from '../types'
import QuestionCard from './QuestionCard.vue'
import { optionsData } from './defaults'
import { PAGE, questionKey, setNote } from './stage'

const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean }>()
const emit = defineEmits<{ stage: [s: Staged] }>()

const data = computed(() => optionsData(props.page.data))

function typeNote(e: Event): void {
  emit('stage', setNote(props.staged, PAGE, (e.target as HTMLTextAreaElement).value))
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
    @stage="emit('stage', $event)"
  />
  <div v-if="data.allowNote" class="card note">
    <label for="page-note" class="field-label">Note</label>
    <textarea id="page-note" :value="staged.notes[PAGE] ?? ''" :disabled="closed" rows="3" @input="typeNote"></textarea>
  </div>
</template>
