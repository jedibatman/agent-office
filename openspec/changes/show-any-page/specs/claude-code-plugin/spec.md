## ADDED Requirements

### Requirement: Skill Covers Picking Up a Page
The skill SHALL say how to carry on a page another session left: run `agent-office show` first, read `status` and `result` for what was already done and check it outside agent-office, and publish the same id to take the page over, which asks the owner afresh. It SHALL say that an answer read with `show` isn't marked taken and is never a go-ahead for an outward write, and never to run `take` with another session's id.

#### Scenario: The skill's section (`skill_covers_picking_up_a_page`)
- **WHEN** a test reads the section "Pick Up Another Session's Page"
- **THEN** it holds `agent-office show`, `last_submit`, `status`, `result`, "never a go-ahead for an outward write", "asks afresh" and "Never run `take` with that session's id"
