<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import { topInset } from '../top/inset'
import type { OwnerStatus, PageSummary } from '../types'
import CardDetails from './CardDetails.vue'
import { cardPlace } from './rowCard'

// A list row's page card (add-visual-identity D7): a popover in the top layer
// that lives inside the row's title cell, so the table stays whole. It is
// drawn only while open, and placed from the title cell's box as it opens:
// beside the row when the window has room, else below it (or above, if there
// is more room there), never over the row it describes. Live changes to its
// page change its text, never its place; it is placed again only when its row
// may have moved (a held list released, or what is pinned at the window's top
// grown, `cardMoved`) or the window is resized. The row decides when it opens
// and closes (`rowCard.ts`); a card kept open by a click has a close button.
const props = defineProps<{
  page: PageSummary
  owner?: OwnerStatus
  waiting: boolean
  gone: boolean
  /** Kept open by a click: it shows a close button. */
  pinned: boolean
  /** The title cell it is placed from. */
  anchor: HTMLElement
  /** Its id, which the title link names in `aria-details`. */
  id: string
}>()
const emit = defineEmits<{ close: [] }>()

/** Space kept between the card and the row, and between the card and the window's edge or the pinned top bar. */
const GAP = 4
const MARGIN = 8

const card = ref<HTMLElement>()
/** Its place, written through the CSSOM by Vue's style binding (the CSP allows that). */
const place = ref<Record<string, string>>({})

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(v, hi))

function position(el: HTMLElement): void {
  const cell = props.anchor.getBoundingClientRect()
  const row = props.anchor.closest('[role="row"]')?.getBoundingClientRect() ?? cell
  const width = el.offsetWidth
  const height = el.offsetHeight
  const vw = document.documentElement.clientWidth
  const vh = window.innerHeight
  const head = topInset() + MARGIN
  if (row.right + GAP + width <= vw - MARGIN) {
    place.value = {
      left: `${row.right + GAP}px`,
      top: `${clamp(row.top, head, vh - MARGIN - height)}px`,
      maxHeight: `${vh - MARGIN - head}px`,
    }
    return
  }
  const left = `${clamp(cell.left, MARGIN, vw - MARGIN - width)}px`
  const below = vh - MARGIN - (row.bottom + GAP)
  const above = row.top - GAP - head
  if (height <= below || below >= above) {
    place.value = { left, top: `${row.bottom + GAP}px`, maxHeight: `${Math.max(below, 0)}px` }
  } else {
    // Held by its bottom edge, so text that grows later grows away from the row.
    place.value = { left, bottom: `${vh - (row.top - GAP)}px`, maxHeight: `${above}px` }
  }
}

function placeAgain(): void {
  if (card.value && props.anchor.isConnected) position(card.value)
}

onMounted(() => {
  const el = card.value
  if (!el) return
  el.showPopover()
  position(el)
  window.addEventListener('resize', placeAgain)
})
watch(cardPlace, placeAgain, { flush: 'post' })

/** Set once Vue takes the card away: the hiding that follows is ours. */
let leaving = false
onBeforeUnmount(() => {
  leaving = true
  window.removeEventListener('resize', placeAgain)
})

/** The browser hid it (its node moved, say): the row hears it closed, so its state never drifts. */
function onToggle(e: Event): void {
  if (!leaving && (e as ToggleEvent).newState === 'closed') emit('close')
}
</script>

<template>
  <div
    :id="id"
    ref="card"
    class="page-card"
    popover="manual"
    role="dialog"
    :aria-label="`${page.title}: details`"
    tabindex="-1"
    :style="place"
    @toggle="onToggle"
  >
    <CardDetails :page="page" :owner="owner" :waiting="waiting" :gone="gone">
      <template v-if="pinned" #actions>
        <Tip text="Close">
          <button type="button" class="icon-button card-close" aria-label="Close" @click="emit('close')">
            <Icon name="dismiss" />
          </button>
        </Tip>
      </template>
    </CardDetails>
  </div>
</template>
