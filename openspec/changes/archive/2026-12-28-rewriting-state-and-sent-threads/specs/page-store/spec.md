## MODIFIED Requirements

### Requirement: Seeded State and Republish Rules
Initial state SHALL seed a page's state only when the page is created. For options, decisions, plan, draft and report pages, a new version SHALL clear `status`, `result`, `closed` and `rewriting` in the same transaction. For checks and work pages, publishing SHALL never touch state.

#### Scenario: Republishing a work page keeps state (`republish_work_page_keeps_state`)
- **WHEN** a work page with live items is published again
- **THEN** its state is unchanged

#### Scenario: Republishing reopens a closed question page (`republish_reopens_closed_question_page`)
- **WHEN** a closed options page with a result and status is published again
- **THEN** `closed`, `result` and `status` are cleared, so the new round is open, and the state revision goes up

#### Scenario: Republishing ends a rewrite (`republish_clears_rewriting`)
- **WHEN** an options page and a report with `rewriting: true` are each published again
- **THEN** neither has `rewriting` in its state

### Requirement: Per-Type State Shapes
State SHALL match its type: options, decisions, plan and draft hold `status`, `result`, `closed`, `rewriting`, `updated`; checks holds `status`, `updated`, `order[]` and `steps` (state pending, running, pass, fail or skipped); work holds `items` keyed rows; report holds `status`, `closed`, `rewriting` and `charts` (Report Chart State). `rewriting` is `true`, `false` or `null`. `result` is `{heading, text, rows[{name, url?, outcome, note?}]}`.

#### Scenario: Check step with an unknown state (`rejects_check_step_with_unknown_state`)
- **WHEN** a checks page's state sets a step's state to a value outside pending, running, pass, fail or skipped
- **THEN** the publish or patch fails with `InvalidData` naming the path

#### Scenario: Which pages can be rewritten (`rewriting_is_state_on_question_pages_and_reports_only`)
- **WHEN** `rewriting: true` is patched onto one page of each type, and `rewriting: "yes"` onto an options page
- **THEN** every question page and the report take it, and the checks page, the work page and the text fail with `InvalidData` naming `rewriting`

### Requirement: Block Page State
A blocks page's state SHALL take the question-page shape (`status`, `result`, `closed`, `rewriting`, `updated`), and a new version SHALL clear `status`, `result`, `closed` and `rewriting` in the same transaction, as for options pages.

#### Scenario: Question state (`block_page_takes_question_state_and_republish_clears_it`)
- **WHEN** a blocks page's state is patched with `result` and `closed: true`, and then with `steps`, and the page is published again
- **THEN** the first patch succeeds, the second fails with `InvalidData{path:"steps"}`, and the new version's state has no `status`, `result` or `closed`

### Requirement: Page Listing
The store SHALL list every page as a summary: id, type, title, owning session, current version, state revision, whether it is closed, whether it is being rewritten, when it was created, when it last changed (`updated_ms`), when it was pinned (`pinned_ms`, null when not pinned), and how many of its answers are Held and how many Claimed.

#### Scenario: Every page is listed (`pages_lists_every_page`)
- **WHEN** three pages of different types have been published
- **THEN** the listing returns all three with their current versions

#### Scenario: Summary carries change time, pin and counts (`page_summary_has_change_time_pin_and_counts`)
- **WHEN** a page is published, patched and pinned, and has one Held and one Claimed answer
- **THEN** its summary's `updated_ms` equals the patch time its page view reports, and it has a `pinned_ms`, `held: 1` and `claimed: 1`, while another page's summary has `pinned_ms: null`, `held: 0` and `claimed: 0`

#### Scenario: Being rewritten (`page_summary_and_preview_say_rewriting`)
- **WHEN** one of two pages has `rewriting: true`
- **THEN** its summary and its preview say `rewriting: true`, and the other's say `false`
