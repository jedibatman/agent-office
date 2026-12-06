# Design: Add Block Pages

## Context

See `proposal.md` for why. Sources: the owner's answers on the design page `open-ended-pages` (version 1, 12/6/2026; D1), the owner's note on approving `add-report-charts` (its design D1), `DESIGN.md`, the main specs in `openspec/specs/` (`page-store`, `answers`, `browser-ui`, `visual-identity`), `crates/ao-core/src/shapes.rs`, the CSP in `crates/agent-office/src/service/shell.rs`, the report sanitiser in `web/src/report/`, and two independent read-only investigations run before the question was put to the owner (D1). The clean-room rule holds: nothing here comes from It's code. The behaviour reference `docs/reference/it-browser-and-security.md` was read only to understand the sandboxed-frame approach the owner did not pick.

**Shape of the change.** A new page type, `blocks`, whose version data is an ordered tree of blocks from a fixed catalogue. The service checks the tree at publish and checks each answer against it, including which inputs are visible. The UI draws every block with its own Vue components. No CSP, sanitiser, route, event or dependency change; one migration widens the page type check.

**Names.** A **block** is one entry in `blocks`. An **input** is a block whose value goes into the answer (`choice`, `multi`, `field`, `number`, `date`, `toggle`, `rows`); every other block is **content**. **Visible** means a block's own `showIf` holds and every group around it is visible. The **catalogue** is the set of block types this change defines; later changes add to it.

## Goals / Non-Goals

**Goals:**
- An agent publishes one page that mixes text, tables and typed inputs, and gets back one answer holding every value, keyed by input id.
- Inputs cover what fixed types can't: several picks, free text per field, numbers (box or slider), dates, yes or no, a pick per table row, and fields that appear only when an earlier answer calls for them.
- The service refuses a malformed page or answer with `InvalidData` naming the path, as for every other type, so an agent can fix and republish without looking at the page.
- Block pages behave like options pages everywhere else: state, result, close, carry-over, stale refusal, Submit waiting for the current version, unattended requests, previews, deletion, messages.
- The catalogue can grow block by block in later changes without touching the answer shape or the security model.

**Non-Goals:**
- Layout beyond groups (columns, tabs), charts as blocks, stats, diagrams and sketches, values computed from inputs, blocks fed from live state. These are the next changes in the Open-Ended Pages group (D12).
- Agent-written HTML, CSS or JavaScript of any kind (the owner picked Building Blocks over both; D1).
- Replacing options, decisions, plan or draft pages. They keep their own shapes and approval meanings (D11).
- Answers that stream to the agent while the owner types. A Submit is still the only answer.
- Images. `img-src 'self'` stays; an image block would need the service to store and serve agent images, a later decision.

**Anti-goals** (failures even if the feature works):
- A Submit that answers something the owner couldn't see. Hidden inputs are never answered; required inputs inside a folded group are called out before Submit (D6).
- A page that can pass for agent-office's own controls or for another page. Agents choose no colours, sizes or positions; every string is text or Markdown through the existing renderer.
- An answer the agent has to guess how to read. One shape, every value typed by its input.
- A catalogue that grows a new answer shape per block. New inputs add a value type to `values`, nothing else.

## Approaches

Put to the owner on `open-ended-pages` (D1), after two independent read-only investigations.

| Approach | What agents write | Security cost | Trade-off |
|---|---|---|---|
| **Building Blocks** (picked) | JSON blocks from a catalogue our UI draws | None: no CSP or sanitiser change | Checked at publish with fixable paths; still a vocabulary, so something new needs a new block |
| Richer Agent HTML | Report HTML with our class names, sanitised SVG, agent CSS limited to safe properties in a clipped box, input tags turned into controls | A CSS parser and property allow-list; a clipped wrapper (shadow DOM scopes selectors, not layout, so `position: fixed` could cover the app); SVG sanitising; the service would dig inputs out of HTML | Freer look, but defects show on screen rather than at publish |
| Sandboxed Agent Code | A whole HTML, CSS and JavaScript page in a sandboxed frame served from a second local address, sending values to our Submit through a checked message channel | One added `frame-src` rule, a second listener with its own tokens; what the owner types in the frame can leave the machine (a frame can navigate itself) | Anything goes, at the largest build and test cost |

Both investigators ranked Building Blocks safest; they differed on whether agent JavaScript is possible under the current CSP (it is, from a second origin, with the costs above). `srcdoc` and `blob:` frames were ruled out: they inherit the page's CSP and `srcdoc` is a Trusted Types sink.

## Decisions

### D1. Owner Choices (12/6/2026)

Asked on the options page `open-ended-pages`, version 1:

| Question | Pick | Recommended |
|---|---|---|
| How should agents build pages? | Building Blocks | Building Blocks |
| What should agents be able to build first? | Richer Inputs | None (left to the owner) |

The other first-slice choices offered were Mixed Pages, Visual Mock-Ups and Interactive Tools; they order the later changes (D12).

**Design approval (12/6/2026).** The owner approved this design on the plan page `add-block-pages-design` (version 1), which listed the calls made here for checking. Approval covers the design; the task plan comes next, through the `personal-dev-workflow` skill, and nothing is built before it is approved.

**Plan approval (12/6/2026).** The owner approved the task plan (spec deltas and `tasks.md`) on the plan page `add-block-pages-plan`, version 1, with no changes. That approval covers implementing on `feat/add-block-pages` and archiving the change on the branch once review is clean.

### D2. The Page Type and Its Data

- `--type blocks`. Version data: the common fields (`summary`, `item`, `expires`, `submitLabel`), `blocks` (required, 1 or more), and `allowNote` (default `true`, as on options pages).
- **A block** is an object with `type` (required) and that type's fields; unknown fields are refused, as everywhere. Every block may carry `id` and `showIf` (D4). Inputs require `id`.
- **Ids.** 1–64 characters of `a-z`, `0-9`, `-` and `_`. Block ids are unique across the whole page, groups included. Option ids are unique within their input; row ids within their `rows` block.
- **Content blocks:**
  - `text`: `body` (light Markdown).
  - `callout`: `tone` (`info`, `warning` or `risk`), `body` (light Markdown). `DESIGN.md` gives each tone its colours; `warning` must not reuse the amber that means "waiting on you".
  - `table`: `columns` (1–20 strings), `rows` (0–500 arrays, each as long as `columns`, cells strings, finite numbers or `null`), `caption` (optional). Cells are plain text; numbers are right-aligned and formatted by the UI.
  - `group`: `title`, `blocks` (1 or more), `folded` (default `false`: starts open). Groups nest at most 3 deep.
- **Inputs.** Every input has `id`, `label` (1–200 characters, not blank), `help` (optional light Markdown) and `optional` (default `false`). Then:
  - `choice`: `options` (1–50, the options page's option shape: `id`, `name`, `summary`, `pros`, `cons`, `cost`, `recommended`), `other` (default `false`; free text instead of a listed option). Value: an option id. Other text goes in the answer's `other` map instead.
  - `multi`: `options` as above, `min` (default 1), `max` (default the option count); `optional` only means the key may be absent. Value: an array of distinct option ids.
  - `field`: `multiline` (default `false`), `maxLength` (1–4,000, default 4,000), `placeholder` (optional). Value: a string of 1 to `maxLength` characters.
  - `number`: `min`, `max`, `step` (all optional; `step` above 0), `unit` (at most 24 characters), `control` (`box`, the default, or `slider`, which needs `min` and `max`), `default` (optional). Value: a number within `min` and `max` and on a step: `|(value − base) / step − round((value − base) / step)| ≤ 1e-9`, where `base` is `min`, or 0 without `min`.
  - `date`: `min`, `max`, `default` (optional). Value: a real calendar date `YYYY-MM-DD` (so `2026-02-31` is refused) within bounds.
  - `toggle`: `default` (optional boolean). Value: `true` or `false`. A required toggle with no default must be set before Submit; it never counts as `false` unseen.
  - `rows`: `columns` (1–20 strings), `rows` (1–200 of `{"id", "cells"}`, cells as in `table`), `choices` (1–8 distinct strings, such as Keep and Drop), `note` (default `false`: a note box per row, independent of the page's `allowNote`). Value: an object keyed by row id, each `{"choice", "note"?}`; a note is 1–4,000 characters (a blank note is left out, as D3's blank rule says). When required, every row needs a choice; when `optional`, any subset (there is no per-row required flag).
- **Numbers.** Every number on a block page (bounds, steps, defaults, values, table cells) is finite and within ±1e15. Both sides compare numbers by value as 64-bit floats, so `10` and `10.0` are equal, and so are `0` and `-0`.
- **Publish checks beyond shape** (each `InvalidData` with its path): `min ≤ max` on `number` and `date`; on `multi`, `1 ≤ min ≤ max ≤` the option count; a `default` within bounds and, for `number`, on a step; a slider without `min` or `max`; duplicate option ids, row ids or `rows.choices`; a `default` on an input inside a `folded` group (D6); dates that aren't calendar dates. A page that publishes can always be answered.
- **Defaults pre-fill; recommendations don't.** `number`, `date` and `toggle` start at their `default`, and that value counts as if the owner set it (for show-if, the checks, Submit and the unchanged-answer test); the browser applies it when it reads staged values rather than writing it into storage (Builder Decisions, `effectiveValues`). `choice` and `multi` never start picked; `recommended` options are marked, as on options pages, so a pick is always the owner's own.
- **Limits.** At most 300 blocks and 100 inputs per page, counted across groups. The page's existing 512 KiB, depth 32 and 20,000-node limits still apply (one full 500 × 20 table uses about half the node limit); the 3-deep group rule keeps a page well inside depth 32.
- **Text length** (`label`, `field` values, `maxLength`) counts Unicode code points on both sides: Rust `chars()`, TypeScript `[...text].length`.
- **Errors** name the path through the tree: `blocks[3].blocks[0].options[2].id`, `blocks[5].showIf.input`, `blocks[1].max`.

Example:

```json
{"summary": "Two runs finished. Pick what to keep and how to continue.",
 "blocks": [
  {"type": "table", "columns": ["Run", "Loss", "Hours"], "rows": [["a", 1.10, 3.5], ["b", 1.42, 2.0]]},
  {"type": "choice", "id": "keep", "label": "Which run do we keep?",
   "options": [{"id": "a", "name": "Run A", "recommended": true}, {"id": "b", "name": "Run B"}]},
  {"type": "toggle", "id": "more", "label": "Train it further?", "default": false},
  {"type": "number", "id": "epochs", "label": "Extra epochs", "control": "slider",
   "min": 1, "max": 50, "step": 1, "default": 10, "showIf": {"input": "more", "equals": true}},
  {"type": "rows", "id": "checkpoints", "label": "Checkpoints", "columns": ["Step", "Loss"],
   "rows": [{"id": "s1000", "cells": [1000, 1.31]}, {"id": "s2000", "cells": [2000, 1.10]}],
   "choices": ["Keep", "Delete"], "optional": true}]}
```

### D3. The Answer

- `{"values": {inputId: value}, "other"?: {inputId: text}, "note"?: text}` on an `Answer`-kind submit. Answers stay within 32 KiB, as for every type.
- **Blank is absent.** An input the owner left blank has no key. A blank value (`""`, `[]`, `{}`) is never sent and is refused at its key. So an optional `multi` is either absent or holds `min` to `max` picks; an optional `rows` is absent or holds at least one row.
- **Checks, in order** (each failure is `InvalidData` naming the path):
  1. The payload has this shape (`data`, `values`, `other`, `note`).
  2. Every key in `values` and `other` is an input on the answered version: `values["x"]`. Other text is only for a `choice` with `other` on: `other["x"]`. A key in both maps fails at `other["x"]`.
  3. Each value has its input's type and bounds, and Other text is 1–4,000 characters: `values["epochs"]`, `values["checkpoints"]["s1000"].choice`. Types come before visibility, so a badly typed value is named for what it is and never decides what else is shown.
  4. Visibility is worked out from the submitted values (D4). A hidden input with a value or Other text fails at its key.
  5. Every visible required input has a value (or, for a `choice` with `other`, Other text instead): `values["keep"]`.
  6. `note` is present only when `allowNote` is on.
- The agent gets the answer as today: `{"id", "page", "version", "kind": "answer", "data": {"values", "other"?, "note"?}, ...}`.

### D4. Show-If

- `showIf` is one condition on one input that comes **earlier** in the page, in reading order (a depth-first walk of the tree). Forms:
  - `{"input": "more", "equals": true}`: the value equals a JSON literal (string, number or boolean).
  - `{"input": "keep", "in": ["a", "b"]}`: the value is one of the listed literals.
  - `{"input": "tags", "includes": "gpu"}`: a `multi` value contains the option id.
  - `{"input": "notes", "answered": true}` (or `false`): the input has a value (Other text counts).
- **Which forms fit which input** (anything else is refused at publish, at `blocks[i].showIf`; literals must fit the input: an existing option id, a calendar date, a number for a number input):

  | Input | `equals`, `in` | `includes` | `answered` |
  |---|---|---|---|
  | `choice` | option id | No | Yes (Other text counts) |
  | `multi` | No | option id | Yes |
  | `field` | No | No | Yes |
  | `number` | number | No | Yes |
  | `date` | date | No | Yes |
  | `toggle` | boolean | No | Yes |
  | `rows` | No | No | Yes |

- **Absent values.** When the input has no value (blank or hidden), `equals`, `in` and `includes` are false and `answered: false` is true. A `choice` answered with Other text has no option id, so `equals` and `in` are false, but it is answered: `answered: true` holds. Numbers compare as 64-bit floats (D2).
- **Visibility.** A block is visible when every group around it is visible and its own condition holds. A condition on a hidden input sees no value. Because conditions only look back, one pass in reading order settles every block; no cycles are possible. Visibility is worked out from the values at the moment: in the browser from what is staged, in the service from the answer. It is not fixed per version.
- **The UI and the service must agree.** Both implement the same rule from the same table of cases: `crates/ao-core/tests/fixtures/show_if_cases.json`, run by a Rust test and a Vitest test.
- **The shared cases** cover at least: each form against each input type it fits; absent, blank and Other values (Other: `equals` false, `answered` true); `10` against `10.0` and `0` against `-0`; a condition on an input inside a hidden group; a default that triggers a condition.
- **Hidden values in the browser.** A value staged for an input that becomes hidden stays staged in the browser (so showing it again restores it) but is never sent. A hidden input's default is not sent either.
- Conditions are not combined with and/or in this change. A group with its own `showIf` gives an and; an or waits for a real need.

### D5. State and Page Rules

- Block pages take the question-page state: `status`, `result`, `closed`, `updated`. Publishing a new version clears `status`, `result` and `closed`, as it does for options pages.
- `Answer`, `Message` and stale refusal follow the options-page rules. Unattended requests are allowed, with the skill's existing rule about outside writes.
- **Waiting on You.** The Waiting on You query (`crates/ao-core/src/answers.rs`, today limited to options, decisions, plan and draft) and its requirement in `answers` include `blocks`, so a block page that waits on the owner is listed, counted and notified like any question page.
- **Other views.** The page list's type label and icon (`web/src/icons/map.ts`), the finder, card previews and the answer list all learn the `blocks` type; `visual-identity` names its icon.
- The answer list on the page shows a block-page answer as one line per value, named from the version on screen as for the other types (`keep-submitted-answers`, merged first): label first (`Which run do we keep?: Run A`), option ids by their names, a `rows` value as one line per row (`Checkpoints, s1000: Keep · note`), a toggle as Yes or No, Other as `Other, "text"`, the page note last. An input or option the shown version lacks shows its id. (Revised in the task plan, 12/6/2026: the earlier draft used ids for every older version.)

### D6. Drawing (Browser UI)

- `web/src/blocks/`: `BlocksPage.vue` draws `blocks` in order through one component per block type; groups recurse. The `choice` card reuses the options page's option card. The other inputs are native controls (`input type="number"`, `"range"`, `"date"`, `"checkbox"` drawn as a switch, `textarea`), each with a visible label, `help` under it, and `aria-describedby`, `aria-required` and `aria-invalid` set.
- A slider shows its value and unit beside it, and its `min` and `max` at the ends.
- **Submit** follows the existing page pattern (browser-ui Staging and One Submit): it stays enabled, and pressing it with a visible required input unanswered or a value out of bounds sends nothing, names the first such input by label, and scrolls to it. A folded group holding unanswered required inputs shows how many in its header.
- **No unseen defaults.** Inputs inside a `folded` group can't carry a `default` (refused at publish, D2), so every value a Submit sends was either set by the owner or shown on screen with its default.
- **Values the UI rejects before sending** follow D3's bounds, with a message under the control; the service is still the judge.
- **Previews** draw the same components inert: controls disabled, no listeners, as card previews do today.
- **Look.** All styling is in `app.css` from `--ao-*` properties; no style attributes, no `:style`. Agents choose no colours or sizes. Callouts sit inside the page body with a style unlike the app's own banners (race, run, Submitted in another tab), so a callout can't pass for one.
- **Element ids** are built by our code from a page-scoped prefix and the block's position, never from the agent's id alone, so no block id can clash with an id the app uses.

### D7. Staging and Carry-Over

- Staged work for a block page is a map of input id to value, plus Other text and the note, kept in the existing staged store and the outbox like other answers. Values are JSON (numbers, booleans, arrays, objects), so the staged store's reload check, which today keeps only string values, learns the block value types; otherwise a reload would drop them and break Staged Choices Kept Until Sent.
- **Items for carry-over:** each input is an item keyed `i:<id>`, its fingerprint the input's own definition including `showIf`. Each content block is an item too, keyed `c:<id>` when it has an id and otherwise by its parent's key and its index among its parent's blocks (as plan sections are keyed by position). A `group` is fingerprinted by its own fields only (`title`, `folded`, `showIf`), never its children, so an edit inside a group marks only what changed.
- **A changed context clears what follows it.** When a content block is new or changed, it is marked, and every staged value of an input that follows it in its own group (nested groups included) is cleared, so you answer again against what is on screen (browser-ui Carry-Over on a New Version). For a removed block, the inputs cleared are those that followed it in the old version and are still in the same group. Inputs before it, and in other groups, keep their values; a group's own change (title, folded, condition) clears nothing.
- Otherwise a staged value carries to a new version when its input is there, unchanged, and the value is still valid for it; if not, it is cleared and the input is marked Changed. New inputs are marked New. A `rows` value carries whole or not at all. An input whose value was cleared, or that is new, starts at its `default` again.
- Hidden staged values (D4) carry by the same rule.
- **`keep-submitted-answers` landed first** (merged 12/6/2026), so block pages follow its rules: the submitted answer read back onto the form with Submitted marks, the read-only lock and what ends it, Change Answer, Submit off for unchanged work, and the pre-fill of a new version from your last answer. D7's carry rule decides what pre-fills, with that change's stricter note rule: the page note carries only when at least one value carried; a row note travels with its `rows` value. The item-id contract (an id names the same item across versions) covers input ids, option ids within their input and row ids within their `rows` block.

### D8. Service

- `PageType::Blocks` in `crates/ao-core/src/model.rs`; `BlocksData`, a `Block` enum tagged by `type`, the input shapes and `BlocksAnswer` in `shapes.rs`; `PageData::Blocks` with its checks; `check_answer` gains the blocks arm and allows `Answer` on blocks pages.
- Show-if evaluation is one function, `visible_inputs(blocks, values, other) -> HashSet<&str>`, used by the answer check and the shared case test.
- **Migration `0006`** rebuilds `pages` with `blocks` added to its type check (SQLite can't alter a check), and sets the schema version to 6. Older builds refuse a newer schema as they do today.
  - **The runner changes.** Today `db.rs` turns foreign keys on and runs every pending script inside one immediate transaction, where `PRAGMA foreign_keys = OFF` has no effect; with keys on, dropping `pages` fails, and renaming it rewrites the child tables' references (both checked against SQLite during review). A migration marked as a table rebuild runs with foreign keys turned off before its transaction begins: create `pages_new`, copy with an explicit column list (0005 added columns), drop `pages`, rename `pages_new` to `pages`, recreate `pages_by_session`, run `PRAGMA foreign_key_check` and abort on any row, commit, turn foreign keys back on (also when the rebuild fails). Migrations before a rebuild commit first in their own transaction; each transaction reads `user_version` again before it applies anything.
  - **Backup.** Before applying `0006`, the database opener (`ao-core`'s `db::open`, used by the service and the tests) writes a consistent copy beside the database, outside the migration's transaction, so a failed rebuild can be undone by hand: `VACUUM INTO` a temporary file with a unique name beside it, then hard-link that file to `agent-office.sqlite.pre-v6` (a link never overwrites), then remove the temporary file. If the link finds `.pre-v6` already there, the existing file is kept, so two openers racing both start, and a crash mid-copy leaves only a temporary file, never a torn `.pre-v6`. (Revised in the task plan, 12/6/2026: the first draft had only the opener that applies `0006` write the backup, which can't hold outside the migration's lock.) The README gains a Going Back section, as for every earlier schema change. Installing the build on the owner's machine stays an owner-approved step.
  - Tested on a database holding pages of every type, versions, state, answers and deleted pages: every row survives, every reference holds, and `blocks` publishes afterwards.
- The CLI accepts `--type blocks`; nothing else changes there.

### D9. Skill

`SKILL.md` gains **Block Pages**: when to use one (D11), the catalogue (D2) in a compact table, the answer (D3), show-if (D4), defaults versus recommendations, limits, and one worked example (`examples/blocks.data.json`, published by the existing skill-example test). The type table gains a `blocks` row; How Answers Reach You gains the blocks answer. Approval rules stay as written: a Submit approves exactly what the version showed, so an input that authorises an outward write says so in its label.

### D10. Docs

- `DESIGN.md`: the new controls (multi-pick, text field, number box, slider, date, switch, row picks), the callout tones, the folded group, invalid and required states, all from the design's tokens, plus one `caution` colour for `warning`.
- `README.md`: block pages in the page type list.
- `docs/roadmap.md`: the Open-Ended Pages group (D12).

### D11. Fixed Types Stay

Options, decisions, plan and draft pages keep their shapes. Their meanings are richer than their inputs (a plan's verdict covers its header; a draft approval means "post this text"; Other is a redirect), and the skill's approval rules lean on them. The skill tells agents: use a fixed type when it fits exactly; use a block page when the owner has to give anything other than one pick per question, a per-item verdict or a draft review. Rebuilding fixed types on blocks is not planned; it can be weighed once the catalogue has layout.

### D12. Where the Catalogue Goes Next

Recorded in the roadmap as planned changes, each its own proposal when it starts; none is designed here.

1. **Mixed pages:** `columns`, `tabs`, `chart` (the `add-report-charts` component as a block, points inline or from state), `stat`, `code`.
2. **Visual mock-ups:** a diagram or sketch block drawn by our code (a declarative shape list, or sanitised SVG with no styling of its own; decided in that change, with the Mermaid spike from `add-report-charts`).
3. **Interactive pages:** content that reads input values (a chart or number computed from a slider), and blocks fed from live state.
4. **Sandboxed agent code:** only if a real need appears that blocks can't meet; it would add one CSP rule and a second listener (Approaches).

## Global Constraints

- CSP, Trusted Types policies, the report sanitiser and its allow-list unchanged; `no-html-sinks.test.ts` passes unchanged in what it allows. No new runtime dependency in `web/` or the service.
- Agent strings are text; `body`, `help` and option `summary` are light Markdown through the existing renderer.
- Nothing an agent publishes moves the owner's screen.
- Constants (Rust in `shapes.rs`, mirrored in `web/src/blocks/constants.ts`): `MAX_BLOCKS = 300`, `MAX_INPUTS = 100`, `MAX_GROUP_DEPTH = 3`, `MAX_OPTIONS = 50`, `MAX_TABLE_COLUMNS = 20`, `MAX_TABLE_ROWS = 500`, `MAX_INPUT_ROWS = 200`, `MAX_ROW_CHOICES = 8`, `MAX_FIELD_CHARS = 4_000`, `MAX_LABEL_CHARS = 200`, `MAX_UNIT_CHARS = 24`, `BLOCK_ID` `^[a-z0-9_-]{1,64}$`, `STEP_TOLERANCE = 1e-9`, `MAX_NUMBER = 1e15`.

## Risks / Trade-offs

- **Still a vocabulary.** Agents can only build what the catalogue has. Accepted: the owner chose this over agent markup; each later change grows it, and a new block is much smaller than a new page type.
- **Two show-if implementations.** Rust and TypeScript could drift. The shared case table (D4) is the guard.
- **Answer size.** 100 `field` inputs at 4,000 characters can't all fit in 32 KiB. Accepted: the service refuses with `TooLarge`; the skill says to split long write-in pages. Large required `rows` inputs can also pass 32 KiB (two of 200 rows with long row ids, for example); the skill will say to keep row ids short and split big pages (group 8 writes that text).
- **Defaults are staged.** A `number`, `date` or `toggle` default is submitted unless the owner changes it. Defaults are always on screen (none inside folded groups; hidden ones aren't sent), and the skill says defaults are for sensible starting points, never consequential choices; those use `choice` with `recommended`.
- **Migration rebuilds a table** and changes the runner (D8). A small table on one machine, a file backup first, and a test over a full database.
- **Clearing after changed content** (D7) can clear more than strictly needed when an agent fixes a typo in a table. Accepted: answering again is cheaper than a pick that silently outlived what it was about.
- **Existing date check.** `shapes.rs`'s `is_date` accepts impossible dates such as `2026-02-31` for `expires`; block dates use a real calendar check. Fixing `expires` is a separate small change.

## Builder Decisions (Task Plan, 12/6/2026)

Settled while writing the task plan, from the items the design left to the builder:

- **Staged shape.** `Staged` gains `inputs: Record<string, BlockValue>` keyed `i:<id>`, where `BlockValue` is `string | number | boolean | string[] | Record<string, {choice: string, note?: string}> | null` (`null`: cleared by you, see Defaults). Other text goes in `other` under the same `i:` key, the page note in `notes.page`; row notes live inside the `rows` value. `readStaged` keeps `inputs` when it is a plain object whose values are each one of those shapes (anything else is dropped from the record, not the whole record); restored values still pass through D7's carry rule, which drops values no longer valid.
- **Item keys.** Inputs `i:<id>`; content blocks `c:<id>`, or `c:<parent>/<index>` without an id, where `<parent>` is the enclosing group's key (`root` at the top level). These are the keys `fingerprints`, `Marks` and the New and Changed marks use.
- **Stored structure.** Carry-over needs to know, for the old version, which group each item was in and what came before it, also after a reload and in the pre-fill. So `Staged` for a block page also keeps `outline: {key: string, parent: string}[]`, every block's key and its parent group's key in reading order, written by `fresh` and by carry-over; `readStaged` keeps it when it is a list of such pairs, and work without one carries every value only by its input's own definition (nothing is cleared for context). The pre-fill builds the outline from the earlier version's data, which it already reads.
- **Defaults.** One function, `effectiveValues(blocks, inputs)` in `web/src/blocks/values.ts`, returns the staged values with each `number`, `date` and `toggle` default filled in where nothing is staged. Visibility, `checkValue`/`firstProblem`, `buildAnswer`, `sameAsAnswer` and the drawing all read values through it, so a default that reveals an input is seen the same way everywhere. Defaults are never written into `Staged.inputs`. Clearing an input that has a default stages `null` ("you left this blank"), which `effectiveValues` keeps blank and the payload leaves out, so an optional input with a default can still be sent blank; a required one is then named at Submit.
- **Parsing blocks.** `serde`'s tagged enums buffer each block and lose the path inside it, so `BlocksData.blocks` is read as `Vec<Value>` and walked by hand: read `type` (an unknown one fails at `<path>.type`), then parse the block with `typed::<XBlock>` under that path prefix (`typed` gains a prefix argument), recursing into `group.blocks`.
- **Rebuild marker.** `db.rs` lists migrations as `Migration { sql, rebuild }`; `0006` is the only one with `rebuild: true`. The backup is written by `open` before `migrate` when the database's `user_version` is below 6 and at least 1 (a new database needs none).
- **Backup per rebuild** (group 1, 12/6/2026). `open` writes a backup before any pending rebuild, named after the version that rebuild reaches (`.pre-v{N}`); today that is only `.pre-v6`. The temporary copy is synced to disk before it is linked, so a linked backup is durable. Three `CHECK`s carry over in `0006` (id, type and `current_version`), not two. The rollback records each removed block page in `deleted_pages` with its `current_version`, as a delete does, so a schema-5 build publishing that id again keeps counting versions.
- **Client checks.** `web/src/blocks/validate.ts` checks a staged value against its input as D3 says (types, bounds, step, calendar dates, lengths in code points) and returns the first problem in reading order among visible inputs, so Submit can name it.
- **CLI.** `--type` already takes `PageType`'s names, so `blocks` comes with the type; the `cli` capability needs no delta (the page-store type list carries the CLI scenario).
- **Path prefix for block errors** (group 2, 12/6/2026). `typed` is unchanged; a wrapper, `typed_at(value, prefix)`, joins its error paths onto the block's path, so the existing types keep their error paths as they are.
- **Show-if literals** (group 2). `equals` and `in` literals parse into a `Literal` enum (text, a number as `f64`, or a boolean) rather than staying `serde_json::Value`, so anything else is refused at parse and numbers compare as 64-bit floats.
- **Error paths the design left open** (group 2). `min` above `max` on `number` or `date` fails at `.max`; a slider fails at the bound it lacks (`.min` or `.max`); a group nested too deep fails at that group's own path; a `showIf` with no test or two tests fails at `.showIf`; an empty `in` fails at `.showIf.in`; a blank `rows` choice fails at `.choices[k]`; a `number` with `step` and `max` but no `min`, whose highest step at or under `max` is below `-MAX_NUMBER`, fails at `.max`.
- **A required `rows` value missing a row** (group 3) is a value problem (D3 check 3, at `values["x"]["<row>"]`), not an unanswered input, so the browser's `checkValue` reports it as a value problem too.
- **Browser model details** (group 4, 12/6/2026). `Staged.inputs` is added now, optional, so `firstProblem` and `buildAnswer` can read it; group 5 adds the rest (`outline`, storage, setters). `effectiveValues` returns values keyed by input id, not `i:<id>`, so its result feeds `visibleInputs` as the shared cases do. `blockWork` in `web/src/blocks/validate.ts` is what Submit and visibility read: defaults applied, Other picked (a key in `other`) winning over a staged option, Other text only for a choice that offers it; group 7 draws visibility from it too, so the screen and the payload never disagree. As on options pages, Other picked with blank text is a problem ("Say what you want."), and Other text and row notes are sent trimmed, blank row notes left out. `field` values are sent as typed.
- **Staging and carry details** (group 5, 12/6/2026). A content key without an id is `c:<parent>/<index>` with the parent's full key, so a block in group `g` is `c:c:g/0` and top-level ones `c:root/0`; no such key can equal `c:<id>`. A group's outline key is known as a parent, so carry-over never clears for a group, whether new, changed or removed. `hasChoices` counts a cleared input (`null`): leaving a default blank is the owner's choice, so it is saved across a reload and a later pre-fill doesn't overwrite it; the pre-fill's note rule counts only values and Other text, not `null`. A staged value "still fits" its unchanged input when it passes `checkValue` short of being complete (a `multi` under its `min`, a required `rows` missing rows), so work in progress carries; a value that doesn't fit is cleared and its input marked Changed. Inputs cleared because content before them changed are not marked; the content is. `readAnswer` stages `null` for an input shown in the answer (worked out from the answer as the service does) that has a default and no key there, so the read-back sends the same answer. `setInput` drops the input's Other text, as `pick` does. In the answer list a `multi` joins its option names with commas and a number shows its `unit`.
- **Submit label** (group 4 review, 12/6/2026). Blocks pages use the default "Submit Decisions" label, as `submitLabel` in `web/src/pages/defaults.ts` gives every type but plan and draft; agents can set `submitLabel`.
- **Caution colour** (group 6, 12/6/2026). The `warning` callout gets a new `caution` token (light `#725F00`, dark `#F0E68C`), because no existing token fit: `waiting` and `bar-waiting` mean waiting on you, `series-4` is for chart marks only, and `highlight` is a background. `info` takes `primary` and `risk` takes `danger`.
- **Drawing** (group 7, 12/6/2026). `BlocksPage` provides one context (`blocks/context.ts`: staged work, `blockWork`, visible inputs, marks, read-back, ids, messages) to `BlockList`, which draws a group's blocks and recurses through `GroupBlock`; inputs share `InputFrame` (label, Optional, help, message) and `useInput`. Blocks are keyed, and a group's open state kept, by item key (`blockKey`), so a block added before a group moves no state. Content blocks and groups are shown by the same rule as inputs (`showIfHolds`, now exported, over the visible set). Element ids are `blk-<index path>` plus a part, through `useScopedId`. A folded group's body stays in the page with `hidden` (`v-show` would write a style attribute), so `aria-controls` always resolves; its header counts shown, required, blank inputs inside (Other picked counts as answered) whenever there are any.
- **Messages and Submit** (group 7). A value the input refuses shows its message at once unless it is only unfinished (a `multi` under its `min`, a `rows` missing rows: carry's `fits`); once a Submit has found a problem, every shown input says what it still needs. The view keeps that problem (`blockProblem`, with a count so each press acts) until a Submit passes or the version or page changes; `BlocksPage` opens the groups around the first problem, scrolls it to the centre (no smooth scroll under reduced motion) and focuses its control.
- **Controls** (group 7). `choice` is a `fieldset` with role `radiogroup` carrying `aria-required` and `aria-invalid`; `multi` says it is required in its fieldset's description ("Required.", with its minimum), not on each checkbox (branch review); each `rows` row is a radiogroup named `<label>: <cells>` (cells joined with ` · `, numbers with thousands commas and their fraction as written) carrying them, with its note "Note on <that name>", and each row with its note is one `tbody`, so they stripe together. The toggle is a checkbox with `indeterminate` for unset and no `required`. Emptying a `field`, a `choice`, a `multi` or a `rows` takes its value away; emptying a `number` or `date` with a default stages `null`; a number box holding text that isn't a number yet reads as blank. A row note typed before its row's pick waits as `{choice: "", note}`: unfinished, like a missing row, so it carries with its `rows` value (carry's `fits` sets such rows aside), answers nothing for a folded group's count, shows no message until Submit, and is then refused as "Pick for each row you noted.", optional or not, so it is never sent. A blank row note (spaces only too) is left out, never `null`. `setMulti` keeps picks in the listed order. The Submitted tag sits after the option, the row's choice or the control, and describes it.
- **Slider look** (group 7). The slider is the browser's range control tinted with `accent-color: primary`: a filled part drawn from tokens alone would need a per-value style. `DESIGN.md`'s slider line says so, and its toggle line now names the `indeterminate` property. A slider with no value yet shows its thumb at `min` and "Not set"; a click, or a key that moves a slider (Home, End, arrows, Page Up or Down), takes the value under the thumb first, so `min` can be picked from the keyboard. A number box's unit describes the box.
- **Option card** (group 7). `OptionCard` takes `kind` (radio or checkbox), emits the option id and whether it is now checked, and with `interactive: false` attaches no listeners; `QuestionCard` draws its Other card with it too, its text box in the card's slot.
- **A `null` show-if test is a test** (branch review, 12/6/2026). `equals`, `in`, `includes` and `answered` written as `null` count as present and fail at their own key (`showIf.equals`), so `{"input": "t", "equals": null, "answered": true}` no longer passes as one test. A lone `equals: null` now fails at `showIf.equals` rather than `showIf`.
- **Blank display text** (branch review). An input's `label`, a group's `title`, a `text` or `callout` `body`, an option's `name` and each `rows` choice must hold more than white space (`trim()` not empty), checked in the block walk; the 1–200 code-point label limit is unchanged. These checks are block-only (`check_options` serves only block inputs), so options, plan and draft pages keep accepting what they did. Table and `rows` column headings may be blank (a corner heading is fine); `help`, `caption` and `placeholder` are optional and not checked.
- **An empty page note is accepted** (branch review). A blocks answer with `"note": ""` is taken as sent, as options pages take it; this is deliberate, not a gap.
- **The rebuild error names the backup** (branch review). When `foreign_key_check` stops a rebuild, the error says to rename the backup ending `.pre-v<N>` before trying again, so the next try writes a fresh one; the README's Going Back Before Block Pages says the same.
- **Row maps take any id** (branch review). Row picks are built from entries (`Object.fromEntries`), an existing row keeping its place, and `RowsInput` reads them with `Object.hasOwn`, so a row id of `__proto__` is an ordinary key, as input ids already were. The other places that copy row maps (`readStaged`, carry, `validate`, payloads, read-back) were already safe.
- **Clear** (branch review). An optional `choice`, an optional `toggle` holding a value, and each row of an optional `rows` with a pick or note show a text-styled Clear button (a new Text button style in `DESIGN.md`), never in a preview or on a closed form. It takes the value away (`dropInput`, which now also drops Other text), or stages `null` for a toggle with a default as number and date do, and moves focus to the control; so blank, and `showIf` `answered: false`, can be reached again.
- **Problems point at the right control** (branch review). After a Submit finds a problem, focus goes to the Other text box when that is the problem, and for `rows` to the first row at fault; only rows at fault carry `aria-invalid` and point at the message (every row when none is at fault on its own). The switch track takes the `danger` edge; the slider has none, so its message carries it. A folded group's count describes its button.
- **Spec deltas avoid add-report-charts' text.** Block rules are added as new requirements rather than edits to requirements `add-report-charts` also modifies (`Per-Type State Shapes`, `Skill Has Page Examples`), so the two changes archive without overlapping edits.

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1. Migration | `db::open`, migrations 0001–0005 | `Migration { sql, rebuild }`, `0006_blocks_type.sql`, `SCHEMA_VERSION = 6`, `agent-office.sqlite.pre-v6` backup, `tests/fixtures/rollback_v6.sql` and the README's Going Back section |
| 2. Block data | `PageType`, `typed`, `invalid`, `check_structure` | `PageType::Blocks`, `BlocksData`, `Block`, input structs, `PageData::Blocks`, `PageState::Question` for blocks, block constants |
| 3. Answer check | Group 2's types | `BlocksAnswer`, `BlockValue`, `visible_inputs(blocks, values, other) -> HashSet<&str>`, `check_answer` blocks arm, Waiting on You with `blocks`, `tests/fixtures/show_if_cases.json` |
| 4. Web model | Group 3's fixture, `answerData`, `buildAnswer` | `web/src/blocks/constants.ts`, `BlocksData` types in `pages/shapes.ts`, `blocksData()`, `effectiveValues()`, `visibleInputs()`, `checkValue()`/`firstProblem()`, `buildAnswer` blocks arm, `PAGE_TYPE_ICONS.blocks` |
| 5. Staging and carry | Group 4 | `Staged.inputs`, `Staged.outline`, `workOf` with inputs, `stage.ts` input setters, `fingerprints`/`itemsOf` for blocks, `carryOver` blocks arm (D7), `readAnswer`, `sameAsAnswer`, `prefill`, `answerLines` blocks arms |
| 6. Tokens and docs | `DESIGN.md`, `theme.css` | Input control and callout tokens |
| 7. Drawing | Groups 4–6 | `web/src/pages/OptionCard.vue` (extracted from `QuestionCard.vue`), `web/src/blocks/*.vue`, `PageView` and `PagePreview` bodies |
| 8. Skill | Groups 2–3 | `SKILL.md` Block Pages, `examples/blocks.data.json`, README and roadmap rows |

## Review Focus

- The migration and runner (group 1): foreign keys off only around the rebuild and always back on, the explicit column list, `foreign_key_check`, the backup rule, and two openers racing.
- Show-if parity (groups 3 and 4): the shared case table is the only guard; every case runs on both sides.
- The answer check order (D3) and its paths; no hidden or unknown input ever accepted.
- Carry-over (group 5): what clears after changed content, and that a pre-fill never brings a value the shown version would refuse.
- Drawing (group 7): no `style` attributes or `:style`, agent text never markup, element ids from our prefix, previews inert.

## Left to the Builder

- Component structure inside `web/src/blocks/`.
- Exact error-path spelling for nested maps, following the existing `ANSWER_MAPS` bracket rule.
- Visual details within `DESIGN.md`'s tokens (the switch, the slider track, the row-pick table on narrow screens).

## Overlap

Re-checked 12/6/2026 for the task plan: `keep-submitted-answers` merged (PR 18, `be00779`) and is merged into this branch; D5 and D7 now follow it. At that time `add-report-charts` was still open, to be merged in once it landed (task 0.1, then the Acceptance re-run). Superseded: it merged (PR 20, `630cfd1`) and was merged into this branch at `797f5f1` (next paragraph).

After group 3 (12/6/2026): `add-report-charts` merged (PR 20, `630cfd1`) and was merged into this branch with one merge commit. Its rows and text are kept; the two `MAX_UNIT_CHARS` constants (both 24) became one. Its spec edits (`Per-Type State Shapes`, `Skill Has Page Examples`, `Reports Are Sanitised Into a Shadow Root`, `Contrast`) don't overlap this change's deltas; `openspec validate add-block-pages --strict` passes.

Task 0.1 (12/6/2026): `main` at `5e5d238` (the keep-submitted-answers hands-on note) merged with one merge commit; `add-report-charts` not yet landed.

First checked 12/6/2026 against `main` at `9977d98`:
- `feat/add-report-charts` (`add-report-charts`, approved, being built): edits `shapes.rs`, `page-store`, `browser-ui`, `visual-identity`, the skill, `DESIGN.md`, README and roadmap. No shared requirement; text conflicts likely in `shapes.rs` and the skill. No ordering dependency, but D12's chart block builds on it.
- `feat/keep-submitted-answers` (`keep-submitted-answers`, planned): changes how question pages show submitted answers and pre-fill the next round. Shares `browser-ui` and `web/src/answer/`. Whichever lands second extends the other to block pages (D7).
- `feat/add-release-builds` (`add-release-builds`, `add-self-update`): no migration of its own (last is `0005`), so `0006` is free; no shared requirement.

## Baseline

Task 0.2 (12/6/2026, branch at `08dc56f`): every Acceptance command passed (cargo test, clippy, fmt, web build, cargo build, typecheck, Vitest 193, Playwright 167, design lint with no errors). No pre-existing failures.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| Discovery (12/6/2026) | Two fresh subagents, read-only: rendering routes under the CSP and their threats; agent needs and public prior art (A2UI, Adaptive Cards, Block Kit, json-render, JSON Forms, MCP Apps, OpenAI Apps SDK, Claude artifacts) | Not a design review. Agreed: a catalogue is safest and fits the service's strict shapes and path errors; agent CSS needs a property allow-list and a clipped box. Differed on agent JavaScript under the CSP; reconciled as possible from a second origin at a stated cost | Approaches and D1 written from them |
| Builder check (12/6/2026) | Fresh general-purpose subagent reading the design as its builder | 0 for the owner; 9 the design now settles: show-if on absent values, defaults counting for show-if and re-applying on a new version, Other against `equals`, hidden staged values carrying, no per-row required flag and row notes apart from `allowNote`, optional `multi` with a `min`, the views that learn the type, a backup before the migration, number bounds | D2, D4, D5, D7, D8 |
| 1 (12/6/2026) | Fresh general-purpose subagent, adversarial design review against the code | 7: the migration can't run in the current runner (foreign keys inside one transaction; checked on SQLite); blocks pages missing from Waiting on You; Rust and JavaScript compare `10` and `10.0` differently; "answered" and the operators per input type undefined; defaults in folded groups answered unseen; carry-over kept picks after the content they depended on changed; publish accepted unanswerable pages | D8 runner change, `foreign_key_check` and backup; D5 Waiting on You; numbers as 64-bit floats with shared cases; blank-is-absent rule and the operator table; no defaults in folded groups; content blocks are items and a change clears the inputs after them; publish checks for bounds, steps and duplicates. Minor (9): Submit stays enabled and names the problem; answer rows use ids for older versions; types checked before visibility; `rows` wording; JSON values in the staged store; scoped element ids; callouts unlike app banners; code-point lengths; the icon and other views |
| 2 (12/6/2026) | Same reviewer, confirmation pass | All round 1 findings fixed. 3 new: optional `multi`'s `min` default contradicted the publish check; a group's fingerprint covered its children, so one edit cleared most of a page, and a removed block had no clearing point; Other on a `choice` was both answered and not. Minor: pending migrations before a rebuild, a torn file backup, blank and over-long row notes | `min` defaults to 1; groups fingerprinted by their own fields, blocks keyed within their parent, removed blocks clear what followed them; Other is answered but matches no option; earlier migrations commit first, `VACUUM INTO` backup in the opener, row notes 1–4,000 characters |
| 3 (12/6/2026) | Same reviewer, confirmation pass | 0. All round 2 findings confirmed fixed. Minor: a leftover or racing `.pre-v6` backup could block startup | Only the opener applying `0006` writes the backup; an existing copy is kept. The reviewer stated no further material findings |
| Plan 1 (12/6/2026) | Fresh general-purpose subagent, adversarial plan review against the code | 6: serde's tagged enums lose the path inside a block; racing openers and a crash could break the `.pre-v6` backup; schema 6 broke `open_is_idempotent` and the v4 rollback test, and no Going Back section; the group order failed the every-type tests and `typecheck` until groups 6 and 8; the removed-block carry rule needed structure `Staged` didn't keep; where defaults are merged was unnamed | Hand walk with path prefixes; temp file plus hard link for the backup, and a racing scenario; the tests listed, `rollback_v6.sql` and a README section; the fixture, the skill's type row and the icon moved earlier; `Staged.outline`; `effectiveValues`. Minor (11): orphan rows need foreign keys off; 0006's exact DDL; scenario wording; two scenarios added; `visible_inputs` signature; `OptionCard` extracted and `useScopedId`; `workOf`; group 4 to T2; `MAX_ID_CHARS`; the blocks payload in Answer Kinds and Payloads |
| Plan 2 (12/6/2026) | Same reviewer, confirmation pass | 0. All round 1 findings confirmed fixed. Minor (6): `each_page_type_renders_from_fixture` publishes a fixed list; block structs and their `type` key, and where the parsed tree lives; the rollback script's own foreign-keys line; a stale `.pre-v6` after going back; clearing a defaulted input; leftover temporary backups. The reviewer stated no further material findings | The fixture added to the test's list; structs parsed without `type`, `BlocksPage` holds the tree; the script starts with `PRAGMA foreign_keys = OFF; BEGIN;`; rename `.pre-v6` after going back; `null` stages a cleared input; the racing scenario checks for temporary files |
| Plan approval (12/6/2026) | The owner, on the plan page `add-block-pages-plan`, version 1 (`by_person: true`) | Approved with no changes (D1, Plan approval) | Implementing on `feat/add-block-pages` |
| Branch review (T3, 6 reviewers, 12/6/2026) | Six fresh subagents reviewing the branch against the design and the code | 1: a `rows` row id of `__proto__` misbehaves in the browser (raised by 2 of 6). Minor: a `null` show-if test beside a real one published; blank labels, titles and other display text published; the rebuild error didn't name the `.pre-v6` backup; README rollbacks ran without `-bail`; skill gaps (whole-page limits, `rows` value wording, content block ids, blocks in Update Live State); doc nits | Fixed in the commits that follow; see Builder Decisions (branch review) |
