## ADDED Requirements

### Requirement: Skill Says When to Rewrite a Page
The skill SHALL say: rewrite a page only when a Submit on it would no longer be any use; then reply in the thread, set `rewriting: true` with a one-line `status` saying why, rewrite in the same turn, take until none are held, and publish the same id, which clears it; for any other feedback, reply and keep the change for the next round; a Submit that asks for a redraft counts; never say so in `status` alone; and set `rewriting` to `null`, with the reason in the thread, if the rewrite is dropped.

#### Scenario: When and how (`skill_says_when_to_rewrite_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `"rewriting": true`, `would no longer be any use`, `in the same turn`, `until none are held`, `status` alone and `"rewriting": null`, and Update Live State lists `rewriting`

## MODIFIED Requirements

### Requirement: Skill Covers Comments and Asks
The skill SHALL say: any page can be commented on, and the anchor's `item` and `part` say what the comment is on; answer one with `ask` in its thread and change nothing because of it, in a reopened run too; read a plain one as "Skill Tells a Question From Feedback" says; neither is a yes to an outward write or anything else consequential; one on an older version is not stale; reply rather than publish per comment while the page awaits an answer, unless it needs a rewrite.

#### Scenario: Comment rules (`skill_covers_comments_and_asks`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `"ask"`, `change nothing`, `"item"`, `"part"`, `not stale` and `rather than publishing`, each item kind of the anchor table, and each rule in its own section
