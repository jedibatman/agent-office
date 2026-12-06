## ADDED Requirements

### Requirement: Block Pages Drawn From Their Blocks
The UI SHALL draw a blocks page's `blocks` in order with its own components: `text` and `callout` bodies, every `help` and every option `summary` through the existing Markdown renderer; `table` and `rows` cells as plain text, numbers right-aligned; `group` as a titled box, closed at first when `folded`. Element ids SHALL be built from a page-scoped prefix and the block's position, never from an agent id alone. No block SHALL carry a `style` attribute.

#### Scenario: Every block draws (`block_page_draws_every_block_type`)
- **WHEN** the skill's block example and a page with one of each block type are opened
- **THEN** each block is on screen in order, with labels, help, the slider's value, unit and ends, the recommended mark, a folded group closed, and no `style` attribute anywhere in the page body

#### Scenario: Agent text stays text (`block_text_is_never_markup`)
- **WHEN** a label, a table cell, a row cell and a callout body hold `<img src=x onerror=alert(1)>`
- **THEN** the label and cells show it as text, the callout's Markdown shows it as text, and nothing runs

### Requirement: Block Input Controls
`choice` and `multi` SHALL draw as the options page's option cards, recommended options marked and none picked at first; `field` as a text box or text area; `number` as a number box or a slider showing its value and unit, with `min` and `max` at its ends; `date` as a date box; `toggle` as a switch; `rows` as a table with a pick per row and, when `note` is on, a note box per row. Each input SHALL have a visible label, its `help` beneath, and `aria-describedby`, `aria-required` and `aria-invalid`.

#### Scenario: Controls are labelled (`block_inputs_are_labelled_and_described`)
- **WHEN** a page with one input of each type is opened and checked with axe in light and dark
- **THEN** every control is named by its label and described by its help, required ones are marked, and axe reports no violations

### Requirement: Show-If in the Browser
The UI SHALL show a block only while it is visible by the shared show-if rule, worked out from the staged values (defaults included) as they change. A value staged for an input that becomes hidden SHALL stay staged, come back when the input shows again, and never be sent; a hidden input's default SHALL never be sent.

#### Scenario: Fields follow answers (`show_if_reveals_and_hides_inputs`)
- **WHEN** you turn on a toggle that reveals a slider, move the slider, turn the toggle off, submit, and then turn it on again in a new round
- **THEN** the slider appears and disappears with the toggle, the answer `take` prints has no value for it, and the slider shows its moved value again when revealed before Submit

#### Scenario: Shared cases (`show_if_matches_shared_cases`)
- **WHEN** the Vitest test runs every case in `crates/ao-core/tests/fixtures/show_if_cases.json`
- **THEN** the browser's visible inputs equal each case's expected set

### Requirement: Block Page Submit
On a blocks page, Submit SHALL send `{values, other?, note?}` holding only visible inputs that have a value. Pressing Submit with a visible required input unanswered, or a value out of its type or bounds, SHALL send nothing, name the first such input in reading order by its label, and scroll it into view; each refused value SHALL show its message under the control. A folded group holding unanswered required inputs SHALL say how many in its header.

#### Scenario: Answer a block page (`answers_block_page_end_to_end`)
- **WHEN** you pick a choice, two multi options, type a field, set a number, a date and a toggle, and pick per row with one row note, then submit
- **THEN** `agent-office take` prints one person-made answer with exactly those `values`, the version shown, and no key for anything left blank

#### Scenario: Missing or bad input named (`block_submit_names_first_problem`)
- **WHEN** you press Submit with a required field inside a folded group left blank and a number above its `max` earlier on the page
- **THEN** nothing is sent, the number is named and scrolled to, its message shows under it, and the folded group's header says 1 unanswered

### Requirement: Block Values Kept and Carried
Staged block work SHALL be kept in local storage as JSON values per input (`Staged.inputs`, keyed `i:<id>`), with Other text and notes, and restored on reload with each value's type intact. A stored value of a shape no input takes SHALL be dropped from the record, never the whole record.

#### Scenario: Reload keeps block values (`reload_keeps_block_values`)
- **WHEN** you stage a multi, a number, a toggle and a rows value with a note, then reload
- **THEN** every value is back, typed as staged

### Requirement: Block Carry-Over
On a new version, and for the pre-fill from your last answer, a staged block value SHALL carry when its input is still there with the same definition (`showIf` included) and the value is still valid for it; a `rows` value carries whole or not at all. A new or changed content block SHALL clear the values of inputs after it in its group, nested groups included; a removed one clears those that followed it there. A group's own change clears nothing. Cleared and new inputs start at their `default`.

#### Scenario: Changed content clears what follows (`changed_content_clears_following_inputs`)
- **WHEN** you stage values on inputs before and after a table in one group, and one in another group, and the agent publishes a version that changes the table
- **THEN** the value before the table and the one in the other group stay, the one after the table is cleared and back at its default, and the table is marked Changed

#### Scenario: Carry rule cases (`carry_blocks_follows_the_rule`)
- **WHEN** the Vitest carry tests move staged work across versions that change an input's bounds, its `showIf`, a group's title, remove a content block, add an input and drop a row from a `rows` block
- **THEN** each value is kept or cleared, and each item marked, as the block rule says

### Requirement: Block Change Marks
On a new version of a blocks page, every new or changed input and content block SHALL be marked New or Changed, as items on the other question pages are.

#### Scenario: Marks on blocks (`block_changes_are_marked`)
- **WHEN** the agent publishes a version that adds an input, rewords a text block and leaves the rest
- **THEN** the input is marked New, the text block Changed, and nothing else is marked

### Requirement: Submitted Block Answers on the Form
On a blocks page the submitted answer, the read-only state, Change Answer, Submit only for a changed answer and the pre-fill of a new version SHALL work as on options pages, each input with a value carrying a Submitted mark. The answer list SHALL show one line per value, named from the version on screen: label first, option names, Yes or No for a toggle, one line per row, the note last; an input or option that version lacks shows its id.

#### Scenario: Read back after Submit (`block_answer_stays_on_the_form`)
- **WHEN** you submit a blocks page, then reload it
- **THEN** each value shows on the form with a Submitted mark, the form is read-only until the agent replies, and the answer row lists `Label: value` lines

#### Scenario: Pre-fill from the last answer (`block_page_pre_fills_from_last_answer`)
- **WHEN** you answered version 1 and the agent publishes version 2 changing one input's bounds
- **THEN** version 2 shows the other values pre-filled with the pre-fill line, the changed input at its default and marked Changed

### Requirement: Block Previews
Card and finder previews of a blocks page SHALL draw the same block components inert: controls disabled, no listeners, defaults shown, no staging.

#### Scenario: Inert preview (`block_preview_draws_inert`)
- **WHEN** a blocks page's card opens over another blocks page
- **THEN** the preview shows its labels and table, nothing in it is in the tab order, no element id appears twice, and the page behind keeps its staged values

## MODIFIED Requirements

### Requirement: Page Types Drawn From Their Shapes
The UI SHALL draw options, decisions, plan, draft, checks, work and blocks pages from their data and state shapes, laid out as the owner's it-pages kit lays them out, applying the defaults the store keeps unapplied: `other` true, `allowNote` true, `choices` Approve, Reject and Defer, `doneDays` 14, `staleHours` 48 and the block defaults. Every page SHALL show its title, `item` link, `summary`, `expires` as "Answer by m/d/yyyy", `status` and `result`.

#### Scenario: Each type draws (`each_page_type_renders_from_fixture`)
- **WHEN** each of the adapted M1 fixtures, and the skill's block example, is published and opened
- **THEN** its questions, asks, sections, drafts, steps, rows or blocks are on screen, with the defaults applied

### Requirement: Staging and One Submit
On options, decisions, plan, draft and blocks pages, choices SHALL be staged locally and sent together by one Submit as an `Answer` with that type's payload, the version on screen and a ULID client id. Before sending, the UI SHALL check what the service checks (required items answered, Other text present, block values in bounds) and the kit's own rules (a note on Request Changes and on a Change verdict, no Approve over a draft's limit), and say what is missing.

#### Scenario: Answer each type (`answers_each_question_type_end_to_end`)
- **WHEN** you answer an options, a decisions, a plan and a draft page in the browser
- **THEN** `agent-office take` prints one person-made answer per page with exactly the payload chosen and the version shown

#### Scenario: Missing answer (`submit_names_the_missing_question`)
- **WHEN** you press Submit with a required question unanswered
- **THEN** nothing is sent and the UI names that question

### Requirement: Submitted Answer Stays on the Form
On options, decisions, plan, draft and blocks pages, while you aren't changing your answer, the form SHALL show your latest person-made answer to the version on screen, read back from the saved answer, so it shows after Submit, after a reload and on a closed page. Each pick it holds (an option, a decision choice, a verdict, a block value) SHALL carry a Submitted tag, which stays on that pick while you change your answer. Answers made by agents SHALL NOT be shown on the form.

#### Scenario: Picks stay after Submit and reload (`submitted_picks_stay_on_the_form`)
- **WHEN** you pick options on an options page and submit while the next page read is held back, then let it through, then reload the tab
- **THEN** the form shows your picks with Submitted tags throughout, never empty, and local storage holds no staged work for the page

#### Scenario: Every type reads back (`each_type_shows_its_submitted_answer`)
- **WHEN** you submit a decisions page with a note, a plan with Other text and Request Changes, and a draft with an edited text
- **THEN** each form shows exactly what was sent: the choices and note, the Other text and verdict, and the edited text with its verdict
