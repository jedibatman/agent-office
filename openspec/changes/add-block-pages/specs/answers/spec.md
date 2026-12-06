## ADDED Requirements

### Requirement: Block Page Answers
An `Answer` on a blocks page SHALL carry `{values, other?, note?}`. `values` maps input ids to values typed by their input: an option id (`choice`), distinct option ids (`multi`), a string (`field`), a number, a calendar date `YYYY-MM-DD`, a boolean (`toggle`), or for `rows` an object keyed by row id of `{choice, note?}`, notes 1–4,000 characters. `other` maps a `choice` with `other` on to 1–4,000 characters. A blank value (`""`, `[]`, `{}`) SHALL be refused at its key; a blank input has no key.

#### Scenario: Every input type answers (`accepts_block_answer_for_every_input_type`)
- **WHEN** a blocks page with one input of each type is answered with a value for each, and a choice with Other text instead of a value
- **THEN** the answer is stored and `take` returns its data as sent

#### Scenario: Blank values refused (`rejects_blank_block_values`)
- **WHEN** an answer sends `""` for a field, `[]` for a multi, `{}` for a rows block, or a rows note of `""`
- **THEN** it fails with `InvalidData` at that key, such as `values["tags"]`

### Requirement: Block Answer Checks
A blocks answer SHALL be checked against the version it answers, each failure `InvalidData` naming its path, in this order: (1) the payload shape; (2) every key of `values` and `other` is an input on that version, `other` only for a `choice` with `other` on, a key in both maps failing at `other["x"]`; (3) each value has its input's type and bounds (`min`, `max`, step, `maxLength` in code points, the `multi` count, calendar dates, known ids), numbers compared as 64-bit floats.

#### Scenario: Unknown and doubled keys (`rejects_unknown_or_doubled_block_keys`)
- **WHEN** an answer has a value for an input the version lacks, Other text for a choice without `other`, or the same choice in both `values` and `other`
- **THEN** each fails with `InvalidData` at `values["x"]`, `other["x"]` or `other["x"]`

#### Scenario: Values out of bounds (`rejects_block_values_out_of_bounds`)
- **WHEN** an answer gives a number above `max`, a number off its step, a field over `maxLength` code points, a multi with fewer than `min` picks or a repeated pick, a date `2026-02-31`, a rows choice that isn't listed, or a rows value for an unknown row
- **THEN** each fails with `InvalidData` naming the path, such as `values["checkpoints"]["s1000"].choice`

#### Scenario: Hidden inputs refused, required ones needed (`block_answer_respects_show_if`)
- **WHEN** an input shown only if a toggle is true gets a value while the toggle is false; and separately the toggle is true and that required input is left out
- **THEN** the first fails at that input's key and the second at `values["<id>"]`, while the toggle true with the input answered is accepted

#### Scenario: Types before visibility (`block_answer_checks_types_before_visibility`)
- **WHEN** an answer gives a string for a toggle that a later input's `showIf` reads, and that later input has a value
- **THEN** it fails at the toggle's key, not the later input's

### Requirement: Block Answer Visibility
After the type checks, a blocks answer SHALL be checked, in order: (4) visibility is worked out from the submitted values, and a hidden input with a value or Other text fails at its key; (5) every visible required input has a value, or Other text for a `choice` with `other`, else it fails at `values["<id>"]`; (6) `note` is present only when `allowNote` is on.

#### Scenario: Note refused when the page disallows it (`block_note_refused_when_page_disallows_it`)
- **WHEN** a blocks answer carries a `note` and the page sets `allowNote` to false
- **THEN** it fails with `InvalidData{path:"note"}`, while the same answer without a note is accepted

### Requirement: Show-If Cases Shared With the UI
Visibility SHALL be worked out by one function, `visible_inputs`: a block is visible when every group around it is visible and its own `showIf` holds. A condition on an absent or hidden input sees no value, so `equals`, `in` and `includes` are false and `answered: false` is true; a `choice` answered with Other text matches no option but is answered; numbers compare as 64-bit floats. The cases in `crates/ao-core/tests/fixtures/show_if_cases.json` SHALL pass in Rust and in Vitest.

#### Scenario: Shared cases pass (`show_if_cases_match_fixture`)
- **WHEN** every case in the fixture (each form against each input it fits; absent, blank and Other values; `10` against `10.0` and `0` against `-0`; a condition on an input inside a hidden group; a default that triggers a condition) is evaluated
- **THEN** the visible inputs equal the case's expected set

## MODIFIED Requirements

### Requirement: Answer Kinds and Payloads
An answer SHALL have a kind: `Answer`, `Message` or `Comment`. An `Answer` payload SHALL match its page type: options `{answers, other?, note?}`, decisions `{decisions{askId: {choice, note?}}}`, plan `{answers, other?, verdict, note?}`, draft `{answers?, other?, drafts{draftId: {verdict, edited, text?, note?}}}`, blocks `{values, other?, note?}`, or fail with `InvalidData{path}`.

#### Scenario: Payload that does not match the type (`rejects_payload_that_does_not_match_type`)
- **WHEN** an `Answer` is submitted to a decisions page with a payload missing `decisions`
- **THEN** the submit fails with `InvalidData` naming the path and nothing is stored

#### Scenario: Plan and draft verdicts are limited (`rejects_verdict_outside_allowed_values`)
- **WHEN** a plan answer's verdict is not `approve` or `changes`, or a draft's verdict is not `approve`, `change` or `skip`
- **THEN** the submit fails with `InvalidData` naming the path

### Requirement: Waiting on You
Waiting on You SHALL list pages of type options, decisions, plan, draft or blocks whose state is not closed and whose current version has no person-made `Answer`-kind answer that is Held, Claimed or Taken. Messages, comments, agent-made answers and set-aside answers SHALL NOT count (set-aside: owner decision 12/3/2026).

#### Scenario: What counts (`waiting_on_you_ignores_messages_closed_pages_and_nonquestion_types`)
- **WHEN** pages exist that are closed, are checks, work or report, have only messages, or have only agent-made answers
- **THEN** closed pages and non-question types are not listed, and pages with only messages or agent-made answers are still listed

#### Scenario: Set-aside answers don't count (`set_aside_answer_keeps_page_waiting`)
- **WHEN** a page's only person-made `Answer` has been set aside
- **THEN** the page is still listed, while a Held, Claimed or Taken person-made answer takes it off

#### Scenario: Block pages wait (`waiting_on_you_lists_block_pages`)
- **WHEN** an open blocks page has no answer, and then gets a person-made answer
- **THEN** it is listed, and then it is not

### Requirement: Kinds Allowed per Page Type
An `Answer`-kind submit to a checks, work or report page SHALL be refused with `InvalidData{path:"kind"}`; options, decisions, plan, draft and blocks pages take it. A `Comment`-kind submit to any page other than a report SHALL be refused with `InvalidData{path:"kind"}`. A `Message` SHALL be accepted on any page type.

#### Scenario: Answer to a checks page (`answer_kind_to_checks_page_is_refused`)
- **WHEN** an `Answer`-kind submit targets a checks page
- **THEN** it fails with `InvalidData{path:"kind"}`

#### Scenario: Comment outside a report (`comment_kind_only_on_report_pages`)
- **WHEN** a `Comment`-kind submit targets an options page
- **THEN** it fails with `InvalidData{path:"kind"}`, while the same comment on a report page is accepted

#### Scenario: Answer on a blocks page (`answer_kind_accepted_on_block_pages`)
- **WHEN** an `Answer`-kind submit with a valid blocks payload targets a blocks page
- **THEN** it is accepted

