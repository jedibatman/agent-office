# Proposal: Add Report Charts

## Why

Agents can't draw a chart on an agent-office page, so a session asked to show model training results used another tool instead (owner report, 12/6/2026). Done means an agent can publish a report whose Markdown holds charts drawn from structured data, keep them current while a run goes, and the `agent-office` skill tells agents when and how.

## What Changes

- **Chart blocks in Markdown reports.** A fenced code block whose info string starts with the word `chart` holds one JSON object: an id, a type (`line`, `bar` or `scatter`), a title, `x` and `y` axes (label, unit, linear or log scale) and up to 8 series of numbers. The report draws it as a chart in place of the code block. HTML-format reports keep drawing such markup as code.
- **Points inline or from live state.** A chart's series can sit in the block, or in the report's live state under `charts.<id>.series`, which an agent replaces with `agent-office state --patch` as a run goes. Points in state, when present, replace the block's. The chart redraws in place: no new version, the report text, the selection and comment highlights untouched.
- **Our own SVG charts.** A Vue component draws each chart as SVG with axes, gridlines, a legend, line-end labels, a hover read-out and a Show Table toggle that lists every point. Long line series are thinned on screen, keeping each pixel column's first, lowest, highest and last point. No chart library is added.
- **Series colours.** Eight categorical series colours per mode, validated for colour-vision separation and 3:1 contrast on surfaces, become `DESIGN.md` tokens and `--ao-series-*` properties. Scatter charts take at most 3 series, line and bar charts at most 8.
- **The service checks chart blocks and chart state.** Publishing a Markdown report checks every chart block, and a state patch checks `charts`, refusing a bad shape with `InvalidData` naming the path (`body.charts[1].series[0].y`, `charts["loss"].series[0].x`).
- **Comments ignore charts.** Chart text (ticks, labels, the table) is left out of the text comment offsets count, so comments don't drift when a chart is drawn or redrawn, and a selection can't start a comment inside a chart.
- **Previews draw charts.** Page cards and card tiles draw a report's charts, still and inert.
- **Skill and docs.** The skill gains a Charts section (when to chart, the block, live updates, capacity and thinning, one y axis per chart) and report examples; `DESIGN.md` gains the series colours and a Charts component section; the README and roadmap follow.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: chart blocks checked in Markdown report bodies; report state holds `charts`.
- `browser-ui`: charts drawn in reports, from inline or live points; chart accessibility; comment offsets skip charts; previews draw charts; the sanitiser requirement limits its removals to agent markup, since charts drawn by the UI after sanitising hold SVG, ids and classes.
- `visual-identity`: series colour tokens and their contrast.
- `claude-code-plugin`: the skill covers charts; report examples.

## Impact

- **Service:** `crates/ao-core/src/shapes.rs` (chart block and chart state shapes and checks), `crates/ao-core/Cargo.toml` (pulldown-cmark, to find chart blocks), tests in `crates/ao-core/tests/pages.rs`. No route, event, schema or migration change: state is already stored as JSON text.
- **Browser UI:** new `web/src/report/chart/` (spec reading, scales and ticks, thinning, the chart and table components); `web/src/report/sanitize.ts` (chart blocks marked during sanitising), `ReportBody.vue` (charts mounted after the body, redrawn from state), `ReportView.vue` and `web/src/preview/PagePreview.vue` (pass state), `anchor.ts` (skip chart text), `report.css`, `web/src/theme.css`; unit and e2e tests.
- **Docs and plugin:** `DESIGN.md`, `README.md`, `docs/roadmap.md`, `plugin/skills/agent-office/SKILL.md`, `plugin/skills/agent-office/examples/report.data.json` and `report.state.json`.
- **No new runtime dependency** in the UI. The CSP is unchanged.
- **Mermaid diagrams** are out of scope: they move to a follow-up change that starts with a spike (owner decision, 12/6/2026; design D1).
