## ADDED Requirements

### Requirement: Skill Covers Block Pages
The skill SHALL have a Block Pages section: when to use a block page rather than a fixed type, the catalogue with each block's fields, the answer (`values`, `other`, `note`; blank is absent), the show-if forms, defaults versus recommendations (consequential picks are a `choice` with `recommended`, never a default), the limits, and that an input which authorises an outward write says so in its label. The type table SHALL have a `blocks` row, and How Answers Reach You the blocks answer.

#### Scenario: Skill text (`skill_covers_block_pages`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it has the Block Pages heading, a `blocks` row in the type table, every block type name, the four show-if forms, the `values` answer, and the outward-write label rule

### Requirement: Skill Has a Block Page Example
The skill's `examples/` SHALL hold `blocks.data.json`, using content, every input type, a group and a `showIf`, and the service SHALL accept it as the `--data` of a `blocks` page.

#### Scenario: Example publishes (`plugin_skill_block_example_publishes`)
- **WHEN** a test publishes `examples/blocks.data.json` with `--type blocks` to a service on a temporary home
- **THEN** it exits 0 at version 1
