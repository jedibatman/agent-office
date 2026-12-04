<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { Markdown } from '../text/Markdown'
import { SafeLink } from '../text/SafeLink'
import { shortDate } from '../text/format'
import type { PageWithAnswers } from '../types'
import MarkTag from './MarkTag.vue'
import { commonData, questionState } from './defaults'

// Title, the item it's for, Answer by, closed, the unattended request,
// status and summary: what every page shows, with its Delete control.
// `mark` is how a new version changed a plan's header.
const props = defineProps<{ page: PageWithAnswers; mark?: 'new' | 'changed' }>()
const emit = defineEmits<{ delete: [] }>()

const data = computed(() => commonData(props.page.data))
const state = computed(() => questionState(props.page.state))
</script>

<template>
  <header class="page-head">
    <div class="head-row">
      <h1>{{ page.title }}</h1>
      <button type="button" class="delete" @click="emit('delete')">Delete</button>
    </div>
    <p v-if="data.item || data.expires || state.closed || mark || page.unattended.requested" class="meta">
      <span v-if="state.closed" class="tag closed">Closed</span>
      <span v-if="page.unattended.requested" class="unattended-mark">
        <span class="tag unattended">Unattended reopen requested</span>
        <RouterLink v-if="!page.unattended.setting_on" class="off-hint" to="/settings">(off in Settings)</RouterLink>
      </span>
      <MarkTag :mark="mark" />
      <span v-if="data.item" class="item">For <SafeLink :href="data.item.url">{{ data.item.name }}</SafeLink></span>
      <span v-if="data.expires" class="expires">Answer by {{ shortDate(data.expires) }}</span>
    </p>
    <p v-if="state.status" class="status">{{ state.status }}</p>
    <Markdown v-if="data.summary" class="summary" :text="data.summary" />
  </header>
</template>
