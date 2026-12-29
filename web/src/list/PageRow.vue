<script setup lang="ts">
import { ref, useId } from 'vue'
import { RouterLink } from 'vue-router'
import AgentDot from '../agent/AgentDot.vue'
import { useOpenSession } from '../agent/openSession'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import { PAGE_TYPE_ICONS } from '../icons/map'
import PageCard from '../preview/PageCard.vue'
import { useRowCard } from '../preview/rowCard'
import type { OwnerStatus, PageSummary } from '../types'
import { type PinAct, useListedPage } from './listedPage'

// One page in a list table, one line high (stacked in a narrow window,
// fix-narrow-nav D7), a cell per column (add-visual-identity D6): the type as
// a named icon, the title (cut short on screen, whole for assistive
// technology), owner, Waiting, Closed or Rewriting, the agent as a named mark,
// age, a button that opens the owner's session (its cell is empty where there
// is none to open), a Pin toggle whose pressed state says pinned, and Delete. Each
// icon cell is its tooltip's anchor, so the whole cell answers the pointer and
// no clipping cell sits around the tip. A `gone` row's page was deleted while
// the list was held: it is greyed and can't be used. It turns inert only once
// focus is outside it and its page card is shut, since making a focused row
// inert would drop focus to the page body, and the card, drawn inside the row,
// must still say the page was deleted and close. The row's page card opens on
// the person's rest, focus or click (`rowCard.ts`) and lives in the title
// cell. The fields, Pin and the gone guard are shared with the card grid's
// tile (`listedPage.ts`).
const props = defineProps<{ page: PageSummary; owner?: OwnerStatus; waiting: boolean; gone: boolean }>()
const emit = defineEmits<{
  /** Delete was pressed: the list opens the confirm step for this page. */
  delete: []
  /** A pin or unpin was stored. */
  acted: [act: PinAct]
}>()

const { age, pinned, label, typeName, problem, focused, onFocusIn, blockIfGone, togglePin, ...listed } = useListedPage(
  props,
  (act) => emit('acted', act),
)
const {
  label: openLabel,
  withdrawn,
  onFocus,
  onBlur,
  open,
} = useOpenSession(
  () => props.page.id,
  () => props.owner?.open_label,
  problem,
)
const rowEl = ref<HTMLElement>()
const titleCell = ref<HTMLElement>()
const titleLink = ref<{ $el: HTMLElement }>()
const card = useRowCard(rowEl, () => titleLink.value?.$el)
const cardOpen = card.open
const cardPinned = card.pinned
/** The card's id, unique on the page: the title link names it while it shows. */
const cardId = `page-card-${useId()}`

function onFocusOut(e: FocusEvent): void {
  listed.onFocusOut(e)
  card.onFocusOut(e)
}
</script>

<template>
  <div
    ref="rowEl"
    class="row"
    role="row"
    :class="{ gone, waiting }"
    :inert="gone && !focused && !cardOpen"
    @focusin="onFocusIn"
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
      <span v-else-if="page.rewriting" class="tag rewriting">Rewriting</span>
    </span>
    <AgentDot v-if="owner" role="cell" class="row-agent" :owner="owner" :undelivered="page.held + page.claimed" :closed="page.closed" bare />
    <span v-else role="cell" class="row-agent"></span>
    <span role="cell" class="row-age">{{ age }}</span>
    <Tip v-if="openLabel" role="cell" class="row-open" :text="openLabel">
      <button
        type="button"
        class="icon-button"
        data-role="open"
        :aria-disabled="gone || withdrawn ? 'true' : undefined"
        :aria-label="`${openLabel}: ${page.title}`"
        @focus="onFocus"
        @blur="onBlur"
        @click="open"
      >
        <Icon name="open" />
      </button>
    </Tip>
    <span v-else role="cell" class="row-open"></span>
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
