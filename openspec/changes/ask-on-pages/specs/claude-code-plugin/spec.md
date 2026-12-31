## ADDED Requirements

### Requirement: Questions Kept on Pages
While Keep Questions on Pages is on, `hook pre-tool-use` SHALL refuse a tool call that asks the owner a question outside agent-office: any `AskUserQuestion`, whatever its input, and an `mcp__ccd_turn__wrap_up` whose `tool_input` has an `ask` that isn't blank or an `actions` that isn't empty. A `wrap_up` with only a `recap`, `blocked` or not, isn't a question. For any other call it SHALL print nothing. A call from a subagent SHALL be judged the same way.

#### Scenario: Question card (`pre_tool_use_refuses_a_question_card`)
- **WHEN** the setting is on and `hook pre-tool-use` gets an `AskUserQuestion` call
- **THEN** it prints a `deny` with the reason, and exits 0

#### Scenario: End-of-turn box (`pre_tool_use_refuses_a_question_in_the_turn_box`)
- **WHEN** the setting is on and the hook gets a `wrap_up` with a recap and an `ask`, one with a recap and `actions`, one with only a recap, one with a recap and `blocked: true`, and one with a blank `ask` and empty `actions`
- **THEN** it refuses the first two and prints nothing for the others

#### Scenario: Off (`pre_tool_use_is_quiet_while_off`)
- **WHEN** the setting is off and the hook gets an `AskUserQuestion` call
- **THEN** stdout is empty

#### Scenario: Subagent (`pre_tool_use_refuses_a_subagents_question`)
- **WHEN** the setting is on and the hook gets an `AskUserQuestion` call with `agent_id` set
- **THEN** it refuses it, and the session's turn and last signal time are unchanged

### Requirement: How a Question Is Refused
A refusal SHALL be `hookSpecificOutput` with `hookEventName` `PreToolUse`, `permissionDecision` `deny` and the reason as `permissionDecisionReason`. The hook SHALL never print another decision, so Claude Code's own permission flow stands for every call it doesn't refuse.

#### Scenario: Shape (`pre_tool_use_only_ever_denies`)
- **WHEN** the hook refuses one call and lets another through
- **THEN** the first output has exactly those fields, and the second is empty, not an `allow`

### Requirement: Hooks Send Their Signal
Every hook but `pre-tool-use` SHALL send its lifecycle signal to `POST /signals` (`hook user-prompt-submit` sends `prompt`, `hook post-tool-use` sends `step`) with the hook process's `PATH` as `path`.

#### Scenario: One signal a step (`post_tool_use_sends_step_and_pre_tool_use_sends_none`)
- **WHEN** `hook pre-tool-use` and then `hook post-tool-use` run for one tool call
- **THEN** only the second changes the session's last signal time

### Requirement: A Refused Question Says Where to Go
The reason SHALL say that the owner keeps questions on agent-office pages; to publish the question as a page, a single yes or no included, and give its link; to call `wrap_up` again with the recap alone when that was the call; to ask in plain words in chat only if agent-office can't be reached or the owner asked to be asked there; and that a subagent hands the question back to the agent that started it.

#### Scenario: The reason (`refused_question_names_the_page_route`)
- **WHEN** a test reads the reason for each of the two tools
- **THEN** both name an agent-office page, the link, the two exceptions and the subagent's case, and only the one for `wrap_up` names the recap

### Requirement: Question Check Fails Open
`hook pre-tool-use` SHALL make one read, `GET /settings`, and print nothing when the service can't be reached, is too slow, doesn't know the route, or when its stdin names no tool or gives a `wrap_up` input that isn't an object. It SHALL print nothing when nobody attends the session. It SHALL send no lifecycle signal and take no answer.

#### Scenario: No service (`pre_tool_use_fails_open_when_service_down`)
- **WHEN** no service is listening and the hook gets an `AskUserQuestion` call
- **THEN** it exits 0 with empty stdout and one line on stderr

#### Scenario: An older service (`pre_tool_use_fails_open_without_the_route`)
- **WHEN** the service answers `GET /settings` with 404
- **THEN** stdout is empty

#### Scenario: A slow service (`pre_tool_use_gives_up_on_a_slow_service`)
- **WHEN** the store is held busy for 20 s and the hook gets an `AskUserQuestion` call
- **THEN** it exits 0 with empty stdout in under 4 s

#### Scenario: Odd input (`pre_tool_use_ignores_input_it_cannot_read`)
- **WHEN** the hook gets no `tool_name`, and a `wrap_up` whose `tool_input` is missing or a string
- **THEN** stdout is empty each time

#### Scenario: Nothing else happens (`pre_tool_use_records_and_takes_nothing`)
- **WHEN** an answer is held for the session and the hook refuses a question
- **THEN** the answer is still Held and the session's turn and last signal time are unchanged

#### Scenario: Nobody attends (`pre_tool_use_is_quiet_in_print_mode`)
- **WHEN** the setting is on and `CLAUDE_CODE_SESSION_ATTENDED` is `0`
- **THEN** stdout is empty

### Requirement: SessionStart Says Questions Go on Pages
While the setting is on, `hook session-start` SHALL add one line to its context for every attended session with no open run, whether or not it owns pages: the owner keeps questions on agent-office pages, a single yes or no included. While it is off, or can't be read, it SHALL add nothing. The setting SHALL be read last, within 1 s or the time left before the hook must write, whichever is less. A read that fails or runs out of time SHALL leave the other lines as they are.

#### Scenario: Any session (`session_start_says_questions_go_on_pages`)
- **WHEN** a session that owns nothing starts with the setting on, then one starts with it off
- **THEN** the first gets only that line and the second nothing

#### Scenario: The setting can't be read (`session_start_keeps_its_advice_without_the_setting`)
- **WHEN** a skill with a version is installed, a session that owns pages starts and `GET /settings` answers 404, or answers after 5 s
- **THEN** its context holds the wait advice and the skill line, and nothing about questions

#### Scenario: With other lines (`session_start_question_line_follows_the_others`)
- **WHEN** a session that owns pages starts with the setting on and a skill installed
- **THEN** its context holds the wait advice, the skill line and this line, and with an open run or nobody attending only the skill line

### Requirement: Skill Covers Keep Questions on Pages
The skill SHALL say that while Keep Questions on Pages is on, every question to the owner goes on a page, a single yes or no included, that a question tool refused by agent-office is to be asked on a page and not tried again, that it counts as the owner's instruction wherever the skill says to stay in chat, and that agents never change the setting.

#### Scenario: Skill text (`skill_covers_keep_questions_on_pages`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `Keep Questions on Pages`, `a single yes or no included` and `never change this setting`

## MODIFIED Requirements

### Requirement: Hook Command Never Fails a Turn
`agent-office hook <event>`, with `<event>` one of `session-start`, `user-prompt-submit`, `pre-tool-use`, `post-tool-use` and `stop`, SHALL read the hook's JSON from stdin and always exit 0. On any error (service down, bad stdin, bad session id, unknown or missing event) it SHALL write nothing to stdout and one line to stderr. The one exception is `session-start` failing to read Keep Questions on Pages: it SHALL still write its other lines, with the one line to stderr.

#### Scenario: Service down (`hook_fails_open_when_service_down`)
- **WHEN** a hook runs and no service is listening
- **THEN** it exits 0 with empty stdout

#### Scenario: Bad stdin (`hook_ignores_bad_stdin`)
- **WHEN** a hook gets stdin that isn't JSON
- **THEN** it exits 0 with empty stdout and sends nothing

#### Scenario: Unknown event (`hook_unknown_event_exits_0`)
- **WHEN** `agent-office hook` runs with an event name it doesn't know, or none
- **THEN** it exits 0 with empty stdout and one stderr line, and takes nothing

### Requirement: Hook Context Sources
The hook's session SHALL come from stdin `session_id`, else `CLAUDE_CODE_SESSION_ID`. Its folder SHALL be `CLAUDE_PROJECT_DIR` (the project root where the session started), else stdin `cwd`, else the current directory. Its records folder SHALL be Claude Code's config dir, found as the other commands find it.

#### Scenario: Session from stdin wins (`hook_prefers_stdin_session_id`)
- **WHEN** stdin `session_id` and `CLAUDE_CODE_SESSION_ID` differ
- **THEN** the hook records and delivers for the stdin `session_id`

#### Scenario: Project folder wins (`hook_records_project_dir_as_folder`)
- **WHEN** `CLAUDE_PROJECT_DIR` is set and stdin `cwd` is a subfolder of it
- **THEN** the session's recorded folder is `CLAUDE_PROJECT_DIR`

#### Scenario: PATH sent (`hook_sends_its_path`)
- **WHEN** a hook runs with `PATH` set to a test value
- **THEN** the session's stored `PATH` is that value

### Requirement: SessionStart Registers Without Taking
`hook session-start` SHALL send the signal `start`, with `keep_turn: true` when stdin `source` is `compact`, and take nothing. For an attended session with no open run that owns pages or has answers held, it SHALL return `additionalContext` with the held count and the advice to keep `agent-office wait` running in the background. Otherwise it SHALL print only the lines that SessionStart Names the Installed Skill and SessionStart Says Questions Go on Pages add.

#### Scenario: Resumed session with held answers (`session_start_records_and_takes_nothing`)
- **WHEN** a session with one answer held starts
- **THEN** its turn is idle, the context says one answer is held and names the background wait, and the answer is still Held

#### Scenario: Brand-new session (`session_start_prints_nothing_for_new_session`)
- **WHEN** a session that owns no page and has nothing held starts with Keep Questions on Pages off
- **THEN** stdout is empty and the session is registered

#### Scenario: Inside a run (`session_start_is_quiet_during_run`)
- **WHEN** a session that owns pages and has one answer held starts while it has an open run, with no skill installed
- **THEN** stdout is empty

### Requirement: Plugin Files
The repo SHALL hold a plugin in `plugin/`: `.claude-plugin/plugin.json` naming it `agent-office`, `skills/agent-office/SKILL.md`, and `hooks/hooks.json` with one command hook, `timeout` 10, for each hook event the CLI knows. `post-tool-use` SHALL match `*` and `pre-tool-use` `AskUserQuestion|mcp__ccd_turn__wrap_up`. `.claude-plugin/marketplace.json` at the repo root SHALL be named `agent-office` and list the plugin with source `./plugin`.

#### Scenario: Hooks name the CLI (`plugin_hooks_run_the_hook_command`)
- **WHEN** a test reads `plugin/hooks/hooks.json`
- **THEN** each of the five events has exactly one command hook, its command is `agent-office hook <event>` with the matching event, and its timeout is 10

#### Scenario: Marketplace lists the plugin (`marketplace_lists_the_plugin`)
- **WHEN** a test reads `.claude-plugin/marketplace.json` and `plugin/.claude-plugin/plugin.json`
- **THEN** the marketplace is named `agent-office` and has one plugin named `agent-office` with source `./plugin`, matching the plugin's own name

### Requirement: Subagents Get No Answers
Any hook but `pre-tool-use` whose stdin carries a non-empty `agent_id` (it fired inside a subagent) SHALL record its event (Stop records `stop_idle`) and deliver nothing, so answers reach the main agent.

#### Scenario: Tool call inside a subagent (`post_tool_use_in_subagent_delivers_nothing`)
- **WHEN** an answer is held and `hook post-tool-use` runs with `agent_id` set
- **THEN** stdout is empty and the answer is still Held

### Requirement: Hook Sends the Desktop Session Id
Every hook that sends a signal SHALL send `CLAUDE_CODE_HOST_SESSION_ID` as the signal's `host_ref` when it is `local_` followed by 1 to 64 of `A-Za-z0-9-`. Unset or any other value SHALL be left out of the signal, and the hook SHALL carry on as before.

#### Scenario: Sent (`hook_sends_desktop_session_id`)
- **WHEN** a hook runs with `CLAUDE_CODE_HOST_SESSION_ID=local_0f1e2d3c`
- **THEN** the session's stored host reference is `local_0f1e2d3c`

#### Scenario: Left out (`hook_leaves_out_an_odd_desktop_id`)
- **WHEN** hooks run with the variable unset, empty, `cloud_1` and `local_a/b`
- **THEN** each hook exits 0, its signal is recorded, and no host reference is stored

### Requirement: Hook Finishes Within Its Time
Each socket request a hook makes SHALL time out after 3 s. A hook that hasn't started writing by 6 s SHALL give up and exit 0 with empty stdout (SessionStart Says Questions Go on Pages has the one exception); a claimed answer returns to Held when its lease expires. Once it has written, it SHALL make one ack attempt of at most 3 s, so it finishes within 9 s, under the plugin's 10 s hook timeout; if that ack fails, the output stands and the answer is re-sent after its lease expires.

#### Scenario: Slow service (`hook_gives_up_before_writing_on_slow_service`)
- **WHEN** the store is held busy for 20 s and `hook post-tool-use` runs
- **THEN** it exits 0 with empty stdout in under 7 s

#### Scenario: Requests each in time, together too slow (`hook_gives_up_after_claiming_before_release`)
- **WHEN** each request takes just under 3 s, so the hook has claimed answers when 6 s pass
- **THEN** it exits 0 with empty stdout in under 7 s, and no answer is Taken

#### Scenario: Slow ack (`hook_ack_gives_up_after_3s`)
- **WHEN** the hook has written its output and the ack gets no reply
- **THEN** it exits 0 about 3 s after the write, its stdout holds the answer, and the answer is not Taken

### Requirement: SessionStart Names the Installed Skill
For a session that owns pages or has answers held, `hook session-start` SHALL return the skill line when there is one: after the wait advice, or alone while a run is open or nobody attends.

#### Scenario: At a start (`session_start_names_the_installed_skill`)
- **WHEN** a skill with a version is installed and a session that owns pages starts: attended, with an open run, and with nobody attending
- **THEN** the first gets the wait advice and the skill line, and the other two only the skill line; while Keep Questions on Pages is off, a session that owns nothing gets nothing
