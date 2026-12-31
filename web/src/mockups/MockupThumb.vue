<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import Icon from '../icons/Icon.vue'
import type { ImageRef } from '../pages/shapes'
import { useStill } from '../preview/scope'
import MockupCanvas from './MockupCanvas.vue'
import MockupStatus from './MockupStatus.vue'
import type { Box, ImageState } from './images'

// A mock-up's cover, or else its first frame, small (add-option-mockups D19,
// add-cover-frame D1): one button that opens the full-size view, named for its
// item and described by the frame's `alt`. A cover is named in the corner, with
// its place, where the count would be (add-cover-frame D3). Its box is the same
// size whatever it holds, so an image arriving moves nothing. In a preview it
// is an icon in the same box, and no image is fetched (D20). An image block's
// picture is the same button, as wide as its column (`wide`): the picture sets
// its height, and the block draws the frame buttons, so `frame` says which one
// to show and there is no count.
const props = withDefaults(defineProps<{ name: string; images: ImageRef[]; frame?: number; wide?: boolean }>(), { wide: false })
const emit = defineEmits<{ open: [] }>()

const still = useStill()
const id = useId()
const at = computed(() => props.frame ?? Math.max(0, props.images.findIndex((f) => f.cover)))
const shown = computed(() => props.images[at.value])
const frames = computed(() => (!props.wide && props.images.length > 1 ? `${props.images.length} frames` : undefined))
/** The cover's place among the frames, as the corner says it after its label. */
const place = computed(() => (frames.value && shown.value?.cover ? `, ${at.value + 1} of ${props.images.length}` : undefined))
const state = ref<ImageState>('loading')
const button = ref<HTMLButtonElement>()
const image = ref<InstanceType<typeof MockupCanvas>>()
const root = ref<HTMLElement>()
/** Lost while it had focus: it stays focusable, unavailable, until focus leaves it. */
const held = ref(false)
const lost = computed(() => state.value === 'missing')

/** The box in `mockups.css`, 20 by 12 rem, in pixels. */
const rem = still ? 0 : parseFloat(getComputedStyle(document.documentElement).fontSize) || 16
/** The room the image has; a wide one's is measured, and there is none until it is on screen (a folded group's isn't). */
const box = ref<Box | undefined>(props.wide ? undefined : { width: 20 * rem, height: 12 * rem })

function measure(): void {
  const width = button.value?.clientWidth ?? 0
  if (width > 0 && width !== box.value?.width) box.value = { width, height: Infinity }
}
const sizes = still || !props.wide || typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(measure)
onMounted(() => {
  if (sizes && button.value) sizes.observe(button.value)
})
onBeforeUnmount(() => sizes?.disconnect())

/** A wide image's height, kept while the next one is on its way, so what is under it doesn't jump. */
const room = ref<string>()
watch(
  () => shown.value?.asset,
  () => {
    const height = button.value?.offsetHeight ?? 0
    if (props.wide && height > 0) room.value = `${height}px`
  },
)

/** Focuses the thumbnail; false if it can't take focus (its image is lost). */
function focus(): boolean {
  button.value?.focus()
  return button.value !== undefined && document.activeElement === button.value
}

// Try Again goes when it is pressed or the image changes: its focus moves to the thumbnail it stood on.
watch(state, (now) => {
  if (now !== 'loading') room.value = undefined
  held.value = lost.value && root.value?.contains(document.activeElement) === true
  if (root.value?.contains(document.activeElement)) focus()
})

defineExpose({ focus })
</script>

<template>
  <div v-if="still" class="mockup-still" :class="{ 'mockup-wide': wide }"><Icon name="mockup" :size="20" /><span data-ao-ui>Mock-up</span></div>
  <div v-else-if="shown" ref="root" class="mockup-thumb" :class="{ 'mockup-wide': wide }">
    <button
      ref="button"
      type="button"
      class="mockup-open"
      :aria-label="`Enlarge mock-up of ${name}`"
      :aria-describedby="frames ? `${id}-alt ${id}-frames` : `${id}-alt`"
      :disabled="lost && !held"
      :aria-disabled="held || undefined"
      :style="room === undefined ? undefined : { minHeight: room }"
      @click="lost || emit('open')"
      @blur="held = false"
    >
      <MockupCanvas v-if="box" ref="image" :asset="shown.asset" :box="box" @state="state = $event" />
    </button>
    <!-- Over the button, not in it: words seen in a button belong in its name, and these only describe it. -->
    <template v-if="place">
      <!-- Two boxes, so only the label is cut short; they would be read out with a gap, so the button is described by one copy of the words. -->
      <span class="mockup-count mockup-cover" aria-hidden="true" data-ao-ui><span class="mockup-cover-label">{{ shown.label }}</span><span>{{ place }}</span></span>
      <span :id="`${id}-frames`" class="sr-only" data-ao-ui>{{ shown.label }}{{ place }}</span>
    </template>
    <span v-else-if="frames" :id="`${id}-frames`" class="mockup-count" data-ao-ui>{{ frames }}</span>
    <MockupStatus v-if="state === 'missing' || state === 'failed'" :state="state" :alt="shown.alt" @retry="image?.retry()" />
    <span :id="`${id}-alt`" class="sr-only" data-ao-ui>{{ shown.alt }}</span>
  </div>
</template>
