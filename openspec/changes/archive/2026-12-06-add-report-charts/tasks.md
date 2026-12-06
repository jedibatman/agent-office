# Tasks: Add Report Charts

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for constants, copy and decisions. Groups run in order; each ends with its own tests passing.

"The e2e steps" means, from the repo root: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`.

Branch review tier: T3 (the report sanitiser, the UI's one HTML parser, gains a step; agent-written data reaches a new drawing path). Six reviewers.

## 0. Baseline

Review tier: T0 (no behaviour).

- [x] 0.1 Fetch and confirm `feat/add-report-charts` is on current `origin/main`; if `main` moved, merge it with one merge commit. Re-run the overlap check in `design.md` (Overlap): `keep-submitted-answers` and `add-self-update` may have landed; merge, don't overwrite their `DESIGN.md`, `README.md`, `docs/roadmap.md` or `browser-ui` text
- [x] 0.2 Run the Acceptance Commands; record any failure that also fails on `origin/main` as pre-existing in `design.md` under a Baseline heading
- [x] 0.3 Confirm the plan page's answers to Q1–Q3 are recorded in `design.md` D1. If any answer differs from the recommendation, update D4, D5 or D6, the spec deltas and the named tests first, and re-run `openspec validate add-report-charts --strict`

## 1. Service Checks

Review tier: T2 (a stored shape and an agent-facing error surface).

- [x] 1.1 Write the failing tests in `crates/ao-core/tests/pages.rs`: `publishes_markdown_report_with_chart_blocks`, `rejects_chart_block_naming_its_path`, `rejects_chart_block_that_is_not_json`, `html_report_chart_markup_is_not_checked`, `rejects_bad_chart_spec_fields`, `rejects_chart_series_breaking_type_rules`, `report_chart_state_patches_and_replaces_series`, `rejects_bad_chart_state_naming_its_path`, `republish_report_keeps_chart_state`, and (branch review) `chart_numbers_parse_like_the_browser`, each as its scenario in `specs/page-store/spec.md` says. Run `cargo test -p ao-core --test pages` and expect FAIL
- [x] 1.2 Add `pulldown-cmark = { version = "0.13.6", default-features = false }` to `crates/ao-core/Cargo.toml`. In `crates/ao-core/src/shapes.rs`: the constants from `design.md` Global Constraints; `ChartSpec`, `Axis`, `Series` (strict, `objects_only!`, camelCase, `deny_unknown_fields`; `type` as a `string_choice!`); `pub fn chart_blocks(body: &str) -> Vec<(usize, String)>` (D2: fenced blocks whose info string's first word is `chart`, text concatenated, with their chart index); in `PageData::check` for a Markdown report, `check_text_depth` then parse and check each block (D2 field and series rules, ids unique) with paths from `body.charts[<i>]`; `ReportState.charts: BTreeMap<String, ChartState>` (`ChartState { series: Vec<Series> }`) checked by D4's type-free rules with paths `charts["<id>"]…`, and `"charts"` added to `STATE_MAPS` so serde errors bracket the key. Run `cargo test -p ao-core` and expect PASS
- [x] 1.3 Run `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; commit "Check chart blocks and chart state in reports"

## 2. Series Colours and Design Tokens

Review tier: T1 (tokens and a document).

- [x] 2.1 Write the failing tests in `web/src/design/tokens.test.ts`: `design_md_has_series_colours` (as its scenario), and extend `design_tokens_meet_contrast` with every `series-*` at 3:1 on `surface` in both modes. Run `pnpm --dir web test` and expect FAIL
- [x] 2.2 Edit `DESIGN.md` per `design.md` D8 and D10 (front matter `series-1` … `series-8` in `light` and `dark` with D8's values, a `chart` component; Colors, Components → Charts, Do's and Don'ts); add `--ao-series-1` … `--ao-series-8` to both modes in `web/src/theme.css`. Verify `pnpm --dir web test`, `pnpm --dir web design:lint` (no errors) and `pnpm --dir web typecheck` pass
- [x] 2.3 Commit "Add series colours to DESIGN.md"

## 3. Chart Model

Review tier: T1 (pure functions, no DOM).

- [x] 3.1 Write the failing tests: `web/src/report/chart/scale.test.ts`: `nice_ticks_cover_the_data` (as its scenario), `format_tick_uses_step_decimals_and_compact` (0.25 step → "0.25", 12,000 → "12K"); `web/src/report/chart/thin.test.ts`: `thin_line_keeps_extremes_and_ends` (as its scenario), `thin_line_leaves_short_series_alone`, and (branch review) `thin_line_skips_points_off_the_plot_and_off_a_log_axis` and `thin_line_keeps_a_segment_crossing_the_plot`; (branch review) `nice_ticks_handle_edges` gains thin ranges (one ULP apart, nanosecond timestamps), one value at either end of the doubles, and real millisecond timestamp ranges, as its scenario; `web/src/report/chart/spec.test.ts`: `read_spec_accepts_checked_specs_and_names_problems` (every D2 field; bad JSON gives a problem, never a throw), `resolve_series_prefers_state` (state series replace inline; none gives empty), `check_for_type_reports_problems` (returns `{fatal, hiddenSeries, nonPositive}`: scatter with 5 series and a log zero gives both notes and no fatal; string `x` on a line, a line `x` going down, bar series of different lengths or different `x`, and 101 bar categories are each fatal). Run `pnpm --dir web test` and expect FAIL
- [x] 3.2 Implement `web/src/report/chart/constants.ts`, `spec.ts` (`ChartSpec`, `Series`, `ChartProblem`, `readSpec`, `resolveSeries`, `checkForType`), `scale.ts` (`linearScale`, `logScale`, `niceTicks`, `logTicks`, `formatTick`) and `thin.ts` (`thinLine`) per `design.md` D2–D4 and the Interfaces table. Run `pnpm --dir web test` and `pnpm --dir web typecheck` and expect PASS
- [x] 3.3 Commit "Add the chart model: specs, scales and thinning"

## 4. Chart Component

Review tier: T2 (new drawing of agent data; accessibility).

- [x] 4.1 Write the failing tests in `web/src/report/chart/ReportChart.test.ts` (Vue Test Utils, jsdom with a stubbed `ResizeObserver`): `chart_has_legend_and_end_labels`, `chart_svg_has_summary_name` and `chart_table_lists_every_point`, each as its scenario in `specs/browser-ui/spec.md`; `still_chart_has_no_table_or_listeners` (`interactive: false`); `chart_draws_waiting_and_problem_messages` (D3 copy, for no series, a `ChartProblem` and a fatal type check, each at plot height); `chart_markup_has_no_style_attribute` (no `style` attribute and no `<style>` in the first render's HTML); `chart_ids_follow_index` (two charts with indexes 0 and 1 have distinct table ids and each `aria-controls` names its own table, and each toggle is described by its own caption). Branch review: `state_change_keeps_focus_on_the_table_toggle` (the toggle stays, `aria-disabled`, with focus, when series go or can't be drawn; focus in the open table moves to it); in `web/src/report/chart/layout.test.ts`, `axis_with_near_equal_bounds_still_lays_out` and `timestamp_ranges_keep_distinct_positions`. Run `pnpm --dir web test` and expect FAIL
- [x] 4.2 Implement `web/src/report/chart/ReportChart.vue` and `ChartTable.vue` per D3, D5 and D6 (figure, legend, SVG with `role="img"` and the summary name, axes, gridlines, marks, end labels with `END_LABEL_GAP`, hover guide and read-out positioned through `.style` on a real pointer move using `web/src/ui/pointer.ts`, Show Table / Hide Table with `aria-expanded` and `aria-controls`, waiting and problem messages); add the chart rules to `web/src/report/report.css` using only `--ao-*` properties, including the Show Table button and its `:focus-visible` mark (app styles don't reach the shadow root) and the table box's `max-height: 20rem`. Run `pnpm --dir web test`, `pnpm --dir web typecheck` and expect PASS; `css_uses_only_theme_properties` and `no-html-sinks.test.ts` pass unchanged
- [x] 4.3 Commit "Draw charts as SVG with a legend, read-out and table"

## 5. Report Integration

Review tier: T3 (the sanitiser; comment offsets; live redraw against the hard rule).

- [x] 5.1 Write the failing tests: in `web/src/report/sanitize.test.ts`, `sanitiser_marks_only_markdown_chart_blocks`; in `web/src/report/anchor.test.ts`, `anchor_offsets_skip_chart_text`; new `web/e2e/chart.spec.ts` with `report_draws_chart_blocks`, `html_report_draws_chart_markup_as_code`, `chart_redraws_from_state_patch_without_touching_report`, `chart_waits_then_state_replaces_inline_series`, `chart_type_problems_show_a_message`, `chart_hover_reads_out_nearest_values`, `selection_in_chart_offers_no_comment`, `comment_across_chart_leaves_chart_unhighlighted`, `chart_table_works_from_keyboard` and (branch review) `chart_state_change_keeps_focus`; in `web/e2e/preview.spec.ts`, `report_preview_draws_charts_still`; in `web/e2e/a11y.spec.ts`, `a11y_report_charts_light_and_dark`. Every e2e test fails on any CSP violation: move `watchForScript` from `web/e2e/report.spec.ts` to `web/e2e/harness.ts` and import it in each of these files. The a11y test checks the CSP under the real CSP first, then runs axe with the CSP bypassed. Run the e2e steps and expect FAIL
- [x] 5.2 Implement per D2, D3 and D7: `sanitizeReport(html, options?)` with `{charts?: boolean}` defaulting to off, and `chartSpecText(host)`, in `web/src/report/sanitize.ts` (the call-scoped `beforeSanitizeAttributes` hook removed in a `finally`, empty hosts, spec text in a `WeakMap`); `ReportBody.vue` takes `charts: boolean`, `state: unknown` and `interactive: boolean`, mounts and unmounts `ReportChart` per host with `render()` (passing each host's `index`), and re-renders on state change without refilling; `ReportView.vue` passes `charts` (`data.format === 'markdown'`), `state` and `interactive: true`; `PagePreview.vue` passes the same with `interactive: false`; `anchor.ts` rejects text under `[data-ao-chart]`; the Comment button is not offered for a selection starting or ending inside a chart host; chart hosts are `user-select: none` in `report.css`, and the comment highlight is transparent inside them. Run the e2e steps and expect PASS, including every existing test in `report.spec.ts`, `preview.spec.ts`, `live.spec.ts` and `sanitize.test.ts`
- [x] 5.3 Commit "Draw chart blocks in Markdown reports, live from state"

## 6. Skill, Examples and Docs

Review tier: T1 (docs and examples).

- [x] 6.1 Write the failing tests: in `crates/agent-office/tests/plugin_files.rs`, `skill_covers_charts` and `skill_has_page_examples` extended to `report.data.json` and `report.state.json`; in `crates/agent-office/tests/cli.rs`, `plugin_skill_examples_publish` extended to publish the report example with its state and read the state back. Run `cargo test -p agent-office --test plugin_files --test cli` and expect FAIL
- [x] 6.2 Edit `plugin/skills/agent-office/SKILL.md` per D9 (Charts in Reports section; the report row and the Page Patterns list mention charts; Update Live State lists `charts` for reports); add `plugin/skills/agent-office/examples/report.data.json` and `report.state.json`; update `README.md`'s report notes; in `docs/roadmap.md` add the Report charts row (linking this change, "In progress on `feat/add-report-charts`") and a Report diagrams (Mermaid) row, "Planned: follow-up change starting with a spike under the real CSP", and note under the table the owner's direction from plan approval (12/6/2026): give agents more open-ended ways to customise pages. Run `cargo test --workspace` and expect PASS
- [x] 6.3 Commit "Teach agents to chart in reports"

## Acceptance

From the repo root, all must pass:

- `cargo test --workspace`
- `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check`
- `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`
- `pnpm --dir web design:lint` (no errors)
- `openspec validate add-report-charts --strict`

After merge (owner's yes needed, it changes the machine): rebuild, `agent-office service install`, then publish a test report with the skill's example and patch its chart a few times, and check in the owner's browser: the charts in light and dark, the hover read-out, the table, a live patch redrawing without moving a comment highlight, and the chart in the page list's preview. Delete the test page afterwards.
