## ADDED Requirements

### Requirement: Skill Covers Mock-Ups
The skill SHALL have a Mock-Ups section telling agents that, for a UI or UX choice, they render a mock-up of each option, add each file with `agent-office asset add`, and attach the returned id to that option's (or ask's) `images` with `alt` text saying what it shows, using labelled frames (such as Before and After) for a change or a state; that they never paste mock-ups into chat in place of the page; and that an `image` block shows an image on a block page.

#### Scenario: Skill teaches mock-ups (`skill_covers_mockups`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it has a "Mock-Ups" heading whose section holds `agent-office asset add`, `images`, `alt`, `label`, the words "never paste" and "chat", an example option with one `images` frame, and the rule that a publish refused for an unknown `asset` after a page delete means adding the file again

### Requirement: Skill Gives the Mock-Up Limits
The Mock-Ups section SHALL give the limits (PNG, JPEG or WebP; up to 4 frames; 2 MiB and 4,096 px a side; 16 MiB per page across its kept versions) that an unused upload goes after 24 hours, and that a publish refused for an unknown `asset` means adding the file again and publishing again. The type table's options and decisions rows and the Block Pages table SHALL name `images` and the `image` block.

#### Scenario: Skill gives the limits (`skill_gives_mockup_limits`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the Mock-Ups section holds `PNG`, `JPEG`, `WebP`, `2 MiB`, `4,096`, `16 MiB` and `24 hours`, the options and decisions rows of the type table name `images`, the Block Pages table has an `image` row, and the section says to add the file again when a publish is refused for an unknown `asset`
