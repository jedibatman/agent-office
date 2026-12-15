<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { realMove, trackPointer } from '../../ui/pointer'
import ChartTable from './ChartTable.vue'
import { CHART_FALLBACK_WIDTH, MAX_SCATTER_SERIES } from './constants'
import { clipBox, layoutChart, MARK_CLIP_PAD, POINT_CLIP_PAD, seriesClass, Y_TICK_GAP } from './layout'
import { checkForType, isChartProblem, type ChartProblem, type ChartSpec, type Series } from './spec'

// One chart in a report (add-report-charts D3): a figure with the title as
// caption, a legend for two or more series, the SVG plot, a notes line,
// and, in a report view, a hover read-out and a Show Table toggle. A spec
// that can't be read, a type rule the series break, or no series at all
// draws a message box the plot's height instead.
//
// Content Security Policy: the markup this draws has no style attribute
// and no style element. Colours come from series classes in report.css;
// the read-out's place is the only run-time style, set through the CSSOM
// on a real pointer move.
const props = defineProps<{
  spec: ChartSpec | ChartProblem
  /** The series to draw, resolved from the block and the report's state. */
  series: Series[]
  /** A report view's chart: hover, table and resizing. A preview's is still. */
  interactive: boolean
  /** The chart's place in the report, for element ids unique in the report. */
  index: number
}>()

if (props.interactive) trackPointer()

const tableId = computed(() => `ao-chart-${props.index}-table`)
const descId = computed(() => `ao-chart-${props.index}-desc`)
const titleId = computed(() => `ao-chart-${props.index}-title`)
const messageId = computed(() => `ao-chart-${props.index}-message`)

const spec = computed(() => (isChartProblem(props.spec) ? null : props.spec))
const check = computed(() => (spec.value ? checkForType(spec.value, props.series) : null))
const drawnSeries = computed(() =>
  spec.value?.type === 'scatter' ? props.series.slice(0, MAX_SCATTER_SERIES) : props.series,
)

/** Said in place of the plot, or null when the chart draws. */
const message = computed(() => {
  if (isChartProblem(props.spec)) return `This chart can't be drawn: ${props.spec.problem}`
  if (props.series.length === 0) return 'Waiting for data'
  if (check.value?.fatal) return `This chart can't be drawn: ${check.value.fatal}`
  return null
})

const width = ref(CHART_FALLBACK_WIDTH)
const plot = computed(() => (spec.value && !message.value ? layoutChart(spec.value, drawnSeries.value, width.value) : null))

const notes = computed(() => {
  const said: string[] = []
  const hidden = check.value?.hiddenSeries ?? 0
  const below = check.value?.nonPositive ?? 0
  if (hidden > 0) {
    said.push(`${hidden} more series ${hidden === 1 ? "isn't" : "aren't"} drawn; scatter charts show at most ${MAX_SCATTER_SERIES}`)
  }
  if (below > 0) {
    said.push(`${below} ${below === 1 ? "point at or below zero isn't" : "points at or below zero aren't"} shown on the log scale`)
  }
  return said.join('. ')
})

const figure = ref<HTMLElement>()
const svg = ref<SVGSVGElement>()
const readout = ref<HTMLElement>()
const toggle = ref<HTMLButtonElement>()
const tableBox = ref<HTMLElement>()

/** Whether the person opened the table; it shows only while there is a plot. */
const open = ref(false)
const expanded = computed(() => open.value && plot.value !== null)

/** Where the pointer is over the plot, in SVG units; null when it isn't. */
const pointer = ref<{ x: number; y: number } | null>(null)
const hover = computed(() => (plot.value && pointer.value ? plot.value.hover(pointer.value.x, pointer.value.y) : null))
// Runs before the DOM changes. A read-out never outlives its plot: once the
// plot goes, a new one shows a read-out only after a real move (a redraw
// under a pointer that stays updates the read-out in place). Focus in the
// table moves to the toggle before the table hides, never to the page.
watch(plot, (now) => {
  if (now) return
  pointer.value = null
  const box = tableBox.value
  const root = box?.getRootNode() as Document | ShadowRoot | undefined
  if (box && root?.activeElement && box.contains(root.activeElement)) toggle.value?.focus({ preventScroll: true })
})

const markClip = computed(() => (plot.value ? clipBox(plot.value, MARK_CLIP_PAD) : null))
const pointClip = computed(() => (plot.value ? clipBox(plot.value, POINT_CLIP_PAD) : null))
/** Whether `v` lies in `start..start + size`: the guide and ring never draw past their marks' clip. */
const inside = (v: number, start: number, size: number) => v >= start && v <= start + size

function onMove(e: PointerEvent): void {
  if (!realMove(e) || !svg.value || !figure.value) return
  const box = svg.value.getBoundingClientRect()
  // The SVG may be drawn narrower than its width (max-width): map back to its units.
  const sx = box.width > 0 ? (plot.value?.width ?? width.value) / box.width : 1
  const sy = box.height > 0 ? (plot.value?.height ?? 0) / box.height : 1
  pointer.value = { x: (e.clientX - box.left) * sx, y: (e.clientY - box.top) * sy }
  const el = readout.value
  if (!el || !plot.value) return
  // Beside the pointer, on whichever side keeps it inside the figure; level with the plot's top.
  const frame = figure.value.getBoundingClientRect()
  const x = e.clientX - frame.left
  el.style.top = `${Math.round(box.top - frame.top + plot.value.top)}px`
  if (x > frame.width / 2) {
    el.style.left = ''
    el.style.right = `${Math.round(frame.width - x + 12)}px`
  } else {
    el.style.right = ''
    el.style.left = `${Math.round(x + 12)}px`
  }
}

function onLeave(): void {
  pointer.value = null
}

/** A still chart has no listeners at all. */
const listeners = computed(() => (props.interactive ? { pointermove: onMove, pointerleave: onLeave } : {}))

/** Without a plot the toggle stays in place (so focus on it stays) but does nothing. */
function onToggle(): void {
  if (plot.value) open.value = !open.value
}

let observer: ResizeObserver | undefined

onMounted(() => {
  const el = figure.value
  if (!el) return
  if (props.interactive && typeof ResizeObserver === 'function') {
    observer = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width
      if (w && w > 0) width.value = Math.floor(w)
    })
    observer.observe(el)
  } else if (el.clientWidth > 0) {
    // A preview measures once: it never resizes while shown.
    width.value = el.clientWidth
  }
})

onBeforeUnmount(() => {
  observer?.disconnect()
  observer = undefined
})
</script>

<template>
  <figure ref="figure" class="ao-chart">
    <figcaption v-if="spec" :id="titleId" class="ao-chart-title">{{ spec.title }}</figcaption>
    <ul v-if="plot && drawnSeries.length >= 2" class="ao-chart-legend">
      <li v-for="(s, i) in drawnSeries" :key="i">
        <span :class="['ao-chart-swatch', seriesClass(i)]" aria-hidden="true"></span>{{ s.name }}
      </li>
    </ul>
    <div v-if="message" :id="messageId" class="ao-chart-message">{{ message }}</div>
    <svg
      v-else-if="plot"
      ref="svg"
      class="ao-chart-plot"
      role="img"
      :aria-label="plot.summary"
      :aria-describedby="notes ? descId : undefined"
      :width="plot.width"
      :height="plot.height"
      :viewBox="`0 0 ${plot.width} ${plot.height}`"
      v-on="listeners"
    >
      <g aria-hidden="true">
        <line
          v-for="(t, i) in plot.yTicks"
          :key="`g${i}`"
          class="ao-chart-grid"
          :x1="plot.left"
          :x2="plot.right"
          :y1="t.at"
          :y2="t.at"
          stroke-width="1"
        />
        <line class="ao-chart-axis" :x1="plot.left" :x2="plot.right" :y1="plot.bottom" :y2="plot.bottom" stroke-width="1" />
        <text
          v-for="(t, i) in plot.yTicks"
          :key="`y${i}`"
          class="ao-chart-ytick"
          :x="plot.left - Y_TICK_GAP"
          :y="t.at"
          text-anchor="end"
          dominant-baseline="middle"
        >
          {{ t.label }}
        </text>
        <text
          v-for="(t, i) in plot.xTicks"
          :key="`x${i}`"
          class="ao-chart-xtick"
          :x="t.at"
          :y="plot.bottom + 16"
          text-anchor="middle"
        >
          {{ t.label }}
        </text>
        <text
          v-if="plot.xTitle"
          class="ao-chart-axis-title"
          :x="(plot.left + plot.right) / 2"
          :y="plot.height - 4"
          text-anchor="middle"
        >
          {{ plot.xTitle }}
        </text>
        <text
          v-if="plot.yTitle"
          class="ao-chart-axis-title"
          x="12"
          :y="(plot.top + plot.bottom) / 2"
          text-anchor="middle"
          dominant-baseline="middle"
          :transform="`rotate(-90 12 ${(plot.top + plot.bottom) / 2})`"
        >
          {{ plot.yTitle }}
        </text>
        <!-- Lines and bars clipped at the plot's edge (half a stroke past it), so an explicit bound cuts them there. -->
        <svg
          v-if="markClip"
          class="ao-chart-clip-marks"
          :x="markClip.x"
          :y="markClip.y"
          :width="markClip.width"
          :height="markClip.height"
          :viewBox="markClip.viewBox"
        >
          <path v-for="(m, i) in plot.bars" :key="`b${i}`" :class="['ao-chart-bar', m.cls]" :d="m.d" />
          <path
            v-for="(m, i) in plot.lines"
            :key="`l${i}`"
            :class="['ao-chart-line', m.cls]"
            :d="m.d"
            fill="none"
            stroke-width="2"
            stroke-linejoin="round"
            stroke-linecap="round"
          />
        </svg>
        <!-- Scatter points get room past the edge, so a point on it shows whole. -->
        <svg
          v-if="pointClip && plot.points.length > 0"
          class="ao-chart-clip-points"
          :x="pointClip.x"
          :y="pointClip.y"
          :width="pointClip.width"
          :height="pointClip.height"
          :viewBox="pointClip.viewBox"
        >
          <template v-for="(m, i) in plot.points" :key="`p${i}`">
            <path class="ao-chart-point-ring" :d="m.d" fill="none" stroke-width="12" stroke-linecap="round" />
            <path :class="['ao-chart-point', m.cls]" :d="m.d" fill="none" stroke-width="8" stroke-linecap="round" />
          </template>
        </svg>
        <line
          v-if="hover?.guide !== undefined && markClip && inside(hover.guide, markClip.x, markClip.width)"
          class="ao-chart-guide"
          :x1="hover.guide"
          :x2="hover.guide"
          :y1="plot.top"
          :y2="plot.bottom"
          stroke-width="1"
        />
        <circle
          v-if="
            hover?.ring &&
            pointClip &&
            inside(hover.ring.x, pointClip.x, pointClip.width) &&
            inside(hover.ring.y, pointClip.y, pointClip.height)
          "
          class="ao-chart-hover-ring"
          :cx="hover.ring.x"
          :cy="hover.ring.y"
          r="8"
          fill="none"
          stroke-width="2"
        />
        <text
          v-for="(l, i) in plot.endLabels"
          :key="`e${i}`"
          class="ao-chart-end-label"
          :x="l.x"
          :y="l.y"
          dominant-baseline="middle"
        >
          {{ l.text }}
        </text>
      </g>
    </svg>
    <div v-if="interactive && plot" ref="readout" class="ao-chart-readout" aria-hidden="true" :hidden="!hover">
      <template v-if="hover">
        <div class="ao-chart-readout-heading">
          <span v-if="hover.headingCls" :class="['ao-chart-swatch', hover.headingCls]"></span>
          <span class="ao-chart-readout-text">{{ hover.heading }}</span>
        </div>
        <div v-for="(row, i) in hover.rows" :key="i" class="ao-chart-readout-row">
          <span v-if="row.cls" :class="['ao-chart-swatch', row.cls]"></span>
          <span class="ao-chart-readout-name">{{ row.name }}</span>
          <span class="ao-chart-readout-value">{{ row.value }}</span>
        </div>
      </template>
    </div>
    <p :id="descId" class="ao-chart-notes">{{ notes }}</p>
    <!--
      The toggle and the table box stay mounted while the data comes and goes, so a redraw never drops focus.
      A spec that can't be read changes only with a new body, so it gets neither: no dead tab stop.
    -->
    <div v-if="interactive" class="ao-chart-actions">
      <button
        v-if="spec"
        ref="toggle"
        type="button"
        class="ao-chart-toggle"
        :aria-expanded="expanded ? 'true' : 'false'"
        :aria-controls="tableId"
        :aria-describedby="message ? `${titleId} ${messageId}` : titleId"
        :aria-disabled="plot ? undefined : 'true'"
        @click="onToggle"
      >
        {{ expanded ? 'Hide Table' : 'Show Table' }}
      </button>
    </div>
    <div
      v-if="interactive && spec"
      :id="tableId"
      ref="tableBox"
      class="ao-chart-table-box"
      role="region"
      :aria-label="`${spec.title}: table`"
      :tabindex="expanded ? 0 : undefined"
      :hidden="!expanded"
    >
      <!-- Every series, drawn or not: the table is the accessible copy of the data (add-report-charts D5). -->
      <ChartTable v-if="expanded" :spec="spec" :series="series" />
    </div>
  </figure>
</template>
