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
When `<home>/claude-plugin/plugin/skills/agent-office/SKILL.md` carries a version of 8 hex digits, a hook that delivers answers SHALL include one line, the skill line, naming that version, right after the text's first line. With no such file, or no such version in it, the hook SHALL leave the line out and work as usual.

#### Scenario: With a delivery (`delivery_names_the_installed_skill`)
- **WHEN** a skill with a version is installed, an answer is held, and each of `hook post-tool-use`, `hook user-prompt-submit` and `hook stop` delivers
- **THEN** the text's second line is the skill line, naming that version, and the answers follow

#### Scenario: Within the limit (`skill_line_counts_toward_the_limit`)
- **WHEN** a skill with a version is installed and more is held than fits
- **THEN** the text, skill line included, is at most 9,000 UTF-16 units, and the answers left out are Held

#### Scenario: No version to name (`hooks_leave_out_an_unknown_skill_version`)
- **WHEN** no skill is installed, or the installed one says `unstamped` or holds no version line
- **THEN** a delivery has no skill line

### Requirement: Skill Line Stands Alone
The skill line SHALL tell the agent, if the latest agent-office skill text in the conversation gives another version or none, to load the skill again before going on and follow the new text; and to carry on if it can't, or if the version still differs. It SHALL hold nothing else from the installed file.

#### Scenario: The words (`skill_line_stands_alone`)
- **WHEN** the skill line for version `0123abcd` is made
- **THEN** it holds that version, `or none`, `load the agent-office skill again` and `carry on`

### Requirement: SessionStart Names the Installed Skill
For a session that owns pages or has answers held, `hook session-start` SHALL return the skill line when there is one: after the wait advice, or alone while a run is open or nobody attends.

#### Scenario: At a start (`session_start_names_the_installed_skill`)
- **WHEN** a skill with a version is installed and a session that owns pages starts: attended, with an open run, and with nobody attending
- **THEN** the first gets the wait advice and the skill line, and the other two only the skill line; a session that owns nothing gets nothing

### Requirement: Skill Never Closes a Page to Hold It Back
The skill SHALL say that Closed means the agent is done with a page, that a page which will ask again is marked as being rewritten instead, and that feedback which leaves the page good to answer gets a reply and waits for the next round.

#### Scenario: Stated (`skill_says_when_to_rewrite_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `Never close a page to hold it back` and `waits for the next round`

### Requirement: Skill Lets a Rewrite Wait on a Background Task
The skill SHALL say that a turn may end with a page still being rewritten only while a background task the agent started for it is running and will wake the agent, with `status` saying what it waits on and the agent's `wait` running; and never in a reopened run or a session nobody attends.

#### Scenario: Stated where each is read (`skill_leaves_no_page_locked`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section and the reconnect paragraph each hold `background task`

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
The skill SHALL say: mark a page as being rewritten when the agent wouldn't act on a Submit as the page stands: the owner's words undo what it asks, a Submit asked for a redraft, or the next version is being made or is out for review. Then reply in the thread, set `rewriting: true` with a one-line `status` saying why, never `status` alone, finish the version, take until none are held, and publish the same id. If it is dropped, set `rewriting` to `null` and say why in the thread.

#### Scenario: When and how (`skill_says_when_to_rewrite_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `"rewriting": true`, `would you act on it`, `out for review`, `in the same turn`, `until none are held`, `status` alone and `"rewriting": null`, and Update Live State lists `rewriting`

### Requirement: Skill Leaves No Page Locked
The skill SHALL say: a Submit taken while rewriting is input to the new version and not a yes; never end a turn with a page still being rewritten, save for a background task (see Skill Lets a Rewrite Wait on a Background Task); one found so from an earlier turn is finished or dropped before the turn ends, in a reopened run too; and after a reconnect message alone, one left by an earlier turn is dropped, with a `status` saying the rewrite stopped and that a message will start it again.

#### Scenario: Stated where each is read (`skill_leaves_no_page_locked`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `not a yes`, `carry out nothing from it` and `Never end a turn`, When You Are Reopened holds `finish the rewrite`, and the reconnect paragraph holds `"rewriting": null`
