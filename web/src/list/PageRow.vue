<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { RouterLink } from 'vue-router'
import AgentDot from '../agent/AgentDot.vue'
import { useNow } from '../agent/indicator'
import { ApiError, api } from '../api'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import { PAGE_TYPE_ICONS, pageTypeName } from '../icons/map'
import PageCard from '../preview/PageCard.vue'
import { useRowCard } from '../preview/rowCard'
import { ageText } from '../text/age'
import type { OwnerStatus, PageSummary, PinReply } from '../types'

// One page in a list table, one line high, a cell per column (design.md
// D6): the type as a named icon, the title (cut short on screen, whole for
// assistive technology), owner, Waiting or Closed, the agent as a named
// dot, age, a Pin toggle whose pressed state says pinned, and Delete. Each
// icon cell is its tooltip's anchor, so the whole cell answers the pointer
// and no clipping cell sits around the tip. A `gone` row's page was
// deleted while the list was held: it is greyed and can't be used. It
// turns inert only once focus is outside it and its page card is shut,
// since making a focused row inert would drop focus to the page body, and
// the card, drawn inside the row, must still say the page was deleted and
// close. The row's page card opens on the person's rest, focus or click
// (`rowCard.ts`) and lives in the title cell.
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
const typeName = computed(() => pageTypeName(props.page.page_type))
const pinning = ref(false)
const problem = ref('')
const focused = ref(false)
const rowEl = ref<HTMLElement>()
const titleCell = ref<HTMLElement>()
const titleLink = ref<{ $el: HTMLElement }>()
const card = useRowCard(rowEl, () => titleLink.value?.$el)
const cardOpen = card.open
const cardPinned = card.pinned
/** The card's id, unique on the page: the title link names it while it shows. */
const cardId = `page-card-${useId()}`

function onFocusOut(e: FocusEvent): void {
  const row = e.currentTarget as HTMLElement
  if (!(e.relatedTarget instanceof Node && row.contains(e.relatedTarget))) focused.value = false
  card.onFocusOut(e)
}

/** A gone row's link and buttons do nothing while focus or its card keeps it from being inert. */
function blockIfGone(e: Event): void {
  if (!props.gone) return
  // The card's own controls (its Close) still work.
  if (e.target instanceof Element && e.target.closest('.page-card')) return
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
  <div
    ref="rowEl"
    class="row"
    role="row"
    :class="{ gone, waiting }"
    :inert="gone && !focused && !cardOpen"
    @focusin="focused = true"
    @focusout="onFocusOut"
    @click.capture="blockIfGone"
    @click="card.onClick"
    @pointerover="card.onPointerOver"
    @pointermove="card.onPointerMove"
    @pointerleave="card.onPointerLeave"
  >
    <Tip role="cell" class="row-type" :text="typeName"><Icon :name="PAGE_TYPE_ICONS[page.page_type]" :label="typeName" /></Tip>
    <span ref="titleCell" role="cell" class="row-page">
      <RouterLink
        ref="titleLink"
        class="row-title"
        data-role="link"
        :to="{ name: 'page', params: { id: page.id } }"
        :aria-label="page.title"
        :aria-disabled="gone ? 'true' : undefined"
        :aria-details="cardOpen ? cardId : undefined"
        @focus="card.onTitleFocus"
      >{{ page.title }}</RouterLink>
      <span v-if="problem" class="problem row-problem" role="alert">{{ problem }}</span>
      <PageCard
        v-if="cardOpen && titleCell"
        :page="page"
        :owner="owner"
        :waiting="waiting"
        :gone="gone"
        :pinned="cardPinned"
        :id="cardId"
        :anchor="titleCell"
        @close="card.dismiss"
      />
    </span>
    <span role="cell" class="row-owner" :title="page.session.slice(0, 8)">{{ label }}</span>
    <span role="cell" class="row-state">
      <span v-if="waiting" class="tag waiting">Waiting</span>
      <span v-else-if="page.closed" class="tag closed">Closed</span>
    </span>
    <AgentDot v-if="owner" role="cell" class="row-agent" :owner="owner" bare />
    <span v-else role="cell" class="row-agent"></span>
    <span role="cell" class="row-age">{{ age }}</span>
    <Tip role="cell" class="row-pin" text="Pin">
      <button
        type="button"
        class="icon-button"
        data-role="pin"
        :aria-pressed="pinned ? 'true' : 'false'"
        :aria-disabled="gone ? 'true' : undefined"
        :aria-label="`Pin ${page.title}`"
        @click="togglePin"
      >
        <Icon name="pin" />
      </button>
    </Tip>
    <Tip role="cell" class="row-delete" text="Delete">
      <button
        type="button"
        class="icon-button"
        data-role="delete"
        :aria-disabled="gone ? 'true' : undefined"
        :aria-label="`Delete ${page.title}`"
        @click="emit('delete')"
      >
        <Icon name="delete" />
      </button>
    </Tip>
  </div>
</template>
