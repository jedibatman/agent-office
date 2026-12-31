## MODIFIED Requirements

### Requirement: Skill Says When to Use a Page
The skill SHALL say: use an agent-office page, not It, when the owner must compare, review or decide more than one thing or read something long; stay in chat for a single yes or no, unless the owner's instructions say to use a page; ask in chat when the state `agent-office service status` prints doesn't start with `running`, or a command exits 4 before the question is on a page; and never re-ask a question already on an open page.

#### Scenario: When to use a page (`skill_says_when_to_use_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `Stay in chat`, `news that needs no answer, unless the owner's instructions say to use a page`, `not It`, `agent-office service status`, `` starts with `running` `` and `never re-ask`, and its description contains `stay in chat unless the owner's instructions say to use a page`
