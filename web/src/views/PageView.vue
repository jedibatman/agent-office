<script setup lang="ts">
import { type Component, computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import type { Marks, Staged } from '../answer/types'
import { usePage } from '../live'
import Checks from '../pages/Checks.vue'
import Decisions from '../pages/Decisions.vue'
import Draft from '../pages/Draft.vue'
import Options from '../pages/Options.vue'
import PageHeader from '../pages/PageHeader.vue'
import Plan from '../pages/Plan.vue'
import ResultBox from '../pages/ResultBox.vue'
import Work from '../pages/Work.vue'
import { commonData, questionState, submitLabel } from '../pages/defaults'
import type { PageType } from '../types'

const route = useRoute()
const id = computed(() => String(route.params.id ?? ''))
const { page, error } = usePage(id)

const BODIES: Partial<Record<PageType, Component>> = {
  options: Options,
  decisions: Decisions,
  plan: Plan,
  draft: Draft,
  checks: Checks,
  work: Work,
}
/** The types you answer with one Submit. */
const QUESTION_TYPES: PageType[] = ['options', 'decisions', 'plan', 'draft']

function blank(version: number): Staged {
  return { version, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }
}

const staged = ref<Staged>(blank(0))
const marks = ref<Marks>({})
watch(
  () => page.value?.id,
  () => {
    staged.value = blank(page.value?.version ?? 0)
    marks.value = {}
  },
)

const body = computed(() => (page.value ? BODIES[page.value.page_type] : undefined))
const questionPage = computed(() => !!page.value && QUESTION_TYPES.includes(page.value.page_type))
const state = computed(() => questionState(page.value?.state))
const closed = computed(() => state.value.closed)
const result = computed(() => (questionPage.value ? state.value.result : undefined))
const label = computed(() => (page.value ? submitLabel(page.value.page_type, commonData(page.value.data)) : ''))

function stage(s: Staged): void {
  staged.value = s
}
</script>

<template>
  <p v-if="error?.code === 'not_found'" class="muted">This page doesn't exist, or no longer does.</p>
  <p v-else-if="error && !page" class="muted">The page couldn't be read ({{ error.code }}).</p>
  <p v-else-if="!page" class="muted">Loading…</p>
  <article v-else class="page">
    <PageHeader :page="page" />
    <ResultBox v-if="result" :result="result" />
    <component :is="body" v-if="body" :page="page" :staged="staged" :marks="marks" :closed="closed" @stage="stage" />
    <div v-if="questionPage" class="submit-row">
      <button type="button" class="primary" :disabled="closed">{{ label }}</button>
    </div>
  </article>
</template>
