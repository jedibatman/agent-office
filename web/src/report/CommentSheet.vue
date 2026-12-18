<script setup lang="ts">
import { onMounted, ref } from 'vue'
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

onMounted(() => el.value?.showPopover())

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
