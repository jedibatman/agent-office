<script setup lang="ts">
import { computed, ref } from 'vue'
import { useComments } from '../comment/context'
import MockupThumb from '../mockups/MockupThumb.vue'
import { useMockupList } from '../mockups/scope'
import type { ImageBlock } from '../pages/shapes'
import { useStill } from '../preview/scope'

// An `image` block (add-option-mockups D2): a mock-up as wide as the column,
// its caption, and a button per frame when there are several. The picture
// opens the page's full-size view, where the block is alone: nothing to step
// to or pick. The view registers it under its item key, which no other block
// on the page has, with an id or without.
const props = defineProps<{ block: ImageBlock; itemKey: string }>()

const still = useStill()
const comments = useComments()
const picture = ref<InstanceType<typeof MockupThumb>>()
const name = computed(() => props.block.caption ?? props.block.images[0]?.alt ?? '')

/** The frame you chose, by its label: a new version may move it, and one without it is back on its first. */
const chosen = ref<string>()
const frame = computed(() =>
  Math.max(0, props.block.images.findIndex((f) => f.label !== undefined && f.label === chosen.value)),
)

const enlarge = useMockupList(props.itemKey, {
  items: () => [{ id: props.itemKey, name: name.value, images: props.block.images }],
  pickable: () => false,
  picked: () => false,
  pick: () => undefined,
  closed: () => picture.value?.focus(),
})
</script>

<template>
  <figure class="mockup-figure">
    <MockupThumb ref="picture" :name="name" :images="block.images" :frame="frame" wide @open="enlarge(itemKey)" />
    <figcaption v-if="block.caption" v-bind="comments.part('caption')">{{ block.caption }}</figcaption>
  </figure>
  <div v-if="!still && block.images.length > 1" class="mockup-frames" role="group" :aria-label="`Frames of ${name}`">
    <button
      v-for="(f, i) in block.images"
      :key="i"
      type="button"
      data-ao-ui
      :aria-pressed="i === frame"
      @click="chosen = f.label"
    >{{ f.label }}</button>
  </div>
</template>
