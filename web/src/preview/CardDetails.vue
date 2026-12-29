<script setup lang="ts">
import { computed, toRef } from 'vue'
import AgentMark from '../agent/AgentMark.vue'
import { INDICATOR_NAMES, INDICATOR_WORDS, indicatorState, pageIndicator, useNow } from '../agent/indicator'
import { usePagePreview } from '../data/usePagePreview'
import Icon from '../icons/Icon.vue'
import { PAGE_TYPE_ICONS } from '../icons/map'
import { ageText } from '../text/age'
import type { OwnerStatus, PageSummary } from '../types'
import PagePreview from './PagePreview.vue'

// What a page card says (add-visual-identity D7), shared by the list's card
// and the finder's preview pane: type, title, state, owner, agent state and
// last activity, changed age, undelivered answers, pinned, and the live
// preview. It reads the page through the page store and follows it live; until
// the read lands, and if it fails, the listing's summary stands in. Live
// changes only change its text.
const props = defineProps<{
  page: PageSummary
  owner?: OwnerStatus
  /** The listing says the page waits on you. */
  waiting: boolean
  /** The listing no longer has the page. */
  gone?: boolean
}>()
defineSlots<{ actions?(): unknown }>()

const entry = usePagePreview(toRef(() => props.page.id))
const preview = computed(() => entry.value?.preview)
const owner = computed(() => preview.value?.owner ?? props.owner)
const now = useNow(() => (owner.value ? [owner.value] : []))

/** The freshest of the two: the store's read, else the listing's summary. */
const shown = computed(() => preview.value ?? props.page)
const deleted = computed(() => !!props.gone || !!entry.value?.gone)
/** Rewriting before Waiting: a page being rewritten isn't waiting, and its read may be newer than the listing. */
const state = computed(() =>
  shown.value.closed ? 'Closed' : shown.value.rewriting ? 'Rewriting' : props.waiting ? 'Waiting' : 'Open',
)
/** Held and Claimed: what the owner's session hasn't received yet. */
const undeliveredCount = computed(() => shown.value.held + shown.value.claimed)
const agent = computed(() => {
  const o = owner.value
  if (!o) return undefined
  // Closed or not, the card says when nothing listens: only the lists leave it out.
  const s = pageIndicator(indicatorState(o, now.value), { undelivered: undeliveredCount.value })
  if (s === 'running') return { state: s, line: INDICATOR_NAMES.running }
  const hook = o.last_hook_ms === null ? '' : ` · last hook ${ageText(o.last_hook_ms, now.value)}`
  return { state: s, line: `${INDICATOR_WORDS[s]}${hook}` }
})
/** The type's own name: "Options", "Report". */
const typeName = computed(() => `${shown.value.page_type.charAt(0).toUpperCase()}${shown.value.page_type.slice(1)}`)
const undelivered = computed(() => {
  const n = undeliveredCount.value
  return n === 0 ? '' : `${n} ${n === 1 ? 'answer' : 'answers'} not yet delivered`
})
</script>

<template>
  <div class="card-details">
    <div class="card-head">
      <span class="card-type"><Icon :name="PAGE_TYPE_ICONS[shown.page_type]" />{{ typeName }}</span>
      <slot name="actions" />
    </div>
    <p class="card-title">{{ shown.title }}</p>
    <p v-if="deleted" class="card-deleted">This page was deleted</p>
    <dl class="card-facts">
      <div>
        <dt>State</dt>
        <dd>
          <span v-if="state === 'Open'">Open</span>
          <span v-else class="tag" :class="state.toLowerCase()">{{ state }}</span>
        </dd>
      </div>
      <div>
        <dt>Repo</dt>
        <dd>{{ owner?.label ?? shown.session.slice(0, 8) }}</dd>
      </div>
      <div v-if="agent">
        <dt>Agent</dt>
        <dd>
          <span class="agent-dot" :class="agent.state"><AgentMark :state="agent.state" />{{ agent.line }}</span>
        </dd>
      </div>
      <div>
        <dt>Changed</dt>
        <dd>{{ ageText(shown.updated_ms, now) }}</dd>
      </div>
      <div v-if="undelivered">
        <dt>Answers</dt>
        <dd>{{ undelivered }}</dd>
      </div>
      <div v-if="shown.pinned_ms !== null">
        <dt>Pin</dt>
        <dd>Pinned</dd>
      </div>
    </dl>
    <PagePreview v-if="!deleted || preview" :preview="preview" :failed="!!entry?.error" />
  </div>
</template>
