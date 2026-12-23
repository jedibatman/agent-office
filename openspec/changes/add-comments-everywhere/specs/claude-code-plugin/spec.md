## ADDED Requirements

### Requirement: Skill Covers Comments and Asks
The skill SHALL say: any page can be commented on, and the anchor's `item` and `part` say what the comment is on; answer one with `ask` in its thread and change nothing because of it; act on a plain one within the work and say so in its thread; neither is a yes to an outward write; one on an older version is not stale; read comments delivered with a Submit before acting on it; reply rather than publish per comment while the page awaits an answer; take until none are held.

#### Scenario: Comment rules (`skill_covers_comments_and_asks`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `"ask"`, `change nothing`, `"item"`, `"part"`, `not stale`, `before acting on the Submit`, `rather than publishing` and `until none are held`, and each item kind of the anchor table

## MODIFIED Requirements

### Requirement: Skill States the Answer Rules
The skill SHALL state: act on a Submit only when its version is the page's current version (a message or comment is never stale), once per answer id; for anything consequential, act only on person-made answers (`by_person: true`); never put secrets or local paths on a page; patch only your own Work row; keep `agent-office wait` running in the background while you own pages (not in a reopened run or a session nobody attends); when it exits, run `agent-office take`, act, and start the wait again.

#### Scenario: Skill states each rule (`skill_states_required_rules`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `current version`, `once per answer id`, `by_person`, `secrets`, `local paths`, `your own Work row`, `agent-office wait`, `run_in_background` and `agent-office take`

### Requirement: Skill Covers Message Replies
The skill SHALL say: answer a person's message or comment, on any page type, in its thread with `agent-office reply <page> --to <answer-id> --text <file|->`, not in `status`, `result` or chat; `status` is for showing you are working; a message whose `data` has `thread` is a reply-back, and replying to its id stays in that thread; Submits get `result`, not a reply; `agent-office answer --kind message` is not a reply; `agent-office thread` reads a thread back.

#### Scenario: Skill text (`skill_covers_message_replies`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `agent-office reply`, `--to`, `"thread"`, `in its thread`, `not a reply`, `{"id", "thread"}` and `agent-office thread`, and How Answers Reach You gives the message `data` as `{"text", "thread"?}`
