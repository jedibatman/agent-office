<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import Icon from '../icons/Icon.vue'
import Tip from '../icons/Tip.vue'

// The bottom sheet (add-comment-popover D15, D19, D29): where a narrow window
// shows a pinned thread (under 56 rem) and the compose box (under 40 rem). It
// lies across the window's bottom edge, fixed there, in the top layer
// (`popover="manual"`: we decide when it closes), at most 70% of the window's
// height and scrolling inside, with a grab bar drawn for looks only. It is a
// labelled non-modal dialog with a close button, "Close"; Escape closes it
// too, unless something inside took the key first (a reply box closes
// itself). What it holds decides where focus goes as it opens and closes.
//
// While it shows, it publishes its height as `--ao-sheet-inset` on the root
// element (through the CSSOM), followed as it grows or shrinks: the reply
// pill and the toasts rise above it, and the page keeps that much room at
// its foot and as scroll padding, so nothing you scroll or Tab to ends up
// under it (D19).

defineProps<{
  /** The dialog's name: "Thread: " and the quote, or the compose box's. */
  label: string
}>()

const emit = defineEmits<{ close: [] }>()

const el = ref<HTMLElement>()

function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented) return
  e.preventDefault()
  emit('close')
}

/** Whether focus is in the sheet. */
function hasFocus(): boolean {
  return !!el.value && el.value.contains(document.activeElement)
}

/** The custom property the pill, the toasts and the page's foot keep clear of. */
const INSET = '--ao-sheet-inset'
let sizes: ResizeObserver | undefined

function publishInset(): void {
  document.documentElement.style.setProperty(INSET, `${el.value?.offsetHeight ?? 0}px`)
}

onMounted(() => {
  el.value?.showPopover()
  publishInset()
  if (typeof ResizeObserver !== 'undefined' && el.value) {
    sizes = new ResizeObserver(publishInset)
    sizes.observe(el.value)
  }
})

onBeforeUnmount(() => {
  sizes?.disconnect()
  document.documentElement.style.removeProperty(INSET)
})

defineExpose({ hasFocus })
</script>

<template>
  <div ref="el" class="comment-sheet" popover="manual" role="dialog" :aria-label="label" @keydown="onKeydown">
    <div class="comment-sheet-grab" aria-hidden="true"></div>
    <Tip text="Close" class="comment-sheet-close">
      <button type="button" class="icon-button" aria-label="Close" @click="emit('close')">
        <Icon name="dismiss" />
      </button>
    </Tip>
    <slot />
  </div>
</template>
