<script lang="ts">
/** How large a preview draws the page (design.md Global Constraints). */
export const PREVIEW_SCALE = 0.5
/** The frame's width in rem (DESIGN.md: clipped to 24 × 15 rem). */
const FRAME_REM = 24
</script>

<script setup lang="ts">
import { type Component, computed, useId } from 'vue'
import type { Staged } from '../answer/types'
import Checks from '../pages/Checks.vue'
import Decisions from '../pages/Decisions.vue'
import Draft from '../pages/Draft.vue'
import Options from '../pages/Options.vue'
import Plan from '../pages/Plan.vue'
import Work from '../pages/Work.vue'
import ReportBody from '../report/ReportBody.vue'
import type { PagePreview, PageType, PageWithAnswers } from '../types'
import PreviewSkeleton from './PreviewSkeleton.vue'
import { provideIdScope } from './scope'

// A page drawn small (design.md D8): the page view's own components, given
// the preview read with no answers, nothing staged and `closed: true` (so
// an open page's controls are drawn disabled), at half size in a clipped
// frame that fades out at the bottom. The frame is inert and hidden from
// assistive technology: the card's text carries the meaning. Reports are
// drawn by `ReportBody` alone, never `ReportView`, which would touch the
// document's comment highlights, the outbox and selection. Ids inside take
// this preview's own scope, so none repeats one of the page behind it.
// Until the read lands the frame shows a skeleton; a failed read with no
// earlier preview says so in place of the frame.
const props = defineProps<{ preview?: PagePreview; failed: boolean }>()

provideIdScope(`preview-${useId()}`)

const BODIES: Partial<Record<PageType, Component>> = {
  options: Options,
  decisions: Decisions,
  plan: Plan,
  draft: Draft,
  checks: Checks,
  work: Work,
}

const NOTHING_STAGED: Staged = { version: 0, prints: {}, values: {}, other: {}, notes: {}, verdicts: {}, drafts: {} }

/** The preview as the page components take a page: no answers, no run, no unattended request. */
const page = computed<PageWithAnswers | undefined>(() => {
  const p = props.preview
  if (!p) return undefined
  return {
    ...p,
    answers: [],
    unattended: { requested: false, setting_on: false, run: null },
    unattended_requested_version: null,
    unattended_requested: false,
    boot: '',
    seq: 0,
  }
})
const body = computed(() => (page.value ? BODIES[page.value.page_type] : undefined))

/** Set through the CSSOM (Vue's style binding), which the CSP's style rule allows. */
const canvasStyle = {
  width: `${FRAME_REM / PREVIEW_SCALE}rem`,
  transform: `scale(${PREVIEW_SCALE})`,
}
</script>

<template>
  <p v-if="failed && !page" class="preview-unavailable muted">Preview unavailable</p>
  <div v-else class="preview-frame" inert aria-hidden="true">
    <PreviewSkeleton v-if="!page" />
    <div v-else class="preview-canvas" :style="canvasStyle">
      <p class="preview-heading">{{ page.title }}</p>
      <component :is="body" v-if="body" :page="page" :staged="NOTHING_STAGED" :marks="{}" :closed="true" />
      <ReportBody v-if="page.page_type === 'report'" class="preview-report" :html="page.report_html ?? ''" />
    </div>
  </div>
</template>
