<script setup lang="ts">
import { computed, ref } from 'vue'
import { RouterLink } from 'vue-router'
import AgentDot from '../agent/AgentDot.vue'
import { useOpenSession } from '../agent/openSession'
import type { PreviewEntry } from '../data/pageStore'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import { PAGE_TYPE_ICONS } from '../icons/map'
import PagePreview from '../preview/PagePreview.vue'
import PreviewSkeleton from '../preview/PreviewSkeleton.vue'
import type { OwnerStatus, PageSummary } from '../types'
import { type PinAct, useListedPage } from './listedPage'
import { useNearScreen } from './nearScreen'

// One page in the card grid (add-card-layout D3, D6), a list item: its live
// preview, the title link (two lines at most, whole in its name), a line
// saying how many answers are undelivered, the repo and age, then type,
// Waiting, Closed or Rewriting, the agent, a button that opens the owner's session where
// there is one to open, Pin and Delete, each in a fixed place.
// The title link's click area stretches over the preview, so a click on
// either opens the page. No page card opens from a tile. The fields, Pin
// and the gone guard are the row's own (`listedPage.ts`), so a gone tile
// greys and stays usable for focus exactly as a gone row does. `preview`
// is the store's entry, watched by the list for every tile shown; the tile
// draws it only while near the screen (`useNearScreen`), else a still
// placeholder. Until `movedUntil` (on the `performance.now()` clock), set by
// the list when the tile moved or arrived, a pointer click on it does
// nothing, so a click aimed at another page can't land on one that slid
// under the pointer; keys always work (add-card-layout D5).
const props = defineProps<{
  page: PageSummary
  owner?: OwnerStatus
  waiting: boolean
  gone: boolean
  preview?: PreviewEntry
  movedUntil?: number
}>()
const emit = defineEmits<{
  /** Delete was pressed: the list opens the confirm step for this page. */
  delete: []
  /** A pin or unpin was stored. */
  acted: [act: PinAct]
}>()

const { age, pinned, label, typeName, problem, focused, onFocusIn, onFocusOut, blockIfGone, togglePin } = useListedPage(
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
/** Stops a pointer click (`detail` above 0) on a tile that just moved, then a gone page's. */
function onClickCapture(e: MouseEvent): void {
  if (e.detail > 0 && props.movedUntil !== undefined && performance.now() < props.movedUntil) {
    e.preventDefault()
    e.stopPropagation()
    return
  }
  blockIfGone(e)
}

const tileEl = ref<HTMLElement>()
const near = useNearScreen(tileEl)
const undeliveredCount = computed(() => props.page.held + props.page.claimed)
const undelivered = computed(() => {
  const n = undeliveredCount.value
  return n === 0 ? '' : `${n} ${n === 1 ? 'answer' : 'answers'} not yet delivered`
})
</script>

<template>
  <li
    ref="tileEl"
    class="page-tile"
    :class="{ gone, waiting }"
    :inert="gone && !focused"
    @focusin="onFocusIn"
    @focusout="onFocusOut"
    @click.capture="onClickCapture"
  >
    <div class="tile-face">
      <PagePreview v-if="near" size="tile" :preview="preview?.preview" :failed="!!preview?.error" />
      <div v-else class="preview-frame preview-frame-tile tile-far" inert aria-hidden="true"><PreviewSkeleton /></div>
      <RouterLink
        class="tile-title"
        data-role="link"
        :to="{ name: 'page', params: { id: page.id } }"
        :aria-label="page.title"
        :aria-disabled="gone ? 'true' : undefined"
      >{{ page.title }}</RouterLink>
    </div>
    <p class="tile-undelivered">{{ undelivered }}</p>
    <p class="tile-meta">
      <span class="tile-owner" :title="page.session.slice(0, 8)">{{ label }}</span>
      <span class="tile-age">{{ age }}</span>
    </p>
    <div class="tile-footer">
      <Tip class="tile-type" :text="typeName"><Icon :name="PAGE_TYPE_ICONS[page.page_type]" :label="typeName" /></Tip>
      <span class="tile-state">
        <span v-if="waiting" class="tag waiting">Waiting</span>
        <span v-else-if="page.closed" class="tag closed">Closed</span>
        <span v-else-if="page.rewriting" class="tag rewriting">Rewriting</span>
      </span>
      <AgentDot v-if="owner" class="tile-agent" :owner="owner" :undelivered="undeliveredCount" :closed="page.closed" bare />
      <span v-else class="tile-agent"></span>
      <div class="tile-actions">
        <Tip v-if="openLabel" class="tile-open" :text="openLabel">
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
        <Tip class="tile-pin" text="Pin">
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
        <Tip class="tile-delete" text="Delete">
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
    </div>
    <p v-if="problem" class="problem tile-problem" role="alert">{{ problem }}</p>
  </li>
</template>
