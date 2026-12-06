## ADDED Requirements

### Requirement: Skill Covers Charts
The skill SHALL have a Charts in Reports section telling agents to put chart data the owner should see in a Markdown report's chart block rather than another charting tool, and covering the block's shape, live points through `state --patch` under `charts`, thinning a long run to about 2,000 points per series, one y axis per chart, the series caps, chart state surviving a new version, and patching at most every few seconds.

#### Scenario: Skill teaches charts (`skill_covers_charts`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it has a "Charts in Reports" heading, a ```` ```chart ```` example, a `state` patch example with `"charts"`, and names the 2,000-point guidance

## MODIFIED Requirements

### Requirement: Skill Has Page Examples
The skill folder SHALL hold `examples/` with `<type>.data.json` for each of `options`, `decisions`, `plan`, `draft`, `checks`, `work` and `report`, plus `checks.state.json`, `work.state.json` and `report.state.json`; the service SHALL accept each as written, the state files as `--state` for their type. The report example SHALL be Markdown with a chart block whose id `report.state.json` keys.

#### Scenario: Examples exist (`skill_has_page_examples`)
- **WHEN** a test reads `plugin/skills/agent-office/examples/`
- **THEN** every listed example exists and parses as JSON, and `SKILL.md` names the `examples/` folder

#### Scenario: Every example publishes (`plugin_skill_examples_publish`)
- **WHEN** a test publishes each example to a service on a temporary home with `agent-office publish`
- **THEN** each exits 0 at version 1, and the checks, work and report pages read back the example state
