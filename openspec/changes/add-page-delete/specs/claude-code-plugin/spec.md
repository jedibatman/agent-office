# Spec Delta: Claude Code Plugin

## ADDED Requirements

### Requirement: Skill Covers Removing Pages
The skill SHALL tell the agent to delete each page it published once it has acted on it and closed it with a result, using `agent-office delete <id>`; when the delete says answers are pending, to run `agent-office take`, act on each answer (replying on the page if it asks for one) and only then delete; to pass `--force` only for a work page its own task made; and that the owner can delete any page from the browser.

#### Scenario: Skill states the delete rules (`skill_covers_removing_pages`)
- **WHEN** the skill text is read
- **THEN** it contains `agent-office delete`, `answers_pending`, `act on each answer`, `--force` and says the owner can delete pages from the browser
