<script setup lang="ts">
import { computed } from 'vue'
import type { Marks, Staged } from '../answer/types'
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { isStepId, nameOf, stepInfo } from '../comment/items'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import { shortTime } from '../text/format'
import type { PageWithAnswers } from '../types'
import { checksState } from './defaults'
import type { Step, StepState } from './shapes'

// The pass count and each step with its state, in the agent's order.
const props = defineProps<{ page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean }>()
defineEmits<{ stage: [s: Staged] }>()

const state = computed(() => checksState(props.page.state))
const comments = useComments()

/** Steps named in `order` first, then any others. */
const steps = computed<[string, Step][]>(() => {
  const all = state.value.steps
  const keys = [...new Set([...state.value.order.filter((k) => Object.hasOwn(all, k)), ...Object.keys(all)])]
  return keys.map((k) => [k, all[k] as Step])
})
const passed = computed(() => steps.value.filter(([, s]) => s.state === 'pass').length)

const LABELS: Record<StepState, string> = {
  pending: 'Pending',
  running: 'Running',
  pass: 'Pass',
  fail: 'Fail',
  skipped: 'Skipped',
}
</script>

<template>
  <section class="card checks">
    <p class="pass-count">{{ passed }} of {{ steps.length }} passed</p>
    <p v-if="state.updated" class="muted">Updated {{ shortTime(state.updated) }}</p>
    <ol v-if="steps.length > 0" class="steps">
      <li
        v-for="[key, s] in steps"
        :key="key"
        class="step"
        :class="`state-${s.state}`"
        v-bind="comments.item({ kind: 'step', id: key })"
      >
        <CommentTools
          v-if="comments.on && isStepId(key)"
          :item="{ kind: 'step', id: key }"
          :name="nameOf(s.name, () => stepInfo(key, s))"
        />
        <span class="tag step-state">{{ LABELS[s.state] }}</span>
        <SafeLink class="step-name" :href="s.url" v-bind="comments.part('name')">{{ s.name }}</SafeLink>
        <Markdown v-if="s.detail" class="step-detail" :text="s.detail" v-bind="comments.part('detail')" />
      </li>
    </ol>
  </section>
</template>
