<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

// The first line of a thread's card (add-comments-everywhere task 8.5): "On"
// and what the comment quotes, on one line cut with "…". A cut quote is a
// button that shows it whole and, pressed again, cuts it, since an Outdated
// comment's old words may be nowhere else and a tooltip takes a mouse. One
// that fits is plain text. Only its press opens or cuts it.
const props = defineProps<{ quote: string }>()

const el = ref<HTMLElement>()
/** The quote is longer than its line, so it is a button. */
const cut = ref(false)
const whole = ref(false)

/** Reads whether the line cuts the quote. Shown whole there is nothing to read, and a button with focus stays one. */
function measure(): void {
  const words = el.value?.firstElementChild
  if (!words || whole.value) return
  cut.value = words.scrollWidth > words.clientWidth || words === document.activeElement
}

let sizes: ResizeObserver | undefined
onMounted(() => {
  measure()
  // The card is measured once it shows, and again when the window or Previous and Next take room.
  if (typeof ResizeObserver === 'undefined' || !el.value) return
  sizes = new ResizeObserver(measure)
  sizes.observe(el.value)
})
onBeforeUnmount(() => sizes?.disconnect())
watch(() => props.quote, () => void nextTick(measure))
</script>

<template>
  <p ref="el" class="thread-card-quote" :class="{ whole }" :title="whole ? undefined : quote">
    <component
      :is="cut ? 'button' : 'span'"
      class="thread-card-words"
      :type="cut ? 'button' : undefined"
      :aria-expanded="cut ? whole : undefined"
      @click="cut && (whole = !whole)"
      ><span class="thread-card-on">On </span>“{{ quote }}”</component
    >
  </p>
</template>
