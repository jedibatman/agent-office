## ADDED Requirements

### Requirement: Charts in Reports
In a Markdown report, the UI SHALL draw each chart block in place of its code block as a figure: the title as caption, an SVG plot with one y axis, nice ticks (covering any finite range, however thin), axis titles with units and gridlines. Charts SHALL be drawn by the UI after sanitising, with no `<style>` element or HTML sink, and no style attribute in the markup a chart first draws; a run-time position SHALL be set only through CSSOM. HTML-format reports SHALL draw chart markup as code.

#### Scenario: Chart blocks drawn (`report_draws_chart_blocks`)
- **WHEN** a Markdown report with a two-series line chart, a bar chart and a single-series scatter chart is opened
- **THEN** three figures are drawn where the blocks were, each with its title, no chart JSON text is shown, and no CSP violation is reported

#### Scenario: HTML report keeps code (`html_report_draws_chart_markup_as_code`)
- **WHEN** an HTML report holding `<pre><code class="language-chart">{…}</code></pre>` is opened
- **THEN** it shows the text as code and draws no chart

#### Scenario: Nice ticks (`nice_ticks_cover_the_data`)
- **WHEN** ticks are made for data from 0.0123 to 2.31 on a linear axis and from 0.01 to 300 on a log axis
- **THEN** the linear ticks step by 1, 2 or 5 × 10ⁿ and cover the data, and the log ticks are powers of ten from 0.01 to 1,000

#### Scenario: Thin ranges (`nice_ticks_handle_edges`)
- **WHEN** ticks are made from 0.3 to 0.30000000000000004, between two nanosecond timestamps 256 apart, at 1.7e308 or 5e-324 alone, and over a millisecond of nanosecond timestamps
- **THEN** they return at once, finite, covering the range with a non-zero width, and the millisecond keeps steps inside it

### Requirement: Chart Marks and Identity
Series SHALL take `--ao-series-1` onward in order. A chart with two or more series SHALL have a legend, and a line chart with 1–4 series SHALL label each line at its end without overlap. Lines SHALL break at `null`; bars SHALL group by category from a zero baseline; scatter points SHALL be 8 px marks.

#### Scenario: Legend and end labels (`chart_has_legend_and_end_labels`)
- **WHEN** a two-series line chart, a bar chart and a single-series scatter chart are drawn
- **THEN** the line chart has a legend naming both series and two end labels that don't overlap, its series use `--ao-series-1` and `--ao-series-2`, a `null` in its second series breaks that line into two pieces, a bar chart's bars start at the zero baseline, and the scatter chart has no legend and 8 px points

### Requirement: Thinning Long Lines
A line series with more than twice as many points as the plot is wide SHALL be drawn thinned, keeping each pixel column's first, lowest, highest and last point and the series' own first and last point, with gaps kept. Points past an explicit bound, and log-axis values at or below zero, SHALL never be a column's extreme. Hover and the table SHALL use every point.

#### Scenario: Thinning keeps extremes (`thin_line_keeps_extremes_and_ends`)
- **WHEN** a 20,000-point series with one spike and one dip is thinned for a 500 px plot
- **THEN** at most 2,000 non-null points remain, the spike, the dip, the first and the last point are among them, and a `null` gap stays a gap

#### Scenario: Off-plot points (`thin_line_skips_points_off_the_plot_and_off_a_log_axis`)
- **WHEN** a long line has its highest and lowest values past explicit x bounds, and values at or below zero on a log axis
- **THEN** the edge columns and the log column keep their own lowest and highest drawable points

### Requirement: Chart Points From Live State
For each chart block, the UI SHALL draw `state.charts[<id>].series` when that key exists, else the block's own `series`, else "Waiting for data". A state change SHALL redraw only the charts, without changing the report text, the selection, comment highlights, focus or scroll position; focus in a chart's table that the change hides SHALL move to that chart's Show Table toggle.

#### Scenario: Live redraw (`chart_redraws_from_state_patch_without_touching_report`)
- **WHEN** a report with a comment highlight and a chart is open, text is selected outside the chart, and an agent patches `charts.<id>.series` with more points
- **THEN** the chart draws the new points, the selection and highlight ranges are unchanged, focus and scroll position are unchanged, and the report text nodes outside the chart are the same nodes

#### Scenario: Focus survives losing the plot (`chart_state_change_keeps_focus`)
- **WHEN** focus is on a chart's Show Table toggle and a patch removes its series, then sends series it can't draw; then the table is opened and focused and a patch removes the series again
- **THEN** the toggle stays, marked `aria-disabled`, and keeps focus, pressing it does nothing; and focus leaves the hidden table for the toggle without scrolling

#### Scenario: Waiting and state wins (`chart_waits_then_state_replaces_inline_series`)
- **WHEN** a chart block has no series and its report's state has none, then state gains series for it; and another block has inline series and state gains series for its id
- **THEN** the first shows "Waiting for data", then the state series; the second shows the state series instead of its own

#### Scenario: Type problems drawn, not thrown (`chart_type_problems_show_a_message`)
- **WHEN** state gives a scatter chart 5 series, a line chart string `x` values, and a log-scale chart a zero
- **THEN** the scatter chart draws 3 series and says 2 more aren't drawn, the line chart says it can't be drawn and why, and the log chart says 1 point at or below zero isn't shown

### Requirement: Chart Read-Out
In a report view, a real pointer move over a line or bar chart SHALL show a vertical guide at the nearest x and a read-out naming the x value and each series' value there; within 24 px of a scatter point it SHALL ring the point and show its series, x and y.

#### Scenario: Hover read-out (`chart_hover_reads_out_nearest_values`)
- **WHEN** the pointer moves over a two-series line chart at an x position, then over a scatter point
- **THEN** the first read-out names that x and both series' values, and the second names the point's series, x and y

### Requirement: Chart Table and Name
Each chart in a report view SHALL have a Show Table toggle, described by the chart's title and, for a readable spec, kept in place (marked unavailable) while there is no plot, revealing a table of every point (one row per x position, one column per series), and an SVG with `role="img"` and an accessible name summarising its type, title, series, points and ranges.

#### Scenario: Table every point (`chart_table_lists_every_point`)
- **WHEN** Show Table is pressed on a line chart drawn thinned from 5,000 points
- **THEN** a table with 5,000 data rows and a column per series appears, the button reads Hide Table with `aria-expanded="true"`, and pressing it again folds the table

#### Scenario: Accessible name (`chart_svg_has_summary_name`)
- **WHEN** a line chart titled "Training Loss" with two series is drawn
- **THEN** its SVG has `role="img"` and an accessible name starting "Line chart, Training Loss: 2 series"

#### Scenario: Chart table from the keyboard (`chart_table_works_from_keyboard`)
- **WHEN** in a report you Tab to a chart's Show Table button and press Enter, then Space
- **THEN** the table opened and folded, focus stayed on the button, and it showed a focus mark

#### Scenario: Axe on charts (`a11y_report_charts_light_and_dark`)
- **WHEN** a report with a line, a bar and a scatter chart, one table open, is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Chart Blocks Marked While Sanitising
For a Markdown report only, while sanitising, a `pre` whose child `code` has exactly the class `language-chart` SHALL be marked, and after sanitising each marked `pre` SHALL be replaced by an empty chart host whose spec text `chartSpecText(host)` returns. Nothing else from agent markup SHALL reach a chart host, and no marker attribute SHALL remain in the fragment.

#### Scenario: Only chart blocks are marked (`sanitiser_marks_only_markdown_chart_blocks`)
- **WHEN** `<pre><code class="language-chart">{…}</code></pre>`, a `language-json` block, a `language-chart x` block and a `language-chart` code outside a `pre` are sanitised with charts on, and the first again with charts off
- **THEN** with charts on only the first becomes an empty chart host and `chartSpecText` returns its text; with charts off nothing is marked; no `class` and no marker attribute remain, and a forged `title="ao-chart"` or `data-ao-chart` makes no host

### Requirement: Comment Offsets Skip Charts
Comment anchor offsets SHALL not count text inside a chart host, a chart's open table SHALL be selectable for copying, a selection that starts or ends inside a chart SHALL offer no Comment button, and a comment highlight SHALL not paint anything inside a chart host.

#### Scenario: Offsets skip charts (`anchor_offsets_skip_chart_text`)
- **WHEN** a report has a paragraph, a chart with tick labels and an open table, then another paragraph, and the second paragraph's first word is anchored
- **THEN** its `start` equals the length of the first paragraph's text alone, and `rangeOf` of that anchor selects the same word after the chart redraws

#### Scenario: No comment on a chart (`selection_in_chart_offers_no_comment`)
- **WHEN** a chart's table is open and a selection ends inside it
- **THEN** the table can be selected, and no Comment button is offered

#### Scenario: Highlight skips charts (`comment_across_chart_leaves_chart_unhighlighted`)
- **WHEN** a comment quotes text before and after a chart with its table open
- **THEN** the chart looks the same with the comment highlight as without it

### Requirement: Charts in Previews
A page card's or card tile's preview of a report SHALL draw its charts from the preview's state, still: no read-out, no table toggle, no listeners, inside the inert, hidden frame.

#### Scenario: Preview draws charts still (`report_preview_draws_charts_still`)
- **WHEN** the finder previews a report with a chart whose state has series
- **THEN** the preview shows the chart's plot, has no Show Table button, and moving the pointer over it shows no read-out

## MODIFIED Requirements

### Requirement: Reports Are Sanitised Into a Shadow Root
The UI SHALL sanitise `report_html` with DOMPurify, using the allow-list below, returning a DOM fragment (never re-serialised HTML), and insert it into a shadow root with its own report stylesheet. From agent markup, scripts, event handlers, forms, frames, SVG, MathML, `style`, `link`, `meta`, `base`, style attributes and id, name and class attributes SHALL be removed. Chart hosts and the charts the UI draws into them after sanitising are not agent markup.

#### Scenario: Hostile report runs nothing (`report_with_script_onerror_and_javascript_link_runs_nothing`)
- **WHEN** a report holds `<script>`, `<img src=x onerror=…>`, `<a href="javascript:…">`, `<svg onload=…>`, `<form>`, `<iframe>`, `<style>` and a relative link
- **THEN** no script runs, no dialog opens, no CSP violation is reported, and none of those elements or the relative link is in the shadow root
