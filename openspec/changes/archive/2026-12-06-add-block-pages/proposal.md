# Proposal: Add Block Pages

## Why

Every page an agent can publish today has a fixed shape: one pick per question, a verdict per ask or draft, a report to comment on. When a task needs anything else (several picks, a number, a date, a yes or no per row, a question that only matters after another answer), the agent squeezes it into free text or a run of pages, or leaves agent-office. The owner, approving `add-report-charts` (12/6/2026), said fixed choices like these "ultimately constrain the agent" and asked for "more open ended capabilities to customize the experience".

On the design page `open-ended-pages` (12/6/2026) the owner picked **Building Blocks**: agents compose a page from a catalogue of blocks that agent-office's own UI draws, so the browser's security rules stay as they are. The owner picked **Richer Inputs** as the first thing agents should be able to build. This change is that first step; later changes grow the catalogue (see the roadmap's Open-Ended Pages group).

Done means an agent can publish one page that mixes text, tables and typed inputs, with fields that appear only when another answer calls for them; the service refuses a malformed page or answer with a path the agent can fix; and the answer comes back as one `values` object keyed by input id.

## What Changes

- **A new page type, `blocks`.** Its version data holds `blocks`: an ordered list of blocks the UI draws top to bottom. Content blocks: `text` (light Markdown), `callout` (Markdown with a tone), `table` (static rows), `group` (a titled box holding blocks, optionally folded). Input blocks: `choice` (one pick, option cards as on options pages, optional Other), `multi` (several picks, with a minimum and maximum), `field` (one line or several lines of text), `number` (a box or a slider, with min, max, step and unit), `date`, `toggle` (yes or no), and `rows` (a table where each row takes its own pick and optional note).
- **Show-if conditions.** Any block can carry `showIf`, a condition on an earlier input's value. Hidden inputs are not asked and must not be answered.
- **One answer shape.** An `Answer` on a blocks page is `{"values": {inputId: value}, "other"?: {inputId: text}, "note"?}`. The service checks it against the version it answers: every value has its input's type and bounds, every visible required input is answered, no hidden or unknown input is.
- **Same page rules as question pages.** Live state, `status`, `result`, `closed`, carry-over on a new version, stale refusal, Submit waiting for the current version, unattended requests, previews and deletion work as they do for options pages.
- **Skill and docs.** The `agent-office` skill gains a Block Pages section (when to use one, the catalogue, the answer, show-if) and `examples/blocks.data.json`; `DESIGN.md` gains the input controls; the README and roadmap follow.

## Capabilities

### New Capabilities

None. Block pages are a page type, covered by the existing capabilities.

### Modified Capabilities

- `page-store`: the `blocks` type, its data shape and checks, its state (the question-page state).
- `answers`: the `blocks` answer payload, its checks against the answered version (types, bounds, show-if), `Answer` allowed on blocks pages, and blocks pages in Waiting on You.
- `browser-ui`: block pages drawn from their shape, input controls, show-if, staging, carry-over, the submitted answer and previews for blocks.
- `service-lifecycle`: schema version 6, table-rebuild migrations and the backup before them.
- `claude-code-plugin`: the skill covers block pages; the example publishes.
- `visual-identity`: the new input controls (multi-pick, text box, number box, slider, date, toggle, row picks).

The CLI's `--type` takes the page type's names, so `blocks` needs no `cli` delta (the page-store type list carries its scenario).

## Impact

- **Service:** `crates/ao-core/src/model.rs` (`PageType::Blocks`), `crates/ao-core/src/shapes.rs` (block shapes, data checks, the answer check and show-if evaluation), `crates/ao-core/src/answers.rs` (Waiting on You), `crates/ao-core/src/db.rs` (the migration runner learns table rebuilds) and a migration `0006` that rebuilds the `pages` table so its type check accepts `blocks` (schema version 6, with a file backup first), tests in `crates/ao-core/tests/`.
- **Browser UI:** new `web/src/blocks/` (one component per block, the show-if evaluator, value staging); `web/src/views/PageView.vue`, `web/src/answer/` (payload, staging, carry-over), `web/src/preview/` (block previews), `web/src/pages/shapes.ts`, `web/src/icons/map.ts`, `web/src/app.css`; unit and e2e tests.
- **No CSP, sanitiser or dependency change.** Every block is drawn by our own components; agent strings stay text, and Markdown fields go through the existing Markdown renderer.
- **Docs and plugin:** `DESIGN.md`, `README.md`, `docs/roadmap.md`, `plugin/skills/agent-office/SKILL.md`, `plugin/skills/agent-office/examples/blocks.data.json`.
