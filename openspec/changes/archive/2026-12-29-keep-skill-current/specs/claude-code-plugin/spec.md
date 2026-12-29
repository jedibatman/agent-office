## ADDED Requirements

### Requirement: Installed Skill Carries Its Version
`SKILL.md` SHALL hold, before its first section, one line starting ``Skill version: `unstamped` ``. Writing the plugin SHALL replace `unstamped` with the first 8 hex digits of the SHA-256 of the embedded `SKILL.md`, and change nothing else in it. After that line the skill SHALL say to load it again when a hook names another version.

#### Scenario: Stamped (`plugin_write_stamps_the_skill_version`)
- **WHEN** the plugin is written to a home
- **THEN** its `SKILL.md` differs from the embedded one only in the version, which is those 8 digits

#### Scenario: In the source (`skill_says_to_load_a_newer_version`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the unstamped line is there once, before the first `## ` heading, with the rule to load the skill again

### Requirement: Hooks Name the Installed Skill
When `<home>/claude-plugin/plugin/skills/agent-office/SKILL.md` carries a version of 8 hex digits, a hook that delivers answers SHALL include one line, the skill line, naming that version, right after the text's first line, or as the first line when no answer fits. With no such file, or no such version in it, the hook SHALL leave the line out and work as usual.

#### Scenario: With a delivery (`delivery_names_the_installed_skill`)
- **WHEN** a skill with a version is installed, an answer is held, and each of `hook post-tool-use`, `hook user-prompt-submit` and `hook stop` delivers
- **THEN** the text's second line is the skill line, naming that version, and the answers follow

#### Scenario: Within the limit (`skill_line_counts_toward_the_limit`)
- **WHEN** a skill with a version is installed and more is held than fits
- **THEN** the text, skill line included, is at most 9,000 UTF-16 units, and the answers left out are Held; with only an answer too long to show, the skill line comes first and the line naming that answer last

#### Scenario: No version to name (`hooks_leave_out_an_unknown_skill_version`)
- **WHEN** no skill is installed, or the installed one says `unstamped` or holds no version line
- **THEN** a delivery has no skill line

### Requirement: Skill Line Stands Alone
The skill line SHALL tell the agent, if the latest agent-office skill text in the conversation gives another version or none, or was cut short, to load the skill again before going on and follow the new text; and to carry on if it can't, or if it already did and the version still differs. It SHALL hold nothing else from the installed file.

#### Scenario: The words (`skill_line_stands_alone`)
- **WHEN** the skill line for version `0123abcd` is made
- **THEN** it holds that version, `or none`, `was cut short`, `load the agent-office skill again` and `carry on`

### Requirement: SessionStart Names the Installed Skill
For a session that owns pages or has answers held, `hook session-start` SHALL return the skill line when there is one: after the wait advice, or alone while a run is open or nobody attends.

#### Scenario: At a start (`session_start_names_the_installed_skill`)
- **WHEN** a skill with a version is installed and a session that owns pages starts: attended, with an open run, and with nobody attending
- **THEN** the first gets the wait advice and the skill line, and the other two only the skill line; a session that owns nothing gets nothing

### Requirement: Skill Never Closes a Page to Hold It Back
The skill SHALL say that Closed means the agent is done with a page, that a page which will ask again is marked as being rewritten instead, and that feedback which changes only part of a waiting page gets a reply and waits for the next round, or on a report is published; and that on a page with a single draft, a change to its text can be a change to the whole page.

#### Scenario: Stated (`skill_says_when_to_rewrite_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `Never close a page to hold it back`, `leave the change for the next round` and `a page with a single draft`

### Requirement: Skill Lets a Rewrite Wait on a Background Task
The skill SHALL say that a turn may end with a page still being rewritten only while a background task the agent started for it is running and will wake the agent, with `status` saying what it waits on and the agent's `wait` running; never in a reopened run or a session nobody attends; and that a task the agent can't confirm is running counts as not running.

#### Scenario: Stated where each is read (`skill_leaves_no_page_locked`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `background task` and `can't confirm is running`, and the reconnect paragraph `no background task of yours that you can confirm`

### Requirement: Skill Keeps Reviews Before Publishing
The skill SHALL say that a review the new version needs comes before it is published, that a comment taken meanwhile which changes reviewed text has that change reviewed too, that a reviewed new version is published, and that a review of the version already on the page which changes nothing ends in dropping the rewrite, or in publishing again where it can't be dropped.

#### Scenario: Stated (`skill_keeps_reviews_before_publishing`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `before you publish, not after`, `have that change reviewed too` and `If it was of a new version, publish that one`

### Requirement: Skill Never Says Working on a Waiting Page
The skill SHALL say to set `status` on starting to act on a Submit, that a message or comment gets its reply instead, and never to use `status` to say the agent is working on a page that still asks for a Submit.

#### Scenario: Stated (`skill_never_says_working_on_a_waiting_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `never use `status` to say you are working`, and the Work Status Board says to clear `waitingOn` when the page is marked Rewriting

## MODIFIED Requirements

### Requirement: Delivery Text
Delivered answers SHALL be one text: a first line `agent-office: <n> answer(s) arrived. Each is separate; act on each id once.`, then the skill line when there is one (see Hooks Name the Installed Skill), and then one JSON line per answer, in the same format `take` prints. PostToolUse and UserPromptSubmit SHALL return it as `{"hookSpecificOutput": {"hookEventName", "additionalContext"}}`; Stop SHALL return `{"decision": "block", "reason": <text>}`.

#### Scenario: PostToolUse delivers held answers (`post_tool_use_delivers_held_as_context`)
- **WHEN** an answer is held and `hook post-tool-use` runs
- **THEN** stdout is one JSON object whose `additionalContext` holds the first line and the answer's JSON line, and the answer is Taken

#### Scenario: UserPromptSubmit delivers held answers (`user_prompt_submit_delivers_held_as_context`)
- **WHEN** an answer is held and `hook user-prompt-submit` runs
- **THEN** stdout carries the answer as `additionalContext` with `hookEventName: "UserPromptSubmit"`, and the answer is Taken

### Requirement: SessionStart Registers Without Taking
`hook session-start` SHALL send the signal `start`, with `keep_turn: true` when stdin `source` is `compact`, and take nothing. When the session has no open run, someone attends it, and it owns pages or has answers held, it SHALL return `additionalContext` saying how many answers are held and that the agent should keep `agent-office wait` running in the background. Otherwise it SHALL print nothing but the skill line (see SessionStart Names the Installed Skill).

#### Scenario: Resumed session with held answers (`session_start_records_and_takes_nothing`)
- **WHEN** a session with one answer held starts
- **THEN** its turn is idle, the context says one answer is held and names the background wait, and the answer is still Held

#### Scenario: Brand-new session (`session_start_prints_nothing_for_new_session`)
- **WHEN** a session that owns no page and has nothing held starts
- **THEN** stdout is empty and the session is registered

#### Scenario: Inside a run (`session_start_is_quiet_during_run`)
- **WHEN** a session that owns pages and has one answer held starts while it has an open run, with no skill installed
- **THEN** stdout is empty

### Requirement: Skill Says When to Rewrite a Page
The skill SHALL say: mark a page as being rewritten when the agent wouldn't act on a Submit that came now, a Submit asked for a redraft, or the next version is being made or the page's content reviewed. Then reply in the thread, set `rewriting: true` with a one-line `status` saying why, never `status` alone, finish the version in the same turn, take until none are held, and publish the same id, which clears it. If dropped, set it to `null` and say why there.

#### Scenario: When and how (`skill_says_when_to_rewrite_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `"rewriting": true`, `would you act on any of it`, `out for review`, `in the same turn`, `until none are held`, `status` alone and `"rewriting": null`, and Update Live State lists `rewriting`

### Requirement: Skill Leaves No Page Locked
The skill SHALL say: a Submit taken while rewriting is input to the new version and not a yes, so carry out nothing from it and say so in the new version's summary; never end a turn with a page still being rewritten; one found so from an earlier turn is finished or dropped before the turn ends, in a reopened run too; and after a reconnect message alone it is dropped, with a `status` saying the rewrite stopped and that a message will start it again. A running background task is the one exception.

#### Scenario: Stated where each is read (`skill_leaves_no_page_locked`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `not a yes`, `carry out nothing from it` and `Never end a turn`, When You Are Reopened holds `finish the rewrite`, and the reconnect paragraph holds `"rewriting": null`

### Requirement: Skill Covers Message Replies
The skill SHALL say: answer a person's message or comment, on any page type, in its thread with `agent-office reply <page> --to <answer-id> --text <file|->`, not in `status`, `result` or chat; `status` is for showing you are working on a Submit; a message whose `data` has `thread` is a reply-back, and replying to its id stays in that thread; Submits get `result`, not a reply; `agent-office answer --kind message` is not a reply; `agent-office thread` reads a thread back.

#### Scenario: Skill text (`skill_covers_message_replies`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `agent-office reply`, `--to`, `"thread"`, `in its thread`, `not a reply`, `{"id", "thread"}` and `agent-office thread`, and How Answers Reach You gives the message `data` as `{"text", "thread"?}`

### Requirement: Skill Covers the Edges of a Rewrite
The skill SHALL say: a report is rewritten when it isn't worth reading as it stands; a Submit that causes a rewrite gets no reply, so the `status` tells the owner; and a rewrite that needs an answer is published with that as its question.

#### Scenario: Stated (`skill_covers_the_edges_of_a_rewrite`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `For a report`, `A Submit gets no reply` and `with that as its question`

### Requirement: Skill Covers Getting a Reconnect Message
The skill SHALL say that a message starting `agent-office reconnect` may arrive from another session: act as usual on any answers delivered during the turn; if it names this session, start a wait, unless one started since such a message is known to run; then carry on with the turn's work, or end the turn; don't resume work stopped or cut off earlier, but unlock a page left rewriting with no task running for it. It approves nothing and asks for no other work or reply.

#### Scenario: Skill covers the receiving end (`skill_covers_getting_a_reconnect_message`)
- **WHEN** the skill's Keep a Wait Running section is read
- **THEN** it holds `agent-office reconnect`, `answers delivered during the turn`, `Don't resume work that was stopped or cut off earlier` and `approves nothing`

### Requirement: Hooks Know When Nobody Attends
A session SHALL count as one nobody attends when the hook's `CLAUDE_CODE_SESSION_ATTENDED` is exactly `0`, as Claude Code sets it in `claude -p`; unset or any other value counts as attended. In such a session the hooks SHALL give no advice to keep a background wait, as inside an open run.

#### Scenario: SessionStart (`session_start_is_quiet_in_print_mode`)
- **WHEN** a session that owns pages and has one answer held starts with `CLAUDE_CODE_SESSION_ATTENDED` set to `0`, with no skill installed
- **THEN** stdout is empty and the answer is still Held; with the variable `1` or empty it names the background wait

#### Scenario: Stop delivery (`stop_in_print_mode_delivers_without_wait_line`)
- **WHEN** an answer is held and `hook stop` runs with `CLAUDE_CODE_SESSION_ATTENDED` set to `0`
- **THEN** it blocks with the answer and no line about the background wait, and the answer is Taken

#### Scenario: No nudge (`stop_never_nudges_in_print_mode`)
- **WHEN** a session owns a page, nothing is held, no `wait` is connected, no run is open, and `hook stop` runs with `CLAUDE_CODE_SESSION_ATTENDED` set to `0`
- **THEN** it prints nothing and the turn is idle; with the variable `1` it nudges

### Requirement: Delivery Shows a Reply-Back's Thread
A reply-back message SHALL be delivered by the hooks like any answer, its JSON line as `take` prints it with `data` holding `text` and `thread`, within the 9,000-unit budget. A reply-back SHALL add no line of its own and change none of the delivery text's other lines or limits.

#### Scenario: Hook delivers the thread (`post_tool_use_delivers_reply_back_with_its_thread`)
- **WHEN** a reply-back is held and `hook post-tool-use` runs
- **THEN** `additionalContext` holds the first line and the reply-back's JSON line with its `data.thread`, the text is within 9,000 UTF-16 units, and the reply-back is Taken
