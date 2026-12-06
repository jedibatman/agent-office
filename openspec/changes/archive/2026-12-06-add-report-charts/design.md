# Design: Add Report Charts

## Context

See `proposal.md` for why. Sources: the owner's answers on the design page `charts-where` (versions 1–4, D1), `DESIGN.md` (Blueprint), the main specs in `openspec/specs/` (`page-store`, `browser-ui`, `visual-identity`, `claude-code-plugin`), the report path in `crates/agent-office/src/service/browser_api.rs` and `web/src/report/`, the CSP in `crates/agent-office/src/service/shell.rs`, and three independent read-only investigations run before the renderer question was put to the owner (renderer libraries against the CSP, Mermaid against the CSP, the report data path and limits; summarised in D1 and the Review Record). The clean-room rule holds: nothing here comes from It.

**Shape of the change.** The service learns to check chart blocks in Markdown report bodies and a `charts` key in report state. The UI marks chart blocks while sanitising, mounts its own SVG chart component where each block was, feeds it the block's points or the report's live state, and keeps chart text out of comment offsets. No route, event, schema, CSP or dependency change in the UI; the service crate `ao-core` gains `pulldown-cmark`, which `agent-office` already uses.

**Names.** A **chart block** is the fenced code block in the Markdown; a **chart spec** is its JSON; **chart state** is `state.charts`; the **chart host** is the element the UI puts where the block was; `ReportChart` is the component.

## Goals / Non-Goals

**Goals:**
- An agent publishes a Markdown report with line, bar and scatter charts from structured data.
- An agent keeps a chart current during a run by patching state; the chart redraws without a new version and without disturbing the report, the selection or comment highlights.
- Charts follow `DESIGN.md` in light and dark, are readable without colour (legend, labels, hover, table), and fit the CSP as it is.
- The service refuses a bad chart at publish or patch time with a path the agent can act on.
- The skill tells agents when to chart, how, and how to stay inside the size limits.

**Non-Goals:**
- Mermaid or any other diagram blocks (follow-up change, D1).
- Charts in HTML-format reports, or in any page type other than report.
- Time or date axes, two y axes, stacked or area charts, pie charts, zoom and pan, export.
- Appending points to a series (merge patch replaces arrays whole; D4).
- Comments anchored on a chart.

## Decisions

### D1. Owner Choices (12/6/2026)

Asked on the options page `charts-where`, four rounds:

| Version | Question | Pick | Note |
|---|---|---|---|
| v1 | Where charts live | Chart blocks in reports | "support for mermaid embedded in markdown seem like a good idea or add here" |
| v2 | Mermaid: this change or next | Same change, second slice | |
| v2 | How a report chart gets its points | Inline, or from live state | |
| v4 | How charts are drawn | Our own SVG charts | |
| v4 | Mermaid: keep it in this change | Follow-up change, starting with a spike | Reverses the v2 pick |

**Why v4 reversed v2.** After v3 the owner asked for peer review and independent discovery at every stage (12/6/2026). Three read-only subagents then investigated. The Mermaid one found that Mermaid 12.4.1 can't render under this CSP as shipped: every render writes a `<style>` element's `innerHTML` with a plain string, which Trusted Types blocks; it would need a maintained patch to Mermaid, HTML labels off, a second sanitising pass, its styles moved into an adopted sheet, and about 5.4 MB added to a 348 KB UI, with an EPL-2.0 part (`elkjs`). The owner then moved Mermaid to a follow-up change that starts with a spike under the real CSP. The renderer investigation agreed with SVG (it found no CSP blocker in uPlot 1.6.32 or Chart.js 4.6.2 either, but both draw on canvas, which can't take CSS colours and gives screen readers nothing). The data-path investigation corrected the capacity figures (D4) and found the comment-offset problem (D7).

The plan page asks Q1–Q3 before implementation (D4, D6, D5).

**Plan approval (12/6/2026).** The owner approved the plan on `add-report-charts-plan` (version v1) with every recommended pick: Q1 keep chart state on a new version (D4), Q2 legend and line-end labels (D6), Q3 the table lists every point (D5). Approval covers implementing the change and archiving it on the branch once review is clean. The owner's note: "these sorts of decisions are what ultimately constrain the agent.. we should be striving for enabling them to use the tool by giving them more open ended capabilities to customize the experience.. I approve for now, but my intuition tells me this will likely not be good enough over time." This change stays as approved; more open-ended, agent-customisable pages are a direction for later changes, recorded in the roadmap row (group 6).

### D2. Chart Blocks

- **Syntax.** In a report whose `format` is `markdown`, a fenced code block (backticks or tildes) whose info string's first word is exactly `chart` holds one JSON object, the chart spec. "First word" is the info string up to its first space, as pulldown-cmark's HTML renderer splits it for the `language-` class (so `chart x` is a chart block and `chart\tx` is not, on both sides). Any other fenced block is untouched. Indented code blocks never hold charts.
- **HTML reports** draw such markup as code: no chart, no check. The skill says to use Markdown for charts.
- **Chart spec** (camelCase, unknown fields refused):

  ```json
  {"id": "loss", "type": "line", "title": "Training Loss",
   "x": {"label": "Step"}, "y": {"label": "Loss", "unit": "nats", "scale": "log"},
   "series": [{"name": "train", "x": [0, 100, 200], "y": [2.31, 1.42, 1.10]},
              {"name": "validation", "x": [0, 100, 200], "y": [2.35, 1.61, null]}]}
  ```

  - `id` (required): 1–64 of `[a-z0-9-]`, unique among the report's chart blocks. It keys chart state.
  - `type` (required): `line`, `bar` or `scatter`.
  - `title` (required): 1–200 characters; the figure's caption and accessible name.
  - `x`, `y` (optional objects): `label` (at most 80 characters), `unit` (at most 24), `scale` (`linear`, the default, or `log`), `min`, `max` (finite numbers; `min` below `max` when both are given). A bar chart's `x` takes only `label` and `unit`.
  - `series` (optional): at most 8 (line, bar) or 3 (scatter) series, each `{"name", "x"?, "y"}`:
    - `name`: 1–80 characters, unique within the chart.
    - `y`: numbers or `null` (a gap: a break in a line, no bar, no point), at most 50,000.
    - `x`: numbers for line and scatter, strings (categories, each 1–80 characters) for bar; same length as `y`. Omitted, the points sit at positions 1, 2, 3 … (categories "1", "2", "3" … for bar).
    - Line: `x` never goes down. Bar: every series has the same length and the same `x` (or none), at most 100 categories.
  - A chart with no `series`, and none in state, shows "Waiting for data".
- **Where blocks are found (service).** `ao-core` parses a Markdown report's body with `pulldown-cmark` (the same options the renderer uses: tables and strikethrough) and takes each `CodeBlock(Fenced(info))` whose first word is `chart`, concatenating its text events. Its JSON is depth-scanned (`check_text_depth`) then parsed strictly, with `serde_json`'s `float_roundtrip` feature so every decimal rounds to the nearest double, as the browser's `JSON.parse` does (without it, a block the service accepts could break the UI's x-order or `min` below `max` checks); any failure is `InvalidData` with a path from `body.charts[<i>]`, where `<i>` counts chart blocks in body order: `body.charts[2]` (not JSON, or not an object), `body.charts[0].series[1].y`, `body.charts[1].id` (duplicate). The report's existing 512 KiB, depth and node limits still apply to the whole data; the body is one string, so only bytes bind.
- **Where blocks are found (UI).** The service renders the block as it does today (`<pre><code class="language-chart">`). `sanitizeReport(html, options?)` takes `{charts?: boolean}` (default `false`, so existing calls keep their meaning). With `charts: true` it adds a DOMPurify `beforeSanitizeAttributes` hook for that call only (added before `sanitize`, removed with `removeHook` in a `finally`): a `code` element whose `class` is exactly `language-chart` and whose parent is a `pre` adds that `pre` to a record kept for that call only, before `class` is stripped. No attribute is added to agent markup. DOMPurify 3.5.1 visits the `pre` before its `code` and, with `RETURN_DOM_FRAGMENT`, moves the nodes it walked into the returned fragment (it also moves, not copies, the children of an element it removes), so each recorded `pre` is the element in the fragment. After sanitising, each recorded `pre` the fragment still contains (`fragment.contains`; a block inside a removed `<template>` makes no host) is replaced by an **empty** chart host (`<div data-ao-chart>`, made by our code; agent markup can't carry data attributes). The spec text (the `pre`'s `textContent`) is kept out of the DOM, in a module `WeakMap<Element, string>` that `chartSpecText(host): string | undefined` reads. `sanitizeReport` still returns a `DocumentFragment`. A forged `title="ao-chart"` or `data-ao-chart` makes no host. Raw HTML `<pre><code class="language-chart">` written inside Markdown (which the service doesn't check) does, yielding only a chart its author could have written as a block, and the UI checks it with `readSpec` like any block. With charts off (HTML reports) nothing is marked.
- A spec the UI can't read (it should not happen for checked data) is passed to `ReportChart` as a `ChartProblem`, which draws "This chart can't be drawn: <reason>", never the raw text.

### D3. Drawing

- **Component.** `web/src/report/chart/ReportChart.vue` takes `spec: ChartSpec | ChartProblem`, `series: Series[]` (resolved, D4), `interactive: boolean` and `index: number` (the host's position in the report, for element ids). It draws a `<figure>`: a legend (two or more series), the SVG plot, notes, a Show Table toggle (interactive only) and the table; caption from `title`. A `ChartProblem`, or a fatal `checkForType` result, draws "This chart can't be drawn: <reason>" in place of the plot.
- **Mount.** `ReportBody` mounts one `ReportChart` per host with Vue's `render(h(ReportChart, props), host)` after each fill, re-renders it with new props when `state.charts` changes (compared as JSON; Vue patches in place), and unmounts every host (`render(null, host)`) before each refill and on unmount. Each `render()` is its own root without app context, so `useId()` would repeat across charts: element ids inside a chart are built from `index` (`ao-chart-<index>-table`, `ao-chart-<index>-desc`). The shadow root's adopted sheet (`report.css`) styles the charts; no `<style>` element.
- **Style attributes.** The markup a chart first draws has no `style` attribute. The only run-time styling is the read-out's position, set through `element.style` (CSSOM, which the CSP allows) on pointer moves; chart components don't use Vue `:style`. The table's height cap is a `report.css` rule.
- **Size.** The SVG is as wide as the report column (a `ResizeObserver` on the host, disconnected on unmount; 640 px until measured) and `CHART_HEIGHT` 240 px tall. Margins leave room for tick labels: left at least 56 px, grown to fit the widest y tick label plus the rotated y title when there is one (so "-1,500" never runs into the title), bottom 40 px, top 8 px, right 16 px plus the widest line-end label (line charts with 1–4 series). Label widths are estimated as characters × 0.6 em at the tick font size, never measured, so layout is the same in jsdom and the browser. The waiting and "can't be drawn" boxes take the same height as a plot, so data arriving doesn't move the text below; notes sit in a line below the plot that is always present (empty when there is nothing to say). The one exception is the legend row, which appears above the plot once a chart has two or more series.
- **Different x positions.** When a line chart's series have different `x` values, the hover snaps to the nearest x among all series and the read-out lists only series with a point at that x; the table has one row per distinct x (all series, sorted), with blank cells where a series has no point. A line series that repeats an x reads out its first value there; the table lists every one.
- **In small previews** the chart draws at the same 240 px inside the scaled frame; the frame's clipping decides how much shows. A preview measures its width once at mount (no `ResizeObserver`), so `ReportBody` must mount charts after the sanitised fragment is in the shadow root, where the host has its width.
- **Axes and ticks.** Linear scales use "nice" ticks (steps of 1, 2 or 5 × 10ⁿ) covering the data (or `min`/`max`), about `width / 96` on x and 5 on y; log scales tick at powers of ten (and 2 and 5 between them when fewer than 3 decades). Tick labels: `Intl.NumberFormat` with the decimals the step needs, one notation per axis chosen from the ticks it shows: compact (12K) when any is 10,000 or more, scientific (2E15) when any is 1e15 or more, so "5,000" never sits beside "10K". Axis titles: `label` plus ` (unit)`. One y axis per chart, always. A linear range too thin beside its values to step through (at most 1e-15 of its largest value: ends only a few doubles apart, such as 0.3 and 0.30000000000000004, or two nanosecond timestamps 256 apart) is padded like a single value, by half its value but at least the smallest double and never past the largest. A real range stays: a millisecond of nanosecond timestamps is about 6e-13 of its values. A step whose tick indices a double can't count exactly, that would make more than 1,000 ticks, or whose end ticks pass the largest double is never picked; with none left, the ticks are the two ends, so tick making always ends and every tick is finite.
- **Marks** (from the `dataviz` skill's mark specs), clipped at the plot's edge (lines and bars at most 1 px past it, half a line's stroke; scatter points 6 px, so a point on the edge shows whole): lines 2 px, round joins; scatter points 8 px across with a 2 px surface ring, drawn as one `<path>` per series of zero-length round-capped segments; bars grouped per category, 2 px gap between bars, top corners rounded 4 px, anchored to a zero baseline (or the axis bottom when zero is out of range); gridlines on y ticks in `--ao-line` 1 px; axis baseline `--ao-control`; tick and axis text `--ao-muted` in `label-sm`'s size without its weight.
- **Identity never by colour alone.** A legend (HTML list: a swatch and the name, in text ink) when there are two or more series; line charts with 1–4 series also label each line at its last drawn point, pushed apart to at least `END_LABEL_GAP` 14 px; the hover read-out and the table name every series.
- **Hover** (interactive only). Line and bar: a pointer over the plot snaps to the nearest x position (category for bar), draws a 1 px `--ao-control` vertical guide, and shows a read-out box: the x value, then each series' swatch, name and y at that x (`maximumSignificantDigits: 4`, unit appended). Scatter: the nearest point within `HOVER_RADIUS` 24 px is ringed and the read-out shows its series, x and y. The box is an absolutely placed `div` positioned through `.style` (CSSOM), kept inside the figure: it opens on the side of the pointer with more room and is at most half the figure wide, with long names ending in an ellipsis. It appears only on a real pointer move (the shared `web/src/ui/pointer.ts` rule) and hides on leave.
- **Table** (interactive only). "Show Table" (`aria-expanded`, `aria-controls`) reveals a `<table>` with a caption, one row per x position (category for bar) and one column per series, every point (not thinned), including scatter series past the third that the plot doesn't draw, in a box at most 20 rem tall that scrolls. "Hide Table" folds it. The toggle is described by the chart's caption (`aria-describedby`), so each chart's toggle is told apart. The toggle and the table box stay mounted whenever an interactive chart's spec reads, so a state change never takes them from under focus: with no plot (waiting, or series its type can't draw) the toggle is `aria-disabled="true"` (never `disabled`, which drops focus), is also described by the message, and does nothing, and the table hides; whether the person opened it is kept, so it shows again with the next drawable data. Focus inside a table that hides moves to its toggle (`preventScroll`), never to the page. A spec that can't be read (`ChartProblem`) changes only with a new body, so it draws no toggle or table box: no dead tab stop.
- **Accessibility.** The SVG has `role="img"` and an `aria-label` summary: "<Type> chart, <title>: <n> series, <points> points; <x label> from <min> to <max>; <y label> from <min> to <max>". Plot internals are `aria-hidden`. The read-out is not announced; the table is the keyboard and screen reader route.
- **Thinning** (`thin.ts`). A line series with more than `2 × plot width` points is drawn from, per pixel column, its first, lowest, highest and last point, in x order, with the series' own first and last point always kept; gaps (`null`, and on a log y axis values at or below zero) stay gaps and are never a column's extreme. Points past an explicit x bound never take an edge column's slots; one is kept only beside a point on the plot, or beside one past the other edge, so the line still runs to the edge and a segment crossing the whole plot stays. Scatter and bar are never thinned. Hover and the table use the full data.
- **Log scale.** Points with a value of 0 or less on a log axis are skipped, and the figure says "<n> points at or below zero aren't shown on the log scale".
- **Caps the service can't check in state** (D4) come from `checkForType(spec, series): {fatal: string | null, hiddenSeries: number, nonPositive: number}`. Notes, which can both apply while the chart draws: a scatter chart with more than 3 series draws the first 3 and says "<n> more series aren't drawn; scatter charts show at most 3" (`hiddenSeries`); log-scale values at or below zero are skipped with D3's log note (`nonPositive`). Fatal, drawn as "This chart can't be drawn: <reason>": strings in a line or scatter `x`, numbers in a bar `x`, a line `x` that goes down, bar series of different lengths or different `x`, or more than 100 bar categories.
- **Updates.** A state change re-renders only the chart. No transition or animation; the drawing changes at once (`prefers-reduced-motion` needs nothing extra).
- **Previews.** `PagePreview` passes the preview's `state` to `ReportBody`, which draws charts with `interactive: false`: no hover, no table toggle. The frame is inert and hidden as today.

### D4. Chart State

- **Shape.** `ReportState` gains `charts` (optional): an object keyed by chart id (`[a-z0-9-]{1,64}`), each value `{"series": [...]}` with the D2 series shape and these type-free checks: at most 8 series, names unique, `y` numbers or `null`, `x` all numbers or all strings, same length as `y`, at most 50,000 points per series. Errors name the path: `charts["loss"].series[0].x`.
- **Resolution.** For each chart block, the UI draws `state.charts[id].series` when that key exists, else the block's `series`, else "Waiting for data". State never merges with the block's series; it replaces them.
- **Live updates.** An agent sends `{"charts": {"loss": {"series": [...]}}}`; the merge patch replaces that chart's `series` array whole (RFC 7396), so each update resends the full series. `null` removes a chart's state (the block's own series show again).
- **Republish (Q1).** A new version keeps `charts`, as it keeps every key but `status`, `result` and `closed` (page-store, Seeded State and Republish Rules, unchanged). The skill tells agents to null keys a new version no longer uses. Recommended over clearing `charts` on republish, which would blank a live chart each time an agent rewrites the text around it.
- **Capacity.** State is limited to 20,000 JSON values and 512 KiB. Columnar `x` and `y` arrays cost one value per number, so a page's state holds about 9,900 x/y points across all its charts (about 19,900 with `y` only). Inline points in a Markdown body cost bytes only: about 25,000–30,000 points. The skill tells agents to thin a long run to about 2,000 points per series and to drop `x` when the positions are 1, 2, 3 ….
- **Cost per update.** Each patch makes open report pages re-read the page (the existing event rule), about 100 KB at the cap. The skill advises patching no more often than every few seconds.

### D5. The Table Shows Every Point (Q3)

The table lists every point, unthinned, built only when opened, for every series (scatter series past the third included, though the plot draws only three). At the state cap that is about 9,900 rows across a page's charts; a single inline chart can reach 50,000 rows per series. Recommended: every point, since the table is the accessible copy of the data. The alternative caps the table at 2,000 rows with a "first 2,000 of n rows" line.

### D6. Line-End Labels (Q2)

Line charts with 1–4 series label each line at its end (the `dataviz` method: identity never by colour alone, a legend plus selective direct labels), pushed apart vertically so they never overlap, and the plot's right margin grows to fit the widest label (at most 25% of the width; longer names end in an ellipsis, whole in the legend). Recommended. The alternative is legend only, which leaves colour as the main link between a line and its name while reading the plot.

### D7. Comments Skip Charts

- `anchor.ts`'s `textNodes` walker shows `SHOW_ELEMENT | SHOW_TEXT` with a filter that returns `FILTER_REJECT` for an element carrying `data-ao-chart` (skipping its whole subtree), `FILTER_SKIP` for any other element and `FILTER_ACCEPT` for text, so `anchorOf`, `rangeOf` and `locate` count only report text. Drawing, redrawing or opening a chart's table never moves another comment's offsets.
- Chart hosts are `user-select: none`, except the open table's box (`user-select: text`), so its values can be selected and copied. A selection that starts or ends inside a chart host offers no Comment button (`anchorOf` returns null for it).
- A comment's highlight range starts and ends in report text, but one quoting text on both sides of a chart runs across its host. `report.css` sets the comment highlight transparent on a chart host and everything in it, so only report text is painted (`comment_across_chart_leaves_chart_unhighlighted`). A chart redraw replaces nodes only inside its host, so no range's ends move.

### D8. Series Colours

- Eight categorical colours per mode, in fixed order and never cycled (the `dataviz` skill's method: categorical hues assigned in order, colour follows the entity). The light set darkens four of the `dataviz` reference hues so each meets 3:1 on `surface`; the dark set is the reference dark set. Both were run through the skill's `validate_palette.js` on this repo's surfaces (12/6/2026):

  | Token | Hue | Light | Dark |
  |---|---|---|---|
  | `series-1` | blue | `#257DE0` | `#338CED` |
  | `series-2` | orange | `#D9581A` | `#E76624` |
  | `series-3` | aqua | `#00967A` | `#00A888` |
  | `series-4` | yellow | `#B98200` | `#D28E05` |
  | `series-5` | magenta | `#D6508C` | `#E24D8B` |
  | `series-6` | green | `#008A17` | `#0AAC23` |
  | `series-7` | violet | `#6A4CE2` | `#9887EF` |
  | `series-8` | red | `#E03A3B` | `#EB6263` |

  Results: light on `#FFFFFF` passes every check (worst adjacent colour-blind ΔE 10.3, normal-vision ΔE 18.9, all ≥ 3:1); dark on `#111A2B` and `#0B111E` passes every check (worst adjacent ΔE 10.1 and 21.1, all ≥ 3:1). Light `series-4` is 2.96:1 on `bg` (`#EDF1F7`); charts sit on `surface`, so the contrast rule names `surface` only. The first three slots also pass with every pair compared, in both modes, which is why scatter (where any two series can sit side by side) is capped at 3.
- They become `DESIGN.md` tokens (`colors.light.series-1` … and `colors.dark.series-1` …) and `--ao-series-1` … `--ao-series-8` in `web/src/theme.css`. The swatches in the legend and read-out use the same properties.
- **Clash with UI colours.** `series-4` (yellow) and `series-8` (red) sit near `waiting` and `danger`. Inside a report's chart they mean only "series 4" and "series 8"; `DESIGN.md` says so, and the UI's waiting and danger meanings stay in the UI chrome.

### D9. Skill

`SKILL.md` gains **Charts in Reports**: chart data the owner should see goes in a Markdown report's chart block, never another charting tool; the spec (D2) and an example; live points through `state --patch` (D4) with a patch example; capacity and thinning; one y axis per chart (two measures → two charts); series caps; keys surviving republish; patching every few seconds at most. The type table's report row mentions charts. Examples: `examples/report.data.json` (a Markdown report with a line and a bar chart) and `examples/report.state.json` (chart state for the line chart), published by `plugin_skill_examples_publish`.

### D10. Docs

- `DESIGN.md`: front matter `series-1` … `series-8` in both modes and a `chart` component (surface, muted text, `label-sm`); Colors (the series set and its rule), Components → Charts (marks, legend, end labels, hover, table, empty and error states), Do's and Don'ts (one y axis; never colour alone; series colours only inside charts).
- `README.md`: the report section says reports can hold charts.
- `docs/roadmap.md`: a Report charts row linking this change, and a planned Report diagrams (Mermaid) follow-up that starts with a spike.

## Global Constraints

- CSP unchanged: no `<style>` element, and no style attribute in markup a chart first draws; the read-out's run-time position only through `element.style` (CSSOM), never Vue `:style` in chart components; every colour from a `--ao-*` property (`css_uses_only_theme_properties`); no new HTML sink (`no-html-sinks.test.ts` passes unchanged in what it allows); DOMPurify stays the only HTML parser.
- No new runtime dependency in `web/`. `ao-core` gains `pulldown-cmark = { version = "0.13.6", default-features = false }` (the version `agent-office` pins) and turns on `serde_json`'s `float_roundtrip` feature (D2), which Cargo unifies across the workspace.
- Constants (`web/src/report/chart/constants.ts`, mirrored in `crates/ao-core/src/shapes.rs` where the service checks them): `CHART_ID` `^[a-z0-9-]{1,64}$`, `MAX_SERIES = 8`, `MAX_SCATTER_SERIES = 3`, `MAX_BAR_CATEGORIES = 100`, `MAX_POINTS_PER_SERIES = 50_000`, `MAX_CHART_TITLE_CHARS = 200`, `MAX_AXIS_LABEL_CHARS = 80`, `MAX_UNIT_CHARS = 24`, `MAX_SERIES_NAME_CHARS = 80`, `MAX_CATEGORY_CHARS = 80`; UI only (the margins in `layout.ts`: left 56 px minimum, grown to fit y tick labels and title): `CHART_HEIGHT = 240`, `CHART_FALLBACK_WIDTH = 640`, `X_TICK_SPACING = 96`, `Y_TICKS = 5`, `HOVER_RADIUS = 24`, `END_LABEL_GAP = 14`, `END_LABEL_MAX_SHARE = 0.25`, `LABEL_CHAR_EM = 0.6`, `THIN_FACTOR = 2`; CSS only: the table box's `max-height: 20rem` in `report.css`.
- UI copy (our own words): "Show Table", "Hide Table", "Waiting for data", "This chart can't be drawn: <reason>", "<n> points at or below zero aren't shown on the log scale", "<n> more series aren't drawn; scatter charts show at most 3".
- The hard rule: a state patch, a redraw or a resize never moves focus, scrolls the view, or changes the report text, the selection or comment highlights. The one move: focus inside a chart's table that a patch hides goes to that chart's toggle (D3), never to the page.

## Interfaces per Task Group

| Group | Consumes | Produces |
|---|---|---|
| 1 Service checks | D2, D4 | `shapes::ChartSpec`, `shapes::Axis`, `shapes::Series`, `shapes::ChartState`, `shapes::chart_blocks(body) -> Vec<(usize, String)>`, report data check over chart blocks, `ReportState.charts` and its checks, `"charts"` in `STATE_MAPS` |
| 2 Series colours and docs tokens | D8, D10 | `DESIGN.md` `series-*` tokens and `chart` component, `--ao-series-*` in `theme.css` |
| 3 Chart model | D2, D3, D4 | `web/src/report/chart/constants.ts`; `spec.ts`: `readSpec(text): ChartSpec \| ChartProblem`, `resolveSeries(spec, state): Series[]`, `checkForType(spec, series): {fatal: string \| null, hiddenSeries: number, nonPositive: number}`; `scale.ts`: `linearScale`, `logScale`, `niceTicks`, `logTicks`, `formatTick`; `thin.ts`: `thinLine(xs, ys, pixelsWide, toPixel, drawable?)` |
| 4 Chart component | group 3, D3, D5, D6 | `ReportChart.vue` (`spec: ChartSpec \| ChartProblem`, `series`, `interactive`, `index`), `ChartTable.vue`, `layout.ts` (pure layout: axes, marks, end labels, summary, hover, table rows); `formatTick` gains an optional per-axis `notation` (`notationFor`) |
| 5 Report integration | groups 3–4, D2, D7 | `sanitizeReport(html, {charts?})` and `chartSpecText(host)`, `ReportBody` `charts`, `state` and `interactive` props, chart mounting, `anchor.ts` chart filter, `ReportView` and `PagePreview` passing them, `watchForScript` in `web/e2e/harness.ts` |
| 6 Skill, examples, README, roadmap | all | `SKILL.md` Charts in Reports, `examples/report.data.json`, `examples/report.state.json`, README, roadmap rows |

## Review Focus

- The sanitiser: the chart step runs only for `{charts: true}`, only marks a `pre` whose child `code` has exactly `language-chart`, adds no attribute to agent markup, and leaves every existing hostile-report test passing; DOMPurify's hooks don't leak between calls.
- No HTML sink, `<style>` or style attribute added; CSP violations in e2e stay zero.
- Offsets: chart text never counts toward a comment's `start`/`end`; a redraw never moves a highlight; selection inside a chart offers no Comment.
- Server and UI agree on the spec: every field and limit checked in Rust is the one the UI reads; the type-specific checks the service can't make on state are drawn as "can't be drawn", never a crash.
- Thinning keeps extremes and gaps; hover and table use full data.
- Mount lifecycle: every chart unmounted on refill and unmount; no leaked `ResizeObserver`.
- Previews: inert, static, no listeners.

## Risks / Trade-offs

- **Patch cost.** A training run patching once a second makes each open report re-read up to about 100 KB per patch. Accepted for one local user; the skill advises every few seconds.
- **No appends.** Each update resends whole series. Accepted: merge patch semantics are a page-store rule, and capacity keeps payloads small.
- **Type checks split.** The service checks state without knowing each chart's type, so some mistakes (strings in a line chart's `x`) surface only on the page. Accepted; the agent sees the chart's message on the page.
- **Forgeable placeholder.** A forged `title="ao-chart"` or `data-ao-chart` makes no host. Only raw HTML `<pre><code class="language-chart">` written in Markdown does; it yields only a chart the same author could write as a block, and the UI checks it with `readSpec` like any block.
- **Large tables.** Opening the table of a 50,000-point inline chart builds that many rows. Q3.
- **Series 4 and 8 near waiting and danger.** D8.
- **Rolling the service back.** Fail-forward. An older binary doesn't know `charts` in report state, so on a report that holds it every state patch is refused until the agent sends `{"charts": null}`; text and other pages are unaffected.
- **No cap on chart blocks per report.** Accepted. The 512 KiB body bounds them (about 10,000 tiny blocks, each its own Vue root and `ResizeObserver`, all redrawn on each state patch); an HTML report can already build a DOM that large, and the owner favours open-ended capability (D1 direction).

## Assumptions

- No existing report holds a ```` ```chart ```` block that its author meant as code; one that does starts drawing as a chart (or failing the publish check on its next version only; stored versions aren't re-checked).
- Vue's `render()` into hosts inside a shadow root patches in place and picks up the adopted sheet, as components drawn by the app do.
- Chromium (the e2e browser) supports `ResizeObserver`, `Intl.NumberFormat` compact notation and `NodeFilter` rejection inside shadow roots, as the owner's browser does.

## Overlap

Checked 12/6/2026 against `origin/main` at `5ee3acd`: no open PRs. `feat/keep-submitted-answers` (OpenSpec change `keep-submitted-answers`, not yet committed) also edits `browser-ui`, `DESIGN.md`, `README.md` and `docs/roadmap.md` (answer forms, not reports): conflict risk in prose only; whichever lands second merges `main` once. `feat/add-release-builds` (`add-release-builds`, `add-self-update`) adds `browser-ui` and `notifications` deltas about updates: no shared requirement. No ordering dependency.

## Baseline

At `631dfc1` (this branch with `origin/main` at `9977d98` merged) every acceptance command passed: `cargo fmt --check`, clippy, `cargo test --workspace`, the web build, typecheck, 171 unit tests, design lint (0 errors) and 148 e2e tests.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| Discovery (12/6/2026) | Three fresh subagents, read-only: renderer libraries against the CSP; Mermaid against the CSP; report data path and limits | Not a plan review. Agreed on SVG; Mermaid needs a patched library (owner moved it to a follow-up); capacity corrected to about 9,900 state points; chart text must stay out of comment offsets | D1, D4 and D7 written from them |
| Builder check (12/6/2026) | Fresh general-purpose subagent reading the design as its builder | 0 beyond Q1–Q3. Minor: series with different x positions, the waiting box's height, charts in small tiles, the unchecked raw-HTML route | D3 settles the first three as this plan's calls; D2 already accepts the fourth |
| 1 (12/6/2026) | Fresh general-purpose subagent, adversarial plan review | 3: the sanitiser requirement (no SVG, ids or classes in the shadow root) was not modified though charts put all three there; "no style attribute" contradicted the read-out positioned through `.style`; `checkForType` returned one problem though its notes can apply together, and `ReportChart` couldn't draw a spec that failed to read | MODIFIED Reports Are Sanitised Into a Shadow Root (removals apply to agent markup); the rule is no style attribute in first-drawn markup, positions only through CSSOM, no `:style` in charts, the table cap in CSS; `checkForType` returns `{fatal, hiddenSeries, nonPositive}` and `ReportChart` takes `ChartSpec \| ChartProblem`. Minor (15): empty hosts with spec text in a `WeakMap`; ids from the host index; `"charts"` in `STATE_MAPS` and a string-`y` state case; the exact error path; "first word" split on spaces as the renderer does; task 0.3 gates Q1–Q3; label widths estimated; Show Table styled in `report.css`; `watchForScript` moved to the harness; `{charts}` optional; the walker's `SHOW_ELEMENT` filter; waiting and error boxes at plot height with a fixed notes line; bar category and `x` checks in the UI; scenario wording, unknown fields and mark asserts; Interfaces and proposal aligned; non-null points counted when thinning |
| 2 (12/6/2026) | Same reviewer, confirmation pass | 1 new: the sanitiser marking requirement and its scenario still said the host holds the spec text, against D2's empty host and `WeakMap`. Minor: `chart_has_legend_and_end_labels` asserted a bar chart it didn't draw | Requirement and scenario say an empty host whose text `chartSpecText` returns; the scenario draws a bar chart. Every other round 1 fix confirmed |
| 3 (12/6/2026) | Same reviewer, confirmation pass | 0. Both round 2 fixes confirmed; no new contradiction | None. The reviewer stated no further material findings |
| Task groups 1–6 (12/6/2026) | One fresh reviewer per group, each in a scratch worktree, then a confirmation pass on the fix commit | Group 3: 2 (tick maths threw on tiny ranges; locale-dependent tests). Group 4: 2 (one axis mixed "5,000" and "10K"; a still-chart listener test that couldn't fail). Group 5: 1 (D2, Review Focus, Risks and a scenario still described the `title` marker). Groups 1, 2, 6: 0 | Fixed by each group's implementer or the coordinator; every group ended with no further material findings |
| Branch review, cycle 1 (12/6/2026) | Tier T3: six independent reviewers over `47e1c22..71216c5`, each in its own scratch worktree, plus one verifier | 4, all confirmed: `niceTicks` looped without end on a range tiny next to its values; a state patch that emptied a chart dropped focus to the body; `serde_json` without `float_roundtrip` read some decimals one ULP off the browser; the HTML half of `html_report_chart_markup_is_not_checked` couldn't fail. 13 minor | All four fixed test-first; 10 minor fixed, 2 recorded as Risks, 1 a D3 note (`87fbfab`) |
| Branch review, cycle 2 (12/6/2026) | Fresh reviewer, confirmation pass over `71216c5..87fbfab` | 1 new: the flat-range cutoff (1e-12) collapsed real nanosecond and microsecond timestamp ranges. 4 minor | Cutoff lowered to 1e-15 and the step checks moved into the step loop; minor fixed (`8f8c4b3`) |
| Branch review, cycle 3 (12/6/2026) | Same reviewer, confirmation pass over `87fbfab..8f8c4b3` | 0. Minor: no test pinned the safe-integer step check | Test added and shown to fail without the check (`b4dfb40`). The reviewer stated no further material findings |
