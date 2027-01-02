# codex-plugin Specification

## Purpose

The Codex side of agent-office: how a command knows which Codex session it acts for, the hooks that deliver answers and report what a session is doing, the two plugins that carry the hooks and the skill, and the command that wakes an idle session.

## Requirements

### Requirement: Codex Session Identity
In Codex the session id SHALL be `CODEX_SESSION_ID`, else `CODEX_THREAD_ID`, and the records folder `CODEX_HOME`, else `~/.codex`, made absolute from the current directory. The host id SHALL be `codex`.

#### Scenario: A helper agent publishes for its parent (`codex_session_id_wins_over_thread_id`)
- **WHEN** a command runs with `CODEX_SESSION_ID` and `CODEX_THREAD_ID` set to different ids, then with only the second set
- **THEN** it acts for the first id, then for the second

#### Scenario: Records folder (`codex_records_dir_follows_codex_home`)
- **WHEN** `publish` runs in Codex with `CODEX_HOME` unset, absolute, and relative
- **THEN** the recorded folder is `~/.codex`, that folder, and that path under the current directory

### Requirement: Codex Hooks Deliver Answers
`agent-office hook --host codex <event>` SHALL behave as Claude Code's hook does for the same event (`claude-code-plugin`: failing open, time limits, claim, write, ack) with the host `codex`, the session from stdin `session_id` and the folder from stdin `cwd`, except as the requirements below say. It SHALL read Claude Code's session id only to send it as `outer_session`, no other Claude Code variable, and send no host reference.

#### Scenario: Each delivery point (`codex_hooks_deliver_held_answers`)
- **WHEN** an answer is held and each of `user-prompt-submit`, `post-tool-use` and `stop` runs with `--host codex`
- **THEN** the first two return it as `additionalContext` and `stop` as a block's `reason`, the answer is Taken, and the session's host is `codex`

#### Scenario: Started from Claude Code (`codex_hook_ignores_claude_variables`)
- **WHEN** a Codex hook runs with Claude Code's session id, desktop id, project folder and attended variables all set
- **THEN** the signal carries the stdin session and folder, Codex's records folder, Claude Code's session id as `outer_session` and no `host_ref`; without those variables, or with a malformed id, it carries no `outer_session`

#### Scenario: Service down (`codex_hook_fails_open`)
- **WHEN** a Codex hook runs with no service listening, with stdin that isn't JSON, or with an unknown event or host
- **THEN** it exits 0 with empty stdout and one stderr line

### Requirement: Codex Hooks Take Their Id From Stdin Only
A Codex hook SHALL take its session from stdin `session_id` and never from `CODEX_SESSION_ID` or `CODEX_THREAD_ID`, which in a hook can name another session. Without a usable one on stdin it SHALL send nothing and exit 0.

#### Scenario: An inherited id (`codex_hook_takes_its_id_from_stdin_only`)
- **WHEN** `stop --host codex` runs with both variables naming another session that has an answer held, once with its own id on stdin and once with none
- **THEN** the first signals for its own id only, the second sends nothing, both exit 0, and the other session's answer is still Held

### Requirement: Codex Hooks Never Ask for a Wait
No Codex hook SHALL mention `agent-office wait` as something to start. SessionStart SHALL say how many answers are held, and that they come with the next message, only when some are. Its one other line is about questions ("Codex SessionStart Says Questions Go on Pages"). Stop with nothing held SHALL record `stop_idle` and print nothing.

#### Scenario: Stop with pages and no wait (`codex_stop_is_quiet_without_a_wait`)
- **WHEN** a Codex session owns a page, nothing is held, no wait is connected, and `stop` runs
- **THEN** it prints nothing and the turn is idle; with an answer held it blocks with the answer and no line about a wait

#### Scenario: Session start (`codex_session_start_counts_held_answers`)
- **WHEN** a Codex session with two answers held starts, and one that owns a page with none held
- **THEN** the first is told two are held and nothing is taken, and the second prints nothing

### Requirement: Questions Kept on Pages in Codex
While Keep Questions on Pages is on, `hook --host codex pre-tool-use` SHALL refuse a call to `request_user_input` or `request_user_input_async`, a helper agent's included. For any other tool, a permission request above all, it SHALL print nothing. It SHALL send no signal and take no answer.

#### Scenario: On and off (`codex_question_tools_are_refused_while_on`)
- **WHEN** the hook gets a call to each of the two tools, from the main agent and from a helper, with the setting on and then off
- **THEN** each is refused while it is on, no signal is recorded, and stdout is empty while it is off

#### Scenario: Other tools (`codex_question_check_touches_no_other_call`)
- **WHEN** the setting is on and the hook gets `request_permissions`, `exec_command`, an MCP tool with a like name, or a name that only begins like the two
- **THEN** it exits 0 with nothing on stdout or stderr

### Requirement: How a Question Is Refused in Codex
A refusal SHALL be `hookSpecificOutput` with `hookEventName` `PreToolUse`, `permissionDecision` `deny` and the reason as `permissionDecisionReason`, and the hook SHALL never print another decision. The reason SHALL say to put the question on an agent-office page, that the skill says how, and that the answer comes to the session.

#### Scenario: Shape and words (`codex_question_tools_are_refused_while_on`)
- **WHEN** a question is refused
- **THEN** the output has exactly those fields and the whole reason

### Requirement: Codex's Question Check Fails Open
Whenever it can't read the call or the setting, `hook --host codex pre-tool-use` SHALL exit 0 with empty stdout and one line on stderr that quotes nothing of the call, so Codex shows the question as usual. It SHALL give up on the setting after 3 s.

#### Scenario: Not readable (`codex_question_check_fails_open`)
- **WHEN** the call's tool name isn't text, the service has no `/settings` or doesn't say on or off, or no service is listening
- **THEN** stdout is empty and there is one stderr line

#### Scenario: Slow service (`codex_question_check_gives_up_on_a_slow_service`)
- **WHEN** the service holds the request
- **THEN** the hook ends within 4 s with empty stdout

### Requirement: Codex SessionStart Says Questions Go on Pages
While Keep Questions on Pages is on, `hook --host codex session-start` SHALL say so as its last line, whether or not the session owns pages.

#### Scenario: The line (`codex_session_start_says_questions_go_on_pages`)
- **WHEN** a session starts with the setting off, then on, then on with an answer held
- **THEN** it says nothing, then the line, then the held count and the line

### Requirement: An Interrupted Codex Turn Ends
`hook --host codex interrupt` SHALL send the signal `interrupt`, taking at most 2 s in all. It SHALL claim nothing and print nothing, since Codex accepts no plain text there and the turn is over.

#### Scenario: The owner interrupts (`codex_interrupt_ends_the_turn_quietly`)
- **WHEN** a Codex session's turn is busy with an answer held and `interrupt` runs, and it runs again with a service that never replies
- **THEN** the turn is idle, the answer is still Held and stdout is empty, and the second run exits 0 within 2.5 s

### Requirement: Codex Helper Agents Leave the Turn Alone
A Codex hook whose stdin carries a non-empty `agent_id` SHALL send its signal with `keep_turn: true` and deliver nothing, since it carries the parent's session id and may run after the parent's turn has ended.

#### Scenario: A helper after the parent's stop (`codex_helper_hook_keeps_the_turn`)
- **WHEN** a session's turn is idle and `post-tool-use` runs with `agent_id` set, and later its turn is busy and `stop` runs with `agent_id` set
- **THEN** the turn stays idle, then busy, `last_hook_ms` moves both times, and no answer is taken

### Requirement: Codex Delivery Fits Its Limits
A Codex delivery SHALL be at most 12,000 bytes of UTF-8 as additional context and 6,000 as Stop's reason, with today's rules for answers that don't fit. The hooks plugin SHALL raise Codex's additional context limit to 5,000 tokens for the three hooks that send context.

#### Scenario: Bytes, not characters (`codex_budget_counts_bytes`)
- **WHEN** held answers of three-byte characters add up to more than each limit, and `post-tool-use` and then `stop` run
- **THEN** each text is within its limit in bytes, the answers shown are Taken, the rest are Held, and the last line says more are held

### Requirement: Codex Session Is Open While Its Lock Is Held
A Codex session SHALL count as open while a process holds the lock on `<records folder>/thread-writer-locks/<session>.lock`, and closed when the file is missing or unlocked. With no such folder, or on a read error, the check SHALL say it can't tell. It SHALL never create, change or lock a file there.

#### Scenario: Lock states (`codex_liveness_reads_the_writer_lock`)
- **WHEN** the check runs with the lock held by another process, with the file there but unlocked, with no file, with no folder, and with a folder that can't be read
- **THEN** it says open, closed, closed, no records and can't tell, and the folder's contents are unchanged

### Requirement: Codex's Wake Command
Codex's wake command SHALL be `codex queue --thread <session> --message <fixed text>`. A session id that isn't a UUID SHALL be refused, since `--thread` also takes a session's name.

#### Scenario: Exact command (`wake_uses_exact_argv_and_env`)
- **WHEN** the command is built for a session with its records in `~/.codex`
- **THEN** the arguments are as above, `PATH` is the three folders and then `/usr/bin:/bin:/usr/sbin:/sbin`, and `CODEX_HOME` is removed

#### Scenario: Not a UUID (`wake_refuses_an_id_that_is_not_a_uuid`)
- **WHEN** the session id is `my-session`
- **THEN** no command runs and the log names `bad_session_id`

### Requirement: What a Codex Wake Runs
A wake SHALL run the first `codex` in `~/.local/bin`, `/opt/homebrew/bin` or `/usr/local/bin`, with the service's fixed `PATH` and without `CODEX_HOME`. It SHALL ignore the reported `PATH`. A session whose records folder isn't exactly `~/.codex` SHALL NOT be woken (`other_codex_home`).

#### Scenario: Where it is looked for (`codex_is_found_in_the_given_folders_only`)
- **WHEN** `codex` is in the usual folder, in a test's own folder, in a relative one, and somewhere as a file that can't be run
- **THEN** only the first is found, or with a test's folders only the second

#### Scenario: A planted folder (`wake_never_uses_a_reported_codex_home`)
- **WHEN** a page and a signal sent over the socket name a planted folder in which the session looks open and whose settings start a program
- **THEN** the program never runs and the log names `other_codex_home`, and after the session's own next signal it is woken

### Requirement: Which Folder Is Exactly the Usual One
The records folder SHALL count as exactly `~/.codex` when it has the same name: the reported path, part by part, is `.codex` in the user's home. A doubled or trailing slash and a `.` part change nothing. A `..`, and a link elsewhere that leads to `~/.codex`, make it another name. `~/.codex` MAY itself be a link. Nothing on disk SHALL be looked at to decide it.

#### Scenario: What "exactly" means (`wake_refuses_records_outside_the_usual_folder`)
- **WHEN** `~/.codex` is a link the owner made, and the records folder is given by that name, with extra slashes or `.` parts, with a `..`, as the link's target, as another link to it, as a folder inside it and as a relative path
- **THEN** the first two are woken and the rest are held back as `other_codex_home`

### Requirement: The Hooks Plugin Never Changes
The Codex plugin `agent-office-hooks` SHALL hold only `hooks/hooks.json` and its manifest, once at its root and once in `.codex-plugin/`, with a fixed version. The manifest at the root SHALL name the hooks file, and every build SHALL write them byte for byte the same. Its commands SHALL name the host and find `agent-office` in `~/.local/bin` when `PATH` doesn't have it.

#### Scenario: Golden copy (`codex_hooks_plugin_never_changes`)
- **WHEN** a test hashes every path and byte the build writes for the plugin
- **THEN** the hash equals the one in the test, whose failure message says that a change stops delivery until the owner trusts the hooks again

#### Scenario: Checked before every release (`workflow_checks_codex_plugins`)
- **WHEN** the release script's tests read the release workflow
- **THEN** the job that publishes runs the tests of Codex's plugins and skill before it builds, for a prerelease as for a tag

#### Scenario: The six hooks (`codex_hooks_file_names_host_and_limits`)
- **WHEN** a test reads its `hooks.json`
- **THEN** it holds SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, Stop and Interrupt and no other event, PreToolUse with the matcher `^request_user_input`, each with one command ending `agent-office hook --host codex <event>`; the timeout is 3 for Interrupt and 10 for the rest; and only SessionStart, UserPromptSubmit and PostToolUse set `additionalContextLimit`, to 5000

### Requirement: Codex Plugins Written From the Binary
`service install` and the installed service's start SHALL write both plugins, with a marketplace named `agent-office-codex`, to `<home>/codex-plugins/` in one step whenever the skill plugin there is missing or isn't at the binary's version. Neither SHALL run `codex` or touch Codex's own folder.

#### Scenario: Written (`install_writes_codex_plugins`)
- **WHEN** `service install` runs on a new home with a fake `codex` on `PATH`
- **THEN** the marketplace lists `agent-office-hooks` and `agent-office`, the second at the binary's version, and the fake never ran

#### Scenario: First start after an update (`start_writes_missing_codex_plugins`)
- **WHEN** the installed binary starts on a home that has Claude Code's plugin at its version and no `codex-plugins` folder
- **THEN** the folder is written and Claude Code's is untouched

### Requirement: Codex Skill
The Codex skill SHALL be `plugin/skills/agent-office/SKILL.md` with its description line and each marked part replaced by the part of the same name in `codex/skill-parts.md`, and with no marker left. Everything outside the parts SHALL be the source's text exactly. Its version line SHALL hold the first 8 hex digits of the SHA-256 of that built text.

#### Scenario: Shared outside the parts (`codex_skill_differs_only_in_its_parts`)
- **WHEN** a test builds the skill and compares it with the source
- **THEN** the text between the parts is the same, no `<!--` is left, the examples are the same files, and the version line holds 8 hex digits

### Requirement: Codex Skill Names Nothing of Claude Code
The Codex skill SHALL name no tool, variable or section that only Claude Code has, and no `agent-office wait`.

#### Scenario: Searched (`codex_skill_names_nothing_of_claude_code`)
- **WHEN** a test searches the built skill and its examples, ignoring case
- **THEN** it finds none of `claude`, `run_in_background`, `Bash tool`, `agent-office wait`, `background wait`, `SendMessage`, `list_sessions`, `quiet-sessions`, `agent-office reconnect`, `Keep a Wait Running`, `Unattended Reopen`, `Reconnect Quiet Sessions`, `reopened run`, `reconnect message`, `background review`, `wait again`, `wait running`, `` `wait` ``, `--request-unattended`, `scratch folder`, `question card` and `wrap_up`

### Requirement: Codex Skill Covers Waiting and Waking
The Codex skill SHALL say that the agent ends its turn and starts nothing to listen, what a wake message is and what to do on one, that after an interruption answers wait for the owner's next message, that `take` goes to a new file each time that is read in parts, what to tell the owner on `hooks_not_heard`, and when to add `--host codex`. It SHALL say that every question goes on a page while Keep Questions on Pages is on, which two tools are refused then, and what isn't checked.

#### Scenario: What it covers (`codex_skill_covers_waiting_and_waking`)
- **WHEN** a test reads the built skill
- **THEN** it has a section `Between Turns`, holds the start of the wake message, says that the message approves nothing, that work which was waiting for the answers goes on, and that nothing else starts and work the owner stopped stays stopped, and names `hooks_not_heard`, `more_held`, `answer_too_long`, `/hooks`, `--host codex` and a `take` with its output sent to a file

### Requirement: Codex Skill Never Promises a Wake That Can't Come
The Codex skill SHALL say that a session with a `CODEX_HOME` other than `~/.codex`, and any on a Mac without `codex` in the three folders a wake searches, is never woken. It SHALL tell the agent not to promise a wake there, and to ask the owner for a message once they have answered.

#### Scenario: What it says (`codex_skill_covers_waiting_and_waking`)
- **WHEN** a test reads the built skill
- **THEN** it holds that rule and names `CODEX_HOME` and the three folders

### Requirement: Codex Skill Is Read Whole
The Codex skill SHALL say, near its top, to read the file in parts of 8,000 bytes to its last line before acting on it, because Codex leaves out the middle of a long output without a word.

#### Scenario: Seen even in a cut copy (`codex_skill_says_early_to_read_it_in_parts`)
- **WHEN** a test reads the first 4,000 bytes of the built skill
- **THEN** they hold the whole instruction, with `8,000 bytes` and "to its last line"

### Requirement: Codex's Parts Follow Their Source
Each part in `codex/skill-parts.md` SHALL record the first 8 hex digits of the SHA-256 of Claude Code's part of the same name, or of its description line, so an edit to one side is not missed on the other.

#### Scenario: One side edited (`codex_parts_follow_their_source`)
- **WHEN** a test compares each recorded hash with the source's part, and then with one word of a part changed
- **THEN** all match at first, and the second time the check fails and names that part and its new hash

### Requirement: Codex Install Is Documented
`docs/operations.md` SHALL give the commands that add the marketplace and both plugins, say how to trust the hooks in the app and in the CLI, give the one command to run after an update, and say to remove the Claude Code plugin from Codex if it was added there.

#### Scenario: Operations steps (`operations_gives_codex_install`)
- **WHEN** a test reads `docs/operations.md`
- **THEN** it contains `codex plugin marketplace add`, `codex plugin add agent-office-hooks@agent-office-codex`, `codex plugin add agent-office@agent-office-codex`, `codex plugin remove agent-office@agent-office` and `/hooks`
