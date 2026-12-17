## MODIFIED Requirements

### Requirement: Content Blocks
Content blocks SHALL be `text` (`body`, light Markdown), `callout` (`tone` `info`, `warning` or `risk`; `body`), `table` (`columns`, `rows`, `caption?`; each row as long as `columns`, cells strings, numbers or `null`), `code` (`language`, `source`, `title?`), `diff` (`patch`, `title?`) and `group` (`title`, `blocks` 1 or more, `folded` default false).

#### Scenario: Bad content blocks (`rejects_bad_content_blocks`)
- **WHEN** a callout has tone `danger`, a table row is shorter than its columns, or a group holds no blocks
- **THEN** each publish fails with `InvalidData` naming the offending path

## ADDED Requirements

### Requirement: Code and Diff Block Fields
A `code` block's `language` SHALL be 1–40 code points holding more than white space, and any value SHALL be accepted: a language the UI doesn't know is drawn uncoloured. A `code` block's `source` and a `diff` block's `patch` SHALL hold more than white space. A `title` SHALL be 1–200 code points holding more than white space. The service SHALL NOT parse a patch. Failures SHALL be `InvalidData` naming the field's path.

#### Scenario: Fields checked (`rejects_bad_code_and_diff_blocks`)
- **WHEN** a code block has no `language`, a `language` of 41 code points, a blank `source` or an unknown field `lines`, or a diff block has a blank `patch`, a blank `title` or a `language`
- **THEN** each publish fails with `InvalidData` at that field's path, such as `blocks[0].source`, and nothing is written

#### Scenario: Any language, any patch text (`code_and_diff_blocks_take_any_language_and_patch_text`)
- **WHEN** a code block has `language` `"cobol-85"` and a diff block's `patch` is text that is not a unified diff
- **THEN** the publish succeeds and the data reads back exactly as published

### Requirement: Code and Diff Block Limits
A `code` block's `source` and a `diff` block's `patch` SHALL each be at most 256 KiB (262,144 bytes as UTF-8) and at most 5,000 lines, counting a line per line break plus one, and not counting a break that ends the text. Over a limit SHALL fail with `InvalidData` naming the field. The page's byte, depth and node limits and the block count still apply.

#### Scenario: Over a limit (`rejects_code_and_diff_blocks_over_limits`)
- **WHEN** a code block's `source` is 262,145 bytes, or has 5,001 lines, or a diff block's `patch` has 5,001 lines
- **THEN** each publish fails with `InvalidData` at `blocks[0].source` or `blocks[0].patch`, and nothing is written

#### Scenario: At the limits (`code_block_at_its_limits_publishes`)
- **WHEN** a code block's `source` has exactly 5,000 lines ending in a line break, and another's is 262,144 bytes of multi-byte characters on one line
- **THEN** both publish
