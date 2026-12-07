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
import { h, onBeforeUnmount, onMounted, ref, render, toRaw, watch } from 'vue'
import ReportChart from './chart/ReportChart.vue'
import { type ChartProblem, type ChartSpec, isChartProblem, readSpec, resolveSeries } from './chart/spec'
import { chartSpecText, sanitizeReport } from './sanitize'

// A report's body and nothing else: the service's `report_html`, sanitised
// into an open shadow root with the report stylesheet. It emits `filled`
// with that root each time it writes the body, and exposes the root, so the
// page view can keep its selection and comment highlights on it. It touches
// nothing outside its root (no highlights, no outbox, no listeners), so a
// preview can draw a report beside the open one.
//
// With `charts` on (Markdown reports), each chart block is drawn by
// `ReportChart` into the empty host the sanitiser left in its place, from
// the block's spec and the report's live `state` (add-report-charts D3,
// D4). A state change redraws the charts alone: the report's text nodes,
// and so the selection and comment highlights, are left as they are.
const props = defineProps<{ html: string; charts: boolean; state: unknown; interactive: boolean }>()
const emit = defineEmits<{ filled: [root: ShadowRoot] }>()

const host = ref<HTMLElement>()
let root: ShadowRoot | undefined

/** A chart host in the body and the spec its block holds, read once per fill. */
interface Chart {
  host: Element
  spec: ChartSpec | ChartProblem
}
let charts: Chart[] = []
/** `state.charts` as last drawn, so a re-read with the same chart state redraws nothing. */
let drawnState: string | undefined

function chartState(state: unknown): string {
  const value = typeof state === 'object' && state !== null ? (state as Record<string, unknown>).charts : undefined
  return JSON.stringify(value ?? null)
}

/** Draws (or redraws in place) every chart from the current state. */
function drawCharts(): void {
  drawnState = chartState(props.state)
  // Plain data, not Vue's deep proxies: a chart reads every point.
  const state = toRaw(props.state)
  charts.forEach(({ host: el, spec }, index) => {
    const series = isChartProblem(spec) ? [] : resolveSeries(spec, state)
    render(h(ReportChart, { spec, series, interactive: props.interactive, index }), el)
  })
}

function unmountCharts(): void {
  for (const { host: el } of charts) render(null, el)
  charts = []
}

/** Replaces the body with the sanitised fragment (never an HTML string), then draws its charts. */
function fill(): void {
  if (!root) return
  unmountCharts()
  const fragment = sanitizeReport(props.html, { charts: props.charts })
  const found: Chart[] = []
  for (const el of fragment.querySelectorAll('[data-ao-chart]')) {
    const text = chartSpecText(el)
    if (text !== undefined) found.push({ host: el, spec: readSpec(text) })
  }
  root.replaceChildren(fragment)
  // Only now, in the shadow root, does a host have the column's width to
  // measure. Keep this order: render() runs each chart's mounted hook (where
  // it measures) inline when nothing is flushing, as on the first fill, so
  // the hosts must already be in the root. On a refill from the `html`
  // watcher a flush is already running and the hooks run after fill()
  // returns.
  charts = found
  drawCharts()
  emit('filled', root)
}

onMounted(() => {
  if (!host.value) return
  root = host.value.attachShadow({ mode: 'open' })
  root.adoptedStyleSheets = [reportSheet()]
  fill()
})

onBeforeUnmount(unmountCharts)

watch([() => props.html, () => props.charts], fill)
watch(
  () => props.state,
  (state) => {
    if (charts.length > 0 && chartState(state) !== drawnState) drawCharts()
  },
)

defineExpose({
  /** The shadow root the body is drawn in; undefined before mounting. */
  root: () => root,
})
</script>

<template>
  <div ref="host"></div>
</template>
