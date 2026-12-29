<script setup lang="ts">
import { computed, ref } from 'vue'
import { RouterLink } from 'vue-router'
import AgentDot from '../agent/AgentDot.vue'
import { useNow } from '../agent/indicator'
import { useOpenSession } from '../agent/openSession'
import CommentTools from '../comment/CommentTools.vue'
import { useComments } from '../comment/context'
import { isBlankText, summaryInfo } from '../comment/items'
import Icon from '../icons/Icon.vue'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import { ageText } from '../text/age'
import { shortDate } from '../text/format'
import type { PageWithAnswers } from '../types'
import MarkTag from './MarkTag.vue'
import { commonData, questionState } from './defaults'

// Title, who made it (owner label, agent indicator, age, and the control
// that opens the owner's session where there is one to open), the item it's
// for, Answer by, closed or being rewritten, the unattended request, status
// and summary: what every page shows, with its Message and Delete controls.
// While the page is being rewritten its status is in the view's banner
// instead (rewriting-state-and-sent-threads D12). `mark` is how a new
// version changed a plan's header.
const props = defineProps<{ page: PageWithAnswers; mark?: 'new' | 'changed' }>()
const emit = defineEmits<{
  delete: []
  /** Message was pressed: the view brings its message box into view and focuses it. */
  message: []
}>()

const data = computed(() => commonData(props.page.data))
const comments = useComments()
/** What the summary's icons call it; none for a blank one, which is no item. */
const summaryName = computed(() => {
  const { summary } = data.value
  return comments.on && summary && !isBlankText(summary) ? summaryInfo(summary).name : undefined
})
const state = computed(() => questionState(props.page.state))
const now = useNow()
const age = computed(() => ageText(props.page.updated_ms, now.value))
/** How many of the page's answers its session hasn't received yet: Held and Claimed. */
const undelivered = computed(() => props.page.answers.filter((a) => a.status === 'held' || a.status === 'claimed').length)
/** Why the last press opened nothing. */
const problem = ref('')
const {
  label: openLabel,
  withdrawn,
  onFocus,
  onBlur,
  open,
} = useOpenSession(
  () => props.page.id,
  () => props.page.owner.open_label,
  problem,
)
</script>

<template>
  <header class="page-head">
    <div class="head-row">
      <!-- Focusable by script only: focus lands here when a confirm step closes with its opener gone. -->
      <h1 tabindex="-1">{{ page.title }}</h1>
      <button type="button" class="message" @click="emit('message')"><Icon name="message" />Message</button>
      <button type="button" class="delete" @click="emit('delete')"><Icon name="delete" />Delete</button>
    </div>
    <p class="made-by">By {{ page.owner.label }} · <AgentDot :owner="page.owner" :undelivered="undelivered" /> · changed {{ age }}<template v-if="openLabel !== null"> · <button
      type="button"
      class="open-session"
      :aria-disabled="withdrawn ? 'true' : undefined"
      @focus="onFocus"
      @blur="onBlur"
      @click="open"
    ><Icon name="open" />{{ openLabel }}</button><span v-if="problem" class="problem open-problem" role="alert">{{ problem }}</span></template></p>
    <p v-if="data.item || data.expires || state.closed || state.rewriting || mark || page.unattended.requested" class="meta">
      <span v-if="state.closed" class="tag closed">Closed</span>
      <span v-else-if="state.rewriting" class="tag rewriting">Rewriting</span>
      <span v-if="page.unattended.requested" class="unattended-mark">
        <span class="tag unattended">Unattended reopen requested</span>
        <RouterLink v-if="!page.unattended.setting_on" class="off-hint" to="/settings">(off in Settings)</RouterLink>
      </span>
      <MarkTag :mark="mark" />
      <span v-if="data.item" class="item">For <SafeLink :href="data.item.url">{{ data.item.name }}</SafeLink></span>
      <span v-if="data.expires" class="expires">Answer by {{ shortDate(data.expires) }}</span>
    </p>
    <p v-if="state.status && !state.rewriting" class="status">{{ state.status }}</p>
    <div v-if="data.summary" class="summary-item" v-bind="comments.item({ kind: 'summary' })">
      <CommentTools v-if="summaryName !== undefined" :item="{ kind: 'summary' }" :name="summaryName" />
      <Markdown class="summary" :text="data.summary" v-bind="comments.part('summary')" />
    </div>
  </header>
</template>
