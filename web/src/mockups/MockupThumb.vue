<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import Icon from '../icons/Icon.vue'
import type { ImageRef } from '../pages/shapes'
import { useStill } from '../preview/scope'
import MockupCanvas from './MockupCanvas.vue'
import MockupStatus from './MockupStatus.vue'
import type { Box, ImageState } from './images'

// A mock-up's first frame, small (add-option-mockups D19): one button that
// opens the full-size view, named for its item and described by the frame's
// `alt`. Its box is the same size whatever it holds, so an image arriving
// moves nothing. In a preview it is an icon in the same box, and no image is
// fetched (D20).
const props = defineProps<{ name: string; images: ImageRef[] }>()
const emit = defineEmits<{ open: [] }>()

const still = useStill()
const id = useId()
const first = computed(() => props.images[0])
const frames = computed(() => (props.images.length > 1 ? `${props.images.length} frames` : undefined))
const state = ref<ImageState>('loading')
const button = ref<HTMLButtonElement>()
const image = ref<InstanceType<typeof MockupCanvas>>()
const root = ref<HTMLElement>()
/** Lost while it had focus: it stays focusable, unavailable, until focus leaves it. */
const held = ref(false)
const lost = computed(() => state.value === 'missing')

/** The box in `mockups.css`, 20 by 12 rem, in pixels. */
const rem = still ? 0 : parseFloat(getComputedStyle(document.documentElement).fontSize) || 16
const BOX: Box = { width: 20 * rem, height: 12 * rem }

/** Focuses the thumbnail; false if it can't take focus (its image is lost). */
function focus(): boolean {
  button.value?.focus()
  return button.value !== undefined && document.activeElement === button.value
}

// Try Again goes when it is pressed or the image changes: its focus moves to the thumbnail it stood on.
watch(state, () => {
  held.value = lost.value && root.value?.contains(document.activeElement) === true
  if (root.value?.contains(document.activeElement)) focus()
})

defineExpose({ focus })
</script>

<template>
  <div v-if="still" class="mockup-still"><Icon name="mockup" :size="20" /><span data-ao-ui>Mock-up</span></div>
  <div v-else-if="first" ref="root" class="mockup-thumb">
    <button
      ref="button"
      type="button"
      class="mockup-open"
      :aria-label="`Enlarge mock-up of ${name}`"
      :aria-describedby="frames ? `${id}-alt ${id}-frames` : `${id}-alt`"
      :disabled="lost && !held"
      :aria-disabled="held || undefined"
      @click="lost || emit('open')"
      @blur="held = false"
    >
      <MockupCanvas ref="image" :asset="first.asset" :box="BOX" @state="state = $event" />
      <span v-if="frames" :id="`${id}-frames`" class="mockup-count" data-ao-ui>{{ frames }}</span>
    </button>
    <MockupStatus v-if="state === 'missing' || state === 'failed'" :state="state" :alt="first.alt" @retry="image?.retry()" />
    <span :id="`${id}-alt`" class="sr-only" data-ao-ui>{{ first.alt }}</span>
  </div>
</template>
