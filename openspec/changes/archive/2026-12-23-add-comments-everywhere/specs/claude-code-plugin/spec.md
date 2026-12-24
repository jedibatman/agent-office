## ADDED Requirements

### Requirement: Skill Covers Comments and Asks
The skill SHALL say: any page can be commented on, and the anchor's `item` and `part` say what the comment is on; answer one with `ask` in its thread and change nothing because of it, in a reopened run too; act on a plain one within the work and nothing beyond it, and say so in its thread; neither is a yes to an outward write or anything else consequential; one on an older version is not stale; reply rather than publish per comment while the page awaits an answer.

#### Scenario: Comment rules (`skill_covers_comments_and_asks`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `"ask"`, `change nothing`, `"item"`, `"part"`, `not stale` and `rather than publishing`, each item kind of the anchor table, and each rule in its own section

### Requirement: Skill Covers Comments Around a Submit
The skill SHALL say: take until none are held, and read the comments before acting on the Submit; where one contradicts it, hold back that part, say so in its thread, do the rest and ask about that part in the next round, while an Ask holds nothing back; messages and comments never close a question page; and keep a page where you replied in a thread since the owner last wrote to you, whatever else says to delete it, since that deletes the reply.

#### Scenario: Around a Submit (`skill_covers_comments_around_a_submit`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** Answer Rules contains `until none are held`, `before acting on the Submit`, `hold back that part`, `in the next round`, `An Ask holds nothing back` and `never close a question page`, and Remove Pages When Done contains `where you replied in a thread since the owner last wrote to you`, `deleting it deletes your reply` and `Once they write again, delete it if it's done`

## MODIFIED Requirements

### Requirement: Skill States the Answer Rules
The skill SHALL state: act on a Submit only when its version is the page's current one (a message or comment is never stale), once per answer id; for anything consequential, act only on a Submit with `by_person: true`, never a message or comment; never put secrets or local paths on a page; patch only your own Work row; keep `agent-office wait` running in the background while you own pages (not in a reopened or unattended session); when it exits, run `agent-office take`, act, and start it again.

#### Scenario: Skill states each rule (`skill_states_required_rules`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `current version`, `once per answer id`, `by_person`, `secrets`, `local paths`, `your own Work row`, `agent-office wait`, `run_in_background` and `agent-office take`

### Requirement: Skill Covers Message Replies
The skill SHALL say: answer a person's message or comment, on any page type, in its thread with `agent-office reply <page> --to <answer-id> --text <file|->`, not in `status`, `result` or chat; `status` is for showing you are working; a message whose `data` has `thread` is a reply-back, and replying to its id stays in that thread; Submits get `result`, not a reply; `agent-office answer --kind message` is not a reply; `agent-office thread` reads a thread back.

#### Scenario: Skill text (`skill_covers_message_replies`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `agent-office reply`, `--to`, `"thread"`, `in its thread`, `not a reply`, `{"id", "thread"}` and `agent-office thread`, and How Answers Reach You gives the message `data` as `{"text", "thread"?}`
