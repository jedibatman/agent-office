<script lang="ts">
/** How large a preview draws the page (design.md Global Constraints). */
export const PREVIEW_SCALE = 0.5
/** The frame's width in rem (DESIGN.md: clipped to 24 × 15 rem). */
const FRAME_REM = 24
/** How large a card grid tile's preview draws the page (add-card-layout D7). */
export const TILE_PREVIEW_SCALE = 0.4
/** The width a tile's preview lays the page out at, in rem: 19.2 rem drawn. */
export const TILE_CANVAS_REM = 48
</script>

<script setup lang="ts">
import { type Component, computed, useId } from 'vue'
import type { Staged } from '../answer/types'
import BlocksPage from '../blocks/BlocksPage.vue'
import Checks from '../pages/Checks.vue'
import Decisions from '../pages/Decisions.vue'
import Draft from '../pages/Draft.vue'
import Options from '../pages/Options.vue'
import Plan from '../pages/Plan.vue'
import Work from '../pages/Work.vue'
import ReportBody from '../report/ReportBody.vue'
import type { PagePreview, PageType, PageWithAnswers } from '../types'
import PreviewSkeleton from './PreviewSkeleton.vue'
import { provideIdScope, provideStill } from './scope'

// A page drawn small (add-visual-identity D8): the page view's own components,
// given the preview read with no answers, nothing staged and `closed: true`
// (so an open page's controls are drawn disabled; a blocks page is also given
// `interactive: false`, so none of its controls listens, and every Markdown
// field's code views are still), at half size in a
// clipped frame that fades out at the bottom. The frame is inert and hidden
// from assistive technology: the card's text carries the meaning. Reports are
// drawn by `ReportBody` alone, with no `CommentSurface`, which would touch
// the document's comment highlights, the outbox and selection. Ids inside
// take this preview's own scope, so none repeats one of the page behind it. A
// report's charts are drawn from the preview's state, still: no read-out, no
// table and no listeners. Until the read lands the frame shows a skeleton; a
// failed read with no earlier preview says so in place of the frame. `size`
// picks the page card's frame (the default) or a card grid tile's: the tile's
// frame is as wide as the tile and 12 rem tall, and draws the page at 40%.
const props = withDefaults(defineProps<{ preview?: PagePreview; failed: boolean; size?: 'card' | 'tile' }>(), {
  size: 'card',
})

provideIdScope(`preview-${useId()}`)
provideStill()

const BODIES: Partial<Record<PageType, Component>> = {
  options: Options,
  decisions: Decisions,
  plan: Plan,
  draft: Draft,
  checks: Checks,
  work: Work,
  blocks: BlocksPage,
}

const NOTHING_STAGED: Staged = { version: 0, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }

/** The preview as the page components take a page: no answers, no replies, no run, no unattended request. */
const page = computed<PageWithAnswers | undefined>(() => {
  const p = props.preview
  if (!p) return undefined
  return {
    ...p,
    answers: [],
    replies: [],
    unattended: { requested: false, setting_on: false, run: null },
    unattended_requested_version: null,
    unattended_requested: false,
    boot: '',
    seq: 0,
  }
})
const body = computed(() => (page.value ? BODIES[page.value.page_type] : undefined))

/** Set through the CSSOM (Vue's style binding), which the CSP's style rule allows. */
const canvasStyle = computed(() =>
  props.size === 'tile'
    ? { width: `${TILE_CANVAS_REM}rem`, transform: `scale(${TILE_PREVIEW_SCALE})` }
    : { width: `${FRAME_REM / PREVIEW_SCALE}rem`, transform: `scale(${PREVIEW_SCALE})` },
)
</script>

<template>
  <p v-if="failed && !page" class="preview-unavailable muted">Preview unavailable</p>
  <div v-else class="preview-frame" :class="{ 'preview-frame-tile': size === 'tile' }" inert aria-hidden="true">
    <PreviewSkeleton v-if="!page" />
    <div v-else class="preview-canvas" :style="canvasStyle">
      <p class="preview-heading">{{ page.title }}</p>
      <component
        :is="body"
        v-if="body"
        :page="page"
        :staged="NOTHING_STAGED"
        :marks="{}"
        :closed="true"
        v-bind="page.page_type === 'blocks' ? { interactive: false } : {}"
      />
      <ReportBody
        v-if="page.page_type === 'report'"
        class="preview-report"
        :html="page.report_html ?? ''"
        :charts="page.data.format === 'markdown'"
        :state="page.state"
        :interactive="false"
      />
    </div>
  </div>
</template>
