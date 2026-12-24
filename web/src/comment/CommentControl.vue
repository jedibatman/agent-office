<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'
import { QUOTE_LIMIT } from './anchor'
import { VERBS, type Verb } from './verbs'

// The Comment control (add-comment-popover D2, D4, D19): a small floating
// group at the end of a finished selection's last line box, on Elevation 3,
// in the top layer (`popover="manual"`: we decide when it closes) and placed
// in page coordinates, so it scrolls with the text. It sits just after the
// end, its top level with the line's; where it would leave the window it
// flips to the left of the end and drops below the line, so it never covers
// the selected text. In a narrow window it always sits below the line, clear
// of the system's own selection menu (D15).
//
// It is a group, "Comment on the selection", of two icons, Comment and Ask,
// the same as an item's, each with a tooltip (add-comments-everywhere D3).
// Over the quote limit it holds the note instead. Its buttons' `pointerdown`
// and `mousedown` are prevented, so pressing one keeps the selection.

const props = defineProps<{
  /** The end of the selection's last line box, in page coordinates: its right edge, top and height. */
  at: { x: number; y: number; height: number }
  tooLong: boolean
  narrow: boolean
}>()
const emit = defineEmits<{ start: [verb: Verb] }>()

/** Space between the selection's end and the control, and between the control and the window's edge. */
const GAP = 4
const MARGIN = 8

const el = ref<HTMLElement>()
/** Its place, written through the CSSOM by Vue's style binding (the CSP allows that). */
const place = ref<Record<string, string>>({})
/** Which side of the selection's end it sits on. */
const side = ref<'right' | 'left'>('right')

function position(): void {
  const box = el.value
  if (!box) return
  const { at } = props
  const width = box.offsetWidth
  const right = window.scrollX + document.documentElement.clientWidth - MARGIN
  const fits = at.x + GAP + width <= right
  side.value = fits ? 'right' : 'left'
  const left = fits ? at.x + GAP : Math.max(window.scrollX + MARGIN, at.x - GAP - width)
  const below = props.narrow || !fits
  place.value = { left: `${left}px`, top: `${below ? at.y + at.height + GAP : at.y}px` }
}

onMounted(() => {
  el.value?.showPopover()
  position()
  window.addEventListener('resize', position)
})
watch(() => [props.at, props.tooLong, props.narrow], position, { flush: 'post' })
onBeforeUnmount(() => window.removeEventListener('resize', position))

/** Focuses a verb's button, if there is one, without scrolling. */
function focus(verb: Verb = 'comment'): void {
  el.value?.querySelector<HTMLElement>(`[data-verb="${verb}"]`)?.focus({ preventScroll: true })
}

defineExpose({ focus })
</script>

<template>
  <div
    ref="el"
    class="comment-control"
    popover="manual"
    role="group"
    aria-label="Comment on the selection"
    data-comment-surface="control"
    :data-side="side"
    :style="place"
  >
    <p v-if="tooLong" class="problem">Comments can quote at most {{ QUOTE_LIMIT }} characters.</p>
    <template v-else>
      <Tip v-for="({ word }, verb) in VERBS" :key="verb" :text="word">
        <button
          type="button"
          class="icon-button comment-verb"
          :data-verb="verb"
          :aria-label="word"
          @pointerdown.prevent
          @mousedown.prevent
          @click="emit('start', verb)"
        >
          <Icon :name="verb" />
        </button>
      </Tip>
    </template>
  </div>
</template>
