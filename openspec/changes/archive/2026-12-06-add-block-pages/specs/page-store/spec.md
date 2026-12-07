## ADDED Requirements

### Requirement: Block Page Data
A `blocks` page's version data SHALL hold the common fields, `blocks` (1 or more blocks, drawn in order) and `allowNote` (default true). A block SHALL be an object with a `type` from the catalogue (Content Blocks, Input Blocks) and that type's fields; unknown fields SHALL be refused. Any block MAY have `id` and `showIf`. Failures SHALL be `InvalidData` naming the path through the tree, such as `blocks[3].blocks[0].options[2].id`.

#### Scenario: Every block type publishes (`publishes_block_page_with_every_block_type`)
- **WHEN** a blocks page holds one of each content and input type, a group holding a group, and a `showIf` on a later input
- **THEN** the publish succeeds and the data reads back exactly as published, with no defaults written into it

#### Scenario: Unknown block type or field (`rejects_unknown_block_type_naming_its_path`)
- **WHEN** a page's third block has type `chart`, or a `toggle` inside a group has an unknown field `colour`
- **THEN** each publish fails with `InvalidData` at `blocks[2].type` or `blocks[0].blocks[1].colour`, and nothing is written

### Requirement: Content Blocks
Content blocks SHALL be `text` (`body`, light Markdown), `callout` (`tone` `info`, `warning` or `risk`; `body`), `table` (`columns`, `rows`, `caption?`; each row as long as `columns`, cells strings, numbers or `null`) and `group` (`title`, `blocks` 1 or more, `folded` default false).

#### Scenario: Bad content blocks (`rejects_bad_content_blocks`)
- **WHEN** a callout has tone `danger`, a table row is shorter than its columns, or a group holds no blocks
- **THEN** each publish fails with `InvalidData` naming the offending path

### Requirement: Input Blocks
Input blocks SHALL be `choice` (`options`, `other` default false), `multi` (`options`, `min` default 1, `max` default the option count), `field` (`multiline`, `maxLength` 1–4,000 default 4,000, `placeholder?`), `number` (`min?`, `max?`, `step?` above 0, `unit?`, `control` `box` or `slider`, `default?`), `date` (`min?`, `max?`, `default?`), `toggle` (`default?`) and `rows` (`columns`, `rows` of `{id, cells}`, `choices` 1–8 strings, `note` default false), options in the options page's shape.

#### Scenario: Input defaults stay unwritten (`block_defaults_apply_in_validation_not_storage`)
- **WHEN** a page omits `allowNote`, a multi's `min` and `max`, a field's `maxLength` and a number's `control`, and is answered with every option of the multi
- **THEN** the publish succeeds, the stored data reads back exactly as published, and the answer is accepted

### Requirement: Block Ids and Labels
Every input SHALL have `id`, `label` (1–200 characters), `help?` (light Markdown) and `optional` (default false). An input's `label`, a group's `title`, a `text` or `callout` block's `body`, an option's `name` and each `rows` choice SHALL hold more than white space. Ids SHALL match `^[a-z0-9_-]{1,64}$`; block ids SHALL be unique across the page, groups included, option ids within their input and row ids within their `rows` block.

#### Scenario: Ids checked (`rejects_bad_block_ids`)
- **WHEN** an input has no `id`, two blocks share an id (one inside a group), an id holds an upper-case letter, two options of one input share an id, or two rows of one `rows` block share an id
- **THEN** each publish fails with `InvalidData` naming the offending path

#### Scenario: Blank display text refused (`rejects_blank_block_display_text`)
- **WHEN** a label is a space, a group's title is empty or spaces, a text or callout body is blank, an option's name is blank, or a `rows` choice is a space
- **THEN** each publish fails with `InvalidData` naming that field, while text with spaces around its words publishes

### Requirement: Block Page Limits
A blocks page SHALL hold at most 300 blocks and 100 inputs, counted across groups, with groups nested at most 3 deep, at most 50 options per input, `table` at most 20 columns and 500 rows, and `rows` at most 20 columns and 200 rows. Text lengths SHALL count Unicode code points. Every number on the page SHALL be within ±1e15. The page's byte, depth and node limits still apply.

#### Scenario: Over a limit (`rejects_block_page_over_limits`)
- **WHEN** a page has 301 blocks, or 101 inputs, or a group 4 deep, or 51 options in an input, or a table row shorter than its columns, or a label of 201 code points, or a number of 2e15
- **THEN** each publish fails with `InvalidData` naming the path (the page's `blocks` for the counts) and nothing is written, while a label of 200 code points made of emoji publishes

### Requirement: Block Pages Publish Only When Answerable
Publishing SHALL refuse, with `InvalidData` and its path: `min` above `max` on `number` or `date`; a `multi` whose `min` is below 1 or above `max`, or whose `max` is above its option count; a `default` out of bounds, or for `number` off its step (`|(v − base)/step − round((v − base)/step)| ≤ 1e-9`, `base` being `min` or 0); a slider without `min` and `max`; duplicate `rows.choices`; a `default` inside a folded group; a date that is not a real calendar date.

#### Scenario: Unanswerable inputs refused (`rejects_unanswerable_block_inputs`)
- **WHEN** a page has a number with `min` 5 and `max` 1, a multi with `min` 3 over 2 options, a number default 2.5 on step 1 from `min` 0, a slider without `max`, a toggle default inside a folded group, or a date bound `2026-02-31`
- **THEN** each publish fails with `InvalidData` naming the offending field's path

#### Scenario: Steps and numbers compare as floats (`step_check_uses_float_tolerance`)
- **WHEN** a number has `min` 0.1, `step` 0.1 and `default` 0.3, and another has `min` 0, `max` 10.0 and `default` 10
- **THEN** both publish

### Requirement: Show-If at Publish
A block's `showIf` SHALL be one of `{input, equals}`, `{input, in}`, `{input, includes}` or `{input, answered}` on an input that comes earlier in reading order (a depth-first walk). The form SHALL fit the input: `equals` and `in` on `choice` (option ids), `number` (numbers), `date` (dates) and `toggle` (booleans); `includes` on `multi` (an option id); `answered` on every input. Anything else SHALL fail with `InvalidData` at `blocks[i].showIf` or a field inside it.

#### Scenario: Unknown or later input (`rejects_show_if_on_later_or_unknown_input`)
- **WHEN** a block's `showIf` names an input that comes after it, the block itself, or no input
- **THEN** the publish fails with `InvalidData{path:"blocks[<i>].showIf.input"}`

#### Scenario: Form that does not fit (`rejects_show_if_form_that_does_not_fit_input`)
- **WHEN** a `showIf` uses `equals` on a `multi`, `includes` on a `choice`, `equals` with an option id the choice lacks, `in` with a string on a number input, or `answered` with a string, or a test written as `null` (alone or beside another test)
- **THEN** each publish fails with `InvalidData` naming the path inside `showIf` (`showIf.equals` for an `equals` of `null`)

### Requirement: Block Page State
A blocks page's state SHALL take the question-page shape (`status`, `result`, `closed`, `updated`), and a new version SHALL clear `status`, `result` and `closed` in the same transaction, as for options pages.

#### Scenario: Question state (`block_page_takes_question_state_and_republish_clears_it`)
- **WHEN** a blocks page's state is patched with `result` and `closed: true`, and then with `steps`, and the page is published again
- **THEN** the first patch succeeds, the second fails with `InvalidData{path:"steps"}`, and the new version's state has no `status`, `result` or `closed`

## MODIFIED Requirements

### Requirement: Page Identity and Types
A page SHALL have an id matching `[a-z0-9-]{1,64}`, a type (options, decisions, plan, draft, checks, work, report or blocks), a title of at most 200 characters, an owning session and a current version number. The service SHALL own the type, title and version; they are not part of the published data.

#### Scenario: Title over 200 characters (`rejects_title_over_200_chars`)
- **WHEN** an agent publishes a page whose title is longer than 200 characters
- **THEN** the publish is refused and nothing is written

#### Scenario: Unknown page type is refused at the CLI (`invalid_type_exits_2_with_choices`)
- **WHEN** an agent runs `agent-office publish` with a type that is not one of the eight
- **THEN** the command exits 2 and lists the valid choices, `blocks` among them
