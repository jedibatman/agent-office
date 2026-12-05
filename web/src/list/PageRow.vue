<script setup lang="ts">
import { computed, ref } from 'vue'
import { RouterLink } from 'vue-router'
import AgentDot from '../agent/AgentDot.vue'
import { useNow } from '../agent/indicator'
import { ApiError, api } from '../api'
import { ageText } from '../text/age'
import type { OwnerStatus, PageSummary, PinReply } from '../types'

// One page in a list, one line high: its title (cut short on screen, whole
// for assistive technology), type, Waiting or Closed, owner, agent, age and
// Pinned, with Pin (or Unpin) and Delete. A `gone` row's page was deleted
// while the list was held: it is greyed and can't be used. It turns inert
// only once focus is outside it, since making a focused row inert would
// drop focus to the page body.
const props = defineProps<{ page: PageSummary; owner?: OwnerStatus; waiting: boolean; gone: boolean }>()
const emit = defineEmits<{
  /** Delete was pressed: the list opens the confirm step for this page. */
  delete: []
  /** A pin or unpin was stored. */
  acted: [act: { id: string; pinned: boolean }]
}>()

const now = useNow()
const age = computed(() => ageText(props.page.updated_ms, now.value))
const pinned = computed(() => props.page.pinned_ms !== null)
const label = computed(() => props.owner?.label ?? props.page.session.slice(0, 8))
const pinning = ref(false)
const problem = ref('')
const focused = ref(false)

function onFocusOut(e: FocusEvent): void {
  const li = e.currentTarget as HTMLElement
  if (!(e.relatedTarget instanceof Node && li.contains(e.relatedTarget))) focused.value = false
}

/** A gone row's link and buttons do nothing while focus keeps it from being inert. */
function blockIfGone(e: Event): void {
  if (!props.gone) return
  e.preventDefault()
  e.stopPropagation()
}

/** Pins or unpins the page; every tab follows from the event. */
async function togglePin(): Promise<void> {
  if (pinning.value) return
  const id = props.page.id
  const on = !pinned.value
  pinning.value = true
  problem.value = ''
  try {
    await api<PinReply>('PUT', `/api/pages/${encodeURIComponent(id)}/pin`, { pinned: on })
    emit('acted', { id, pinned: on })
  } catch (e) {
    problem.value = `Not ${on ? 'pinned' : 'unpinned'} (${e instanceof ApiError ? e.code : 'network'})`
  } finally {
    pinning.value = false
  }
}
</script>

<template>
  <li
    class="row"
    :class="{ gone, waiting }"
    :inert="gone && !focused"
    @focusin="focused = true"
    @focusout="onFocusOut"
    @click.capture="blockIfGone"
  >
    <RouterLink
      class="row-title"
      data-role="link"
      :to="{ name: 'page', params: { id: page.id } }"
      :aria-label="page.title"
      :aria-disabled="gone ? 'true' : undefined"
    >{{ page.title }}</RouterLink>
    <span class="tag">{{ page.page_type }}</span>
    <span v-if="waiting" class="tag waiting">Waiting</span>
    <span v-else-if="page.closed" class="tag closed">Closed</span>
    <span class="row-owner" :title="page.session.slice(0, 8)">{{ label }}</span>
    <span class="row-agent"><AgentDot v-if="owner" :owner="owner" /></span>
    <span class="row-age">{{ age }}</span>
    <span v-if="pinned" class="tag pinned">Pinned</span>
    <span v-if="problem" class="problem row-problem" role="alert">{{ problem }}</span>
    <span class="row-actions">
      <button type="button" data-role="pin" :aria-disabled="gone ? 'true' : undefined" :aria-label="`${pinned ? 'Unpin' : 'Pin'} ${page.title}`" @click="togglePin">
        {{ pinned ? 'Unpin' : 'Pin' }}
      </button>
      <button type="button" data-role="delete" :aria-disabled="gone ? 'true' : undefined" :aria-label="`Delete ${page.title}`" @click="emit('delete')">Delete</button>
    </span>
  </li>
</template>
