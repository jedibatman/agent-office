<script lang="ts">
import codeCss from '../code/code.css?inline'
import css from './report.css?inline'

let sheet: CSSStyleSheet | undefined
let codeStyles: CSSStyleSheet | undefined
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

/** The code views' stylesheet (`code.css`), constructed once, for the report's shadow root. */
function codeSheet(): CSSStyleSheet {
  if (!codeStyles) {
    codeStyles = new CSSStyleSheet()
    codeStyles.replaceSync(codeCss)
  }
  return codeStyles
}

/** How long a report with code waits for its colours before painting comments (add-code-blocks D14). */
export const CODE_WAIT_MS = 3_000
</script>

<script setup lang="ts">
import { h, nextTick, onBeforeUnmount, onMounted, ref, render, toRaw, watch } from 'vue'
import CodeView from '../code/CodeView.vue'
import DiffView from '../code/DiffView.vue'
import { colourSheet } from '../code/colours'
import { whenReadyFor, withTimeout } from '../code/highlight'
import { isDiffFence, languagePath, parsePatch } from '../code/patch'
import ReportChart from './chart/ReportChart.vue'
import { type ChartProblem, type ChartSpec, isChartProblem, readSpec, resolveSeries } from './chart/spec'
import { chartSpecText, codeFence, sanitizeReport } from './sanitize'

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
//
// Also with `charts` on, each code fence is drawn by `CodeView` into its
// host, or by `DiffView` for a `diff` or `patch` fence (add-code-blocks D14,
// D19). Colouring replaces a view's text nodes,
// which would empty any highlight range over them, so a report with code
// emits `filled` only once its views are coloured, or have given up, or
// after 3 seconds; a newer fill cancels an older one's wait. A view of the
// current fill that colours after that emits `recoloured` on the next tick
// (at most once per tick), so the page view can paint its comments again.
// A redraw from a state patch emits `charted`: the text is the same, but a
// chart's height may not be, so the comment layer places again.
const props = defineProps<{ html: string; charts: boolean; state: unknown; interactive: boolean }>()
const emit = defineEmits<{ filled: [root: ShadowRoot]; recoloured: [root: ShadowRoot]; charted: [root: ShadowRoot] }>()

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

/** A code host in the body, and its fence. */
interface Code {
  host: Element
  fence: { language?: string; text: string }
}
let codes: Code[] = []
/** The current fill, and the last fill whose `filled` has gone. */
let fillSeq = 0
let filledSeq = 0
let recolourQueued = false

function unmountCode(): void {
  for (const { host: el } of codes) render(null, el)
  codes = []
}

/** `recoloured`, once, on the next tick. */
function queueRecoloured(): void {
  if (recolourQueued) return
  recolourQueued = true
  void nextTick(() => {
    recolourQueued = false
    if (root) emit('recoloured', root)
  })
}

/** Draws a view into every code host; resolves when each has coloured or given up (its first `onColoured`). */
function drawCode(seq: number): Promise<void> {
  let left = codes.length
  let allDone!: () => void
  const done = new Promise<void>((resolve) => (allDone = resolve))
  if (left === 0) allDone()
  for (const { host: el, fence } of codes) {
    let counted = false
    const onColoured = () => {
      if (seq !== fillSeq) return
      if (!counted) {
        counted = true
        if (--left === 0) allDone()
      }
      if (filledSeq === seq) queueRecoloured()
    }
    const view = isDiffFence(fence.language)
      ? h(DiffView, { patch: fence.text, interactive: props.interactive, onColoured })
      : h(CodeView, { code: fence.text, language: fence.language, numbers: false, interactive: props.interactive, onColoured })
    render(view, el)
  }
  return done
}

/** Replaces the body with the sanitised fragment (never an HTML string), then draws its charts. */
function fill(): void {
  if (!root) return
  const seq = ++fillSeq
  unmountCharts()
  unmountCode()
  const fragment = sanitizeReport(props.html, { charts: props.charts, code: props.charts })
  const found: Chart[] = []
  for (const el of fragment.querySelectorAll('[data-ao-chart]')) {
    const text = chartSpecText(el)
    if (text !== undefined) found.push({ host: el, spec: readSpec(text) })
  }
  const fences: Code[] = []
  for (const el of fragment.querySelectorAll('[data-ao-code]')) {
    const fence = codeFence(el)
    if (fence) fences.push({ host: el, fence })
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
  codes = fences
  const coloured = drawCode(seq)
  if (codes.length === 0) {
    filledSeq = seq
    emit('filled', root)
    return
  }
  // A diff's needs are its files' paths, or the diff grammar when it doesn't parse (D14).
  const languages = new Set<string>()
  const paths = new Set<string>()
  for (const { fence } of codes) {
    if (!isDiffFence(fence.language)) {
      if (fence.language) languages.add(fence.language)
      continue
    }
    const patch = parsePatch(fence.text)
    if (!patch) languages.add('diff')
    for (const file of patch?.files ?? []) {
      const path = languagePath(file)
      if (path !== undefined) paths.add(path)
    }
  }
  void withTimeout(Promise.all([whenReadyFor([...languages], [...paths], CODE_WAIT_MS), coloured]), CODE_WAIT_MS)
    .then(() => nextTick())
    .then(() => {
      if (seq !== fillSeq || !root) return
      filledSeq = seq
      emit('filled', root)
    })
}

onMounted(() => {
  if (!host.value) return
  root = host.value.attachShadow({ mode: 'open' })
  root.adoptedStyleSheets = [reportSheet(), codeSheet(), colourSheet()]
  fill()
})

onBeforeUnmount(() => {
  fillSeq++
  unmountCharts()
  unmountCode()
})

watch([() => props.html, () => props.charts], fill)
watch(
  () => props.state,
  (state) => {
    if (charts.length === 0 || chartState(state) === drawnState) return
    drawCharts()
    if (root) emit('charted', root)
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
