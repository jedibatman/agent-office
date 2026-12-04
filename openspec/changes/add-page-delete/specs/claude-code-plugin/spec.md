# Spec Delta: Claude Code Plugin

## ADDED Requirements

### Requirement: Skill Covers Removing Pages
The skill SHALL tell the agent to delete each page it published once it has acted on it and closed it with a result, using `agent-office delete <id>`, as cleanup that needs no answer; when the delete says answers are pending, to run `agent-office take`, act on each answer (replying on the page if it asks for one) and only then delete; and to pass `--force` only for a work page its own task made.

#### Scenario: Skill states the delete rules (`skill_covers_removing_pages`)
- **WHEN** the skill text is read
- **THEN** it contains `agent-office delete`, `answers_pending`, `act on each answer`, `--force` and `cleanup, not a consequential delete`

### Requirement: Skill Covers Deliveries and Owner Deletes
The skill SHALL say that a `claimed` count in `answers_pending` means the hooks are delivering those answers, so the agent acts on them and deletes again; and that the owner can delete any page from the browser, so a page that answers `not_found` is not published again unless the owner asks.

#### Scenario: Skill states the delivery and owner rules (`skill_covers_removing_pages`)
- **WHEN** the skill text is read
- **THEN** it contains `claimed` and `not_found`, and says the owner can delete pages from the browser
