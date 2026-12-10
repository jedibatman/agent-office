## ADDED Requirements

### Requirement: Delivery Shows a Reply-Back's Thread
A reply-back message SHALL be delivered by the hooks like any answer, its JSON line as `take` prints it with `data` holding `text` and `thread`, within the 9,000-unit budget. The delivery text's first line, its other lines and its limits SHALL NOT change.

#### Scenario: Hook delivers the thread (`post_tool_use_delivers_reply_back_with_its_thread`)
- **WHEN** a reply-back is held and `hook post-tool-use` runs
- **THEN** `additionalContext` holds the first line and the reply-back's JSON line with its `data.thread`, the text is within 9,000 UTF-16 units, and the reply-back is Taken

### Requirement: Skill Covers Message Replies
The skill SHALL say: answer a person's message, or a report comment, in its thread with `agent-office reply <page> --to <answer-id> --text <file|->`, not in `status`, `result` or chat; `status` is for showing you are working; a message whose `data` has `thread` is a reply-back, and replying to its id stays in that thread; Submits get `result`, not a reply; `agent-office answer --kind message` is not a reply; `agent-office thread` reads a thread back.

#### Scenario: Skill text (`skill_covers_message_replies`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `agent-office reply`, `--to`, `"thread"`, `in its thread`, `not a reply`, `{"id", "thread"}` and `agent-office thread`, and How Answers Reach You gives the message `data` as `{"text", "thread"?}`
