## ADDED Requirements

### Requirement: Skill Covers the Cover Frame
The Mock-Ups section SHALL tell agents to list frames in the order they happened and to mark the one the card should show with `cover`, on one frame at most and never in an `image` block; that the full-size view opens on the first frame; and that a new order or cover alone clears no unsent pick.

#### Scenario: Skill teaches the cover (`skill_covers_the_cover_frame`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the Mock-Ups example has an option whose frames are Before and After, in that order, with `cover` on After alone; the section says where `cover` goes and that the view opens on the first frame; and nowhere does it tell agents to list After first
