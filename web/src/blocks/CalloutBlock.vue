<script setup lang="ts">
import { computed } from 'vue'
import { useComments } from '../comment/context'
import Icon from '../icons/Icon.vue'
import type { IconName } from '../icons/map'
import type { CalloutBlock } from '../pages/shapes'
import { Markdown } from '../text/Markdown'

// Agent text set apart by tone (DESIGN.md Callouts): a tone-coloured edge
// and an icon-and-word first line, never a banner's or a toast's look.
const props = defineProps<{ block: CalloutBlock }>()
const comments = useComments()

const TONES: Record<CalloutBlock['tone'], { icon: IconName; word: string }> = {
  info: { icon: 'calloutInfo', word: 'Note' },
  warning: { icon: 'calloutWarning', word: 'Warning' },
  risk: { icon: 'calloutRisk', word: 'Risk' },
}
const tone = computed(() => TONES[props.block.tone] ?? TONES.info)
</script>

<template>
  <div class="callout" :class="`callout-${block.tone in TONES ? block.tone : 'info'}`">
    <p class="callout-head"><Icon :name="tone.icon" /> <span class="callout-word">{{ tone.word }}</span></p>
    <Markdown class="callout-body" :text="block.body" v-bind="comments.part('body')" />
  </div>
</template>
