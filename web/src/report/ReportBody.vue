<script lang="ts">
import css from './report.css?inline'

let sheet: CSSStyleSheet | undefined
/**
 * The report stylesheet as a constructed sheet, shared by every report. The
 * CSP's style rule ('self' only) governs style elements, style attributes
 * and fetched sheets; a constructed sheet is CSSOM, like `el.style`, so it
 * needs no `<style>` element, no request and no change to the CSP.
 */
function reportSheet(): CSSStyleSheet {
  if (!sheet) {
    sheet = new CSSStyleSheet()
    sheet.replaceSync(css)
  }
  return sheet
}
</script>

<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { sanitizeReport } from './sanitize'

// A report's body and nothing else: the service's `report_html`, sanitised
// into an open shadow root with the report stylesheet. It emits `filled`
// with that root each time it writes the body, and exposes the root, so the
// page view can keep its selection and comment highlights on it. It touches
// nothing outside its root (no highlights, no outbox, no listeners), so a
// preview can draw a report beside the open one.
const props = defineProps<{ html: string }>()
const emit = defineEmits<{ filled: [root: ShadowRoot] }>()

const host = ref<HTMLElement>()
let root: ShadowRoot | undefined

/** Replaces the body with the sanitised fragment: never an HTML string. */
function fill(): void {
  if (!root) return
  root.replaceChildren(sanitizeReport(props.html))
  emit('filled', root)
}

onMounted(() => {
  if (!host.value) return
  root = host.value.attachShadow({ mode: 'open' })
  root.adoptedStyleSheets = [reportSheet()]
  fill()
})

watch(() => props.html, fill)

defineExpose({
  /** The shadow root the body is drawn in; undefined before mounting. */
  root: () => root,
})
</script>

<template>
  <div ref="host"></div>
</template>
