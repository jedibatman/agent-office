## MODIFIED Requirements

### Requirement: Skill Has a Block Page Example
The skill's `examples/` SHALL hold `blocks.data.json`, using content, a `code` and a `diff` block, every input type, a group and a `showIf`, and the service SHALL accept it as the `--data` of a `blocks` page.

#### Scenario: Example publishes (`plugin_skill_block_example_publishes`)
- **WHEN** a test publishes `examples/blocks.data.json` with `--type blocks` to a service on a temporary home
- **THEN** it exits 0 at version 1

## ADDED Requirements

### Requirement: Skill Covers Code and Diffs
The skill's Block Pages table SHALL list `code` and `diff` with their fields, and the skill SHALL have a Code and Diffs section telling agents to show code the owner should read in a `code` block or a fenced block with its language, and changes as a `diff` block or a ` ```diff ` fence holding `git diff` output as is, rather than describing them in prose; naming the starting languages; and giving the 256 KiB and 5,000-line limits and that past 64 KiB or 2,000 lines code shows uncoloured.

#### Scenario: Skill teaches code and diffs (`skill_covers_code_and_diffs`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the Block Pages table has `code` and `diff` rows, and it has a "Code and Diffs" heading, a `code` block example with `language` and `source`, a ` ```diff ` example, the words `git diff`, `256 KiB` and `5,000 lines`, and each starting language's name
