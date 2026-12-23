<script setup lang="ts">
import type { Drawn } from '../comment/roots'
import type { PageWithAnswers } from '../types'
import ReportBody from './ReportBody.vue'

// A report on its page: the service's `report_html`, drawn by `ReportBody`
// (sanitised into an open shadow root with its own stylesheet). Comments on
// it are the comment surface's (`CommentSurface.vue`), beside this in the
// page.
defineProps<{ page: PageWithAnswers }>()

/**
 * `root` gives the report's shadow root and its host, once, just before the
 * first `drawn`: with code in it, a report counts as drawn only once its
 * colours are in, or have been waited for, since colouring empties a
 * highlight painted before it (add-code-blocks D14). `drawn` says each
 * drawing and how.
 */
const emit = defineEmits<{ root: [node: ShadowRoot, host: HTMLElement]; drawn: [how: Drawn] }>()

let known = false

function filled(node: ShadowRoot): void {
  if (!known) {
    known = true
    emit('root', node, node.host as HTMLElement)
  }
  emit('drawn', 'filled')
}
</script>

<template>
  <section class="report" aria-label="Report">
    <ReportBody
      class="report-host"
      :html="page.report_html ?? ''"
      :charts="page.data.format === 'markdown'"
      :state="page.state"
      :interactive="true"
      @filled="filled"
      @recoloured="emit('drawn', 'recoloured')"
      @charted="emit('drawn', 'charted')"
    />
  </section>
</template>
