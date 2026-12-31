## ADDED Requirements

### Requirement: Skill Covers Rendered Diffs
The skill's Code and Diffs section SHALL say that the owner can switch a Markdown file in a diff to Rendered, that it shows only the lines in the patch, and that agents should therefore make a Markdown file's diff with the whole file as context, within the size limits.

#### Scenario: Skill teaches it (`skill_covers_rendered_diffs`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** its Code and Diffs section holds the words `Rendered` and `git diff -U99999`
