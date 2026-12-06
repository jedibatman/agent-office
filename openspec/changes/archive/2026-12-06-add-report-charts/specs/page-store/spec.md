## ADDED Requirements

### Requirement: Chart Blocks in Markdown Reports
Publishing a report whose `format` is `markdown` SHALL check every fenced code block whose info string's first word is `chart`: its text SHALL be one JSON object matching the chart spec, with unknown fields refused and each number read as the nearest double, as a browser reads it. A failure SHALL be `InvalidData` with a path starting `body.charts[<i>]`, where `<i>` counts chart blocks in body order. HTML-format reports and other fenced blocks SHALL not be checked.

#### Scenario: Valid charts publish (`publishes_markdown_report_with_chart_blocks`)
- **WHEN** a Markdown report holds a line chart block with two series, a bar chart block with categories and a scatter chart block with no series
- **THEN** the publish succeeds and the body is stored as published

#### Scenario: Bad chart names its path (`rejects_chart_block_naming_its_path`)
- **WHEN** a Markdown report's second chart block has a first series whose `y` is the string `"1,2"`
- **THEN** the publish fails with `InvalidData{path:"body.charts[1].series[0].y"}` and nothing is written

#### Scenario: Not JSON (`rejects_chart_block_that_is_not_json`)
- **WHEN** a Markdown report's only chart block holds text that is not a JSON object
- **THEN** the publish fails with `InvalidData{path:"body.charts[0]"}`

#### Scenario: Numbers read as the browser reads them (`chart_numbers_parse_like_the_browser`)
- **WHEN** a line chart's `x` is `[0.5438068417439498, 0.5438068417439496957385246]`, or an axis has `min` 0.5438068417439497 and `max` 0.5438068417439496957385246
- **THEN** the publish fails at `body.charts[0].series[0].x[1]`, or at `body.charts[0].x.min`

#### Scenario: HTML reports and other blocks are not checked (`html_report_chart_markup_is_not_checked`)
- **WHEN** an HTML report holds `<pre><code class="language-chart">not json</code></pre>` and a fenced `chart` block that is not JSON, and a Markdown report holds a fenced `json` block that is not valid JSON
- **THEN** both publishes succeed

### Requirement: Chart Spec Fields
A chart spec SHALL hold `id` (1–64 of `[a-z0-9-]`, unique among the report's chart blocks), `type` (`line`, `bar` or `scatter`) and `title` (1–200 characters), and MAY hold `x` and `y` axes (`label` at most 80 characters, `unit` at most 24, `scale` `linear` or `log`, finite `min` below `max`; a bar chart's `x` takes only `label` and `unit`) and `series`.

#### Scenario: Spec fields checked (`rejects_bad_chart_spec_fields`)
- **WHEN** two chart blocks share an id, or a block has an upper-case id, type `pie`, an empty title, `y.min` above `y.max`, a bar chart with `x.scale`, or an unknown field
- **THEN** each publish fails with `InvalidData` naming the offending field's path

### Requirement: Chart Series Rules
A chart's `series` SHALL hold at most 8 series (3 for scatter), each `{name, x?, y}` with a name of 1–80 characters unique in the chart, `y` numbers or `null` with at most 50,000 points, and `x` the same length as `y`: numbers for line and scatter, strings of 1–80 characters for bar. A line's `x` SHALL never go down. A bar chart's series SHALL share one length and one `x`, with at most 100 categories.

#### Scenario: Series rules checked (`rejects_chart_series_breaking_type_rules`)
- **WHEN** a scatter block has 4 series, or a line block's `x` goes down, or a bar block's series differ in length, or a bar series' `x` is one number, or a series' `x` is shorter than its `y`
- **THEN** each publish fails with `InvalidData` naming the offending path

### Requirement: Report Chart State
A report's state MAY hold `charts`: an object keyed by chart id (1–64 of `[a-z0-9-]`), each value `{series}` with at most 8 series, names of 1–80 characters unique in the chart, `y` numbers or `null`, `x` all numbers or all strings (each 1–80 characters) of the same length as `y`, and at most 50,000 points per series. Errors SHALL name the path, such as `charts["loss"].series[0].x`. A new version SHALL keep `charts`.

#### Scenario: Chart state patches (`report_chart_state_patches_and_replaces_series`)
- **WHEN** an agent patches a report's state with `{"charts": {"loss": {"series": [...]}}}` twice, the second time with a longer series
- **THEN** both patches succeed, the stored series is the second one whole, and the revision goes up by one each time

#### Scenario: Bad chart state names its path (`rejects_bad_chart_state_naming_its_path`)
- **WHEN** a patch sets `charts["loss"].series[0].x` to a list one shorter than its `y`, or `charts["loss"].series[0].y` to a string, or uses a chart key with an upper-case letter
- **THEN** the patch fails with `InvalidData` naming that path (bracketed, as `charts["loss"]`), and neither the state nor its revision changes

#### Scenario: Chart state survives a new version (`republish_report_keeps_chart_state`)
- **WHEN** a report with `charts` in its state and `closed: true` is published again
- **THEN** `closed` and `status` are cleared and `charts` is unchanged

## MODIFIED Requirements

### Requirement: Per-Type State Shapes
State SHALL match its type: options, decisions, plan and draft hold `status`, `result`, `closed`, `updated`; checks holds `status`, `updated`, `order[]` and `steps` (state pending, running, pass, fail or skipped); work holds `items` keyed rows; report holds `status`, `closed` and `charts` (Report Chart State). `result` is `{heading, text, rows[{name, url?, outcome, note?}]}`.

#### Scenario: Check step with an unknown state (`rejects_check_step_with_unknown_state`)
- **WHEN** a checks page's state sets a step's state to a value outside pending, running, pass, fail or skipped
- **THEN** the publish or patch fails with `InvalidData` naming the path
