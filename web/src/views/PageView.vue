<script setup lang="ts">
import { ulid } from 'ulid'
import { type Component, computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { carryOver } from '../answer/carry'
import { forget, send, useOutbox } from '../answer/outbox'
import { buildAnswer } from '../answer/payloads'
import { clearStaged, fresh, hasChoices, loadStaged, saveStaged } from '../answer/staged'
import type { Marks, Staged } from '../answer/types'
import { ApiError } from '../api'
import { usePage } from '../live'
import Checks from '../pages/Checks.vue'
import Decisions from '../pages/Decisions.vue'
import Draft from '../pages/Draft.vue'
import Options from '../pages/Options.vue'
import PageHeader from '../pages/PageHeader.vue'
import Plan from '../pages/Plan.vue'
import ResultBox from '../pages/ResultBox.vue'
import Work from '../pages/Work.vue'
import { answerData, commonData, questionState, submitLabel } from '../pages/defaults'
import type { PageType } from '../types'

const route = useRoute()
const id = computed(() => String(route.params.id ?? ''))
const { page, newestVersion, reload, error } = usePage(id)
const outbox = useOutbox(id)

const BODIES: Partial<Record<PageType, Component>> = {
  options: Options,
  decisions: Decisions,
  plan: Plan,
  draft: Draft,
  checks: Checks,
  work: Work,
}

const body = computed(() => (page.value ? BODIES[page.value.page_type] : undefined))
/** The data of a page you answer with one Submit; undefined for the other types. */
const data = computed(() => (page.value ? answerData(page.value.page_type, page.value.data) : undefined))
const state = computed(() => questionState(page.value?.state))
const closed = computed(() => state.value.closed)
const result = computed(() => (data.value ? state.value.result : undefined))
const label = computed(() => (page.value ? submitLabel(page.value.page_type, commonData(page.value.data)) : ''))

const staged = ref<Staged>({ version: 0, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} })
const marks = ref<Marks>({})
/** Your edits to draft texts the agent has since changed, offered back with Restore. */
const earlierEdits = ref<Record<string, string>>({})
/** The page `staged` belongs to. */
const stagedFor = ref<string>()
/** What Submit found missing, or why the service refused. */
const problem = ref('')
/** What happened to the last answer you sent. */
const banner = ref('')

// Keep staged choices in step with the page: restore them when the page is
// first drawn, carry them over to each new version, and drop them once the
// page is closed.
watch(
  page,
  (p) => {
    const d = data.value
    if (!p || !d) return
    if (stagedFor.value !== p.id) {
      stagedFor.value = p.id
      staged.value = loadStaged(p.id) ?? fresh(d, p.version)
      marks.value = {}
      earlierEdits.value = {}
      problem.value = ''
      banner.value = ''
    }
    if (closed.value) {
      staged.value = fresh(d, p.version)
      clearStaged(p.id)
      return
    }
    if (staged.value.version !== p.version) {
      const carried = carryOver(staged.value, d, p.version)
      staged.value = carried.staged
      marks.value = carried.marks
      const kept = Object.entries(earlierEdits.value).filter(([key]) => Object.hasOwn(carried.staged.prints, key))
      earlierEdits.value = { ...Object.fromEntries(kept), ...carried.earlierEdits }
    }
  },
  { immediate: true },
)

// Saved on every change, so a reload or a crash keeps it.
watch(staged, (s) => {
  const pageId = stagedFor.value
  if (!pageId || pageId !== page.value?.id || closed.value) return
  if (hasChoices(s)) saveStaged(pageId, s)
  else clearStaged(pageId)
})

// A page that is gone keeps nothing.
watch(error, (err) => {
  if (err?.code === 'not_found') clearStaged(id.value)
})

/** An answer for this page that is being sent or waits to be tried again. */
const answerPending = computed(() =>
  outbox.value.some((i) => i.body.kind === 'answer' && (i.state === 'sending' || i.state === 'waiting')),
)
const notSentYet = computed(() => outbox.value.some((i) => i.body.kind === 'answer' && i.state === 'waiting'))
/** A newer version is known but not yet drawn. */
const behind = computed(() => !!page.value && page.value.version < newestVersion.value)
const canSubmit = computed(() => !!page.value && !closed.value && !behind.value && !answerPending.value)

function stage(s: Staged): void {
  staged.value = s
  problem.value = ''
}

function restored(key: string): void {
  const rest = { ...earlierEdits.value }
  delete rest[key]
  earlierEdits.value = rest
}

async function submit(): Promise<void> {
  const p = page.value
  const d = data.value
  if (!p || !d || !canSubmit.value) return
  problem.value = ''
  banner.value = ''
  const built = buildAnswer(p.page_type, d, staged.value)
  if (!built.ok) {
    problem.value = built.problem
    return
  }
  const version = p.version
  const clientId = ulid()
  const reply = await send({
    clientId,
    pageId: p.id,
    body: { kind: 'answer', version, client_id: clientId, data: built.payload },
  })
  forget(clientId)
  if (!(reply instanceof ApiError)) clearStaged(p.id)
  if (stagedFor.value !== p.id) return
  if (reply instanceof ApiError) {
    if (reply.code === 'stale_version') {
      // Nothing was stored: show the new version with your choices carried over.
      await reload()
      banner.value = 'The page changed before your answer was saved. Review the marked changes and submit again.'
    } else {
      problem.value = `Your answer wasn't saved (${reply.code}).`
    }
    return
  }
  const current = page.value ?? p
  staged.value = fresh(data.value ?? d, current.version)
  earlierEdits.value = {}
  banner.value =
    newestVersion.value > version
      ? `Your answer was saved for version ${version}; version ${newestVersion.value} has just arrived.`
      : 'Your answer was saved.'
}
</script>

<template>
  <p v-if="error?.code === 'not_found'" class="muted">This page doesn't exist, or no longer does.</p>
  <p v-else-if="error && !page" class="muted">The page couldn't be read ({{ error.code }}).</p>
  <p v-else-if="!page" class="muted">Loading…</p>
  <article v-else class="page">
    <PageHeader :page="page" />
    <ResultBox v-if="result" :result="result" />
    <p v-if="banner" class="banner" role="status">{{ banner }}</p>
    <component
      :is="body"
      v-if="body"
      :page="page"
      :staged="staged"
      :marks="marks"
      :closed="closed"
      v-bind="page.page_type === 'draft' ? { earlierEdits, onRestored: restored } : {}"
      @stage="stage"
    />
    <div v-if="data" class="submit-row">
      <button type="button" class="primary" :disabled="!canSubmit" @click="submit">{{ label }}</button>
      <span v-if="notSentYet" class="muted outbox-state">Not sent yet</span>
      <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
    </div>
  </article>
</template>
