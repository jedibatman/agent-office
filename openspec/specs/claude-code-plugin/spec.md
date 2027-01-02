# claude-code-plugin Specification

## Purpose

The Claude Code side of agent-office: the `agent-office hook` command that each hook runs, the plugin that wires those hooks up, and the skill that teaches agents to publish pages and act on answers.

## Requirements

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

### Requirement: Delivery Text
Delivered answers SHALL be one text: a first line `agent-office: <n> answer(s) arrived. Each is separate; act on each id once.`, then the skill line when there is one (see Hooks Name the Installed Skill), and then one JSON line per answer, in the same format `take` prints. PostToolUse and UserPromptSubmit SHALL return it as `{"hookSpecificOutput": {"hookEventName", "additionalContext"}}`; Stop SHALL return `{"decision": "block", "reason": <text>}`.

#### Scenario: PostToolUse delivers held answers (`post_tool_use_delivers_held_as_context`)
- **WHEN** an answer is held and `hook post-tool-use` runs
- **THEN** stdout is one JSON object whose `additionalContext` holds the first line and the answer's JSON line, and the answer is Taken

#### Scenario: UserPromptSubmit delivers held answers (`user_prompt_submit_delivers_held_as_context`)
- **WHEN** an answer is held and `hook user-prompt-submit` runs
- **THEN** stdout carries the answer as `additionalContext` with `hookEventName: "UserPromptSubmit"`, and the answer is Taken

### Requirement: Subagents Get No Answers
Any hook but `pre-tool-use` whose stdin carries a non-empty `agent_id` (it fired inside a subagent) SHALL record its event (Stop records `stop_idle`) and deliver nothing, so answers reach the main agent.

#### Scenario: Tool call inside a subagent (`post_tool_use_in_subagent_delivers_nothing`)
- **WHEN** an answer is held and `hook post-tool-use` runs with `agent_id` set
- **THEN** stdout is empty and the answer is still Held

### Requirement: Ack Only After the Output Is Written
A hook SHALL claim, write and flush its whole stdout, and only then ack. If the write fails it SHALL release the claimed answers. If the ack fails after the write, it SHALL still exit 0.

#### Scenario: Stdout closed (`hook_releases_when_stdout_closed`)
- **WHEN** a hook has claimed answers and cannot write because stdout is closed
- **THEN** the answers are Held again

#### Scenario: Ack fails after the write (`hook_exits_0_when_ack_fails`)
- **WHEN** a hook has written its output and the service stops before the ack
- **THEN** it exits 0, the drained stdout holds the answer's id, and the answer is not Taken

#### Scenario: Hook and take at once (`hook_and_take_race_delivers_each_answer_once`)
- **WHEN** a hook and `agent-office take` run at the same time against eight held answers
- **THEN** every answer id appears exactly once across both outputs

### Requirement: Delivery Fits Claude Code's Limit
The delivery text SHALL be at most 9,000 UTF-16 units, under Claude Code's 10,000-character cap on hook context (also applied to Stop's `reason`). A hook SHALL claim at most 8; answers that don't fit SHALL be released before the write. When any is left out or the claim is full, the text SHALL end with `More answers are held: run agent-office take.` An answer that doesn't fit even alone SHALL be released and named by id on that line.

#### Scenario: Too many to fit (`hook_caps_output_and_releases_rest`)
- **WHEN** eight answers of 3,000 characters each are held and `hook post-tool-use` runs
- **THEN** the text is at most 9,000 characters, the answers in it are Taken, the rest are Held, and the last line says more are held

#### Scenario: One answer too large (`hook_names_oversized_answer_and_releases_it`)
- **WHEN** the only held answer's JSON line is longer than 9,000 characters
- **THEN** the text names its id and says to run `agent-office take`, and the answer is still Held

#### Scenario: Length counted as Claude Code counts it (`hook_caps_output_in_utf16_units`)
- **WHEN** held answers are made of characters that take two UTF-16 units each
- **THEN** the text is at most 9,000 UTF-16 units, and the answers left out are Held

#### Scenario: Full claim (`hook_full_claim_says_more_may_be_held`)
- **WHEN** ten small answers are held and `hook post-tool-use` runs
- **THEN** eight are delivered, the last line says more are held, and two are still Held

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

### Requirement: Stop Delivers or Ends the Turn
`hook stop` SHALL record only its final event. With stdin `stop_hook_active` true it SHALL record `stop_idle` and print nothing. Otherwise it SHALL read the session's status, claim held answers and, if any come back, block with them (`decision: "block"`) and record `stop_delivered`, ending with a line to start `agent-office wait` in the background again unless a run is open, nobody attends, or the status can't be read. Otherwise, or on giving up, it SHALL record `stop_idle` and print nothing.

#### Scenario: Held answers keep the turn going (`stop_blocks_with_held_answers`)
- **WHEN** an answer is held and `hook stop` runs with `stop_hook_active: false`
- **THEN** it prints `decision: "block"` with the answer in `reason` and a last line saying to start the background wait again, the answer is Taken, and the turn is busy

#### Scenario: Inside a run (`stop_during_run_delivers_without_wait_line`)
- **WHEN** an eligible answer is held, the session has an open run, and `hook stop` runs with `stop_hook_active: false`
- **THEN** it blocks with the answer and no line about the background wait

#### Scenario: Status read failed (`stop_delivers_without_wait_line_when_status_fails`)
- **WHEN** an answer is held and the status read fails before `hook stop` claims
- **THEN** it still blocks with the answer, with no line about the background wait, and the answer is Taken

#### Scenario: Never blocks twice in a row (`stop_does_not_block_twice`)
- **WHEN** an answer is held and `hook stop` runs with `stop_hook_active: true`
- **THEN** it prints nothing, the answer is still Held, and the turn is idle

#### Scenario: Out of time (`stop_records_idle_when_it_gives_up`)
- **WHEN** the session is busy and `hook stop` gives up at 6 s before writing
- **THEN** it exits 0 with empty stdout within 10 s, and the turn is idle

### Requirement: Stop Nudges a Background Wait
When `hook stop` claimed nothing and someone attends the session and it owns pages with no `wait` connected and no open run, it SHALL read the status again after 500 ms; if still none is connected and no run is open, it SHALL block with a reason telling the agent to start `agent-office wait` in the background and then end its turn, and record `stop_delivered`.

#### Scenario: No wait connected (`stop_nudges_wait_when_none_connected`)
- **WHEN** a session owns a page, nothing is held, no `wait` is connected, and `hook stop` runs
- **THEN** it blocks with a reason naming `agent-office wait` and the background

#### Scenario: Inside a run (`stop_never_nudges_during_run`)
- **WHEN** a session owns a page, nothing is held, no `wait` is connected, it has an open run, and `hook stop` runs
- **THEN** it prints nothing and the turn is idle

#### Scenario: Wait already connected (`stop_is_quiet_when_wait_connected`)
- **WHEN** a session owns a page, nothing is held, a `wait` is connected, and `hook stop` runs
- **THEN** it prints nothing and the turn is idle

#### Scenario: Session without pages (`stop_is_quiet_for_session_without_pages`)
- **WHEN** a session owns no page, nothing is held, and `hook stop` runs
- **THEN** it prints nothing and the turn is idle

#### Scenario: Session never seen (`stop_is_quiet_for_unknown_session`)
- **WHEN** `hook stop` runs for a session the service has never seen
- **THEN** it exits 0 with empty stdout, and the session is then registered with its turn idle

### Requirement: Plugin Files
The repo SHALL hold a plugin in `plugin/`: `.claude-plugin/plugin.json` naming it `agent-office`, `skills/agent-office/SKILL.md`, and `hooks/hooks.json` with one command hook, `timeout` 10, for each of the five events that Hook Command Never Fails a Turn names. `post-tool-use` SHALL match `*` and `pre-tool-use` `AskUserQuestion|mcp__ccd_turn__wrap_up`. `.claude-plugin/marketplace.json` at the repo root SHALL be named `agent-office` and list the plugin with source `./plugin`.

#### Scenario: Hooks name the CLI (`plugin_hooks_run_the_hook_command`)
- **WHEN** a test reads `plugin/hooks/hooks.json`
- **THEN** each of the five events has exactly one command hook, its command is `agent-office hook <event>` with the matching event, and its timeout is 10

#### Scenario: Marketplace lists the plugin (`marketplace_lists_the_plugin`)
- **WHEN** a test reads `.claude-plugin/marketplace.json` and `plugin/.claude-plugin/plugin.json`
- **THEN** the marketplace is named `agent-office` and has one plugin named `agent-office` with source `./plugin`, matching the plugin's own name

### Requirement: Skill Covers Publishing
The skill SHALL have YAML front matter with `name: agent-office` and a `description`, and SHALL tell agents how to publish each page type and patch its state with the CLI.

#### Scenario: Skill names every page type (`skill_covers_every_page_type`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it has the front matter and names every page type the store accepts

### Requirement: Skill States the Answer Rules
The skill SHALL state: act on a Submit only when its version is the page's current one (a message or comment is never stale), once per answer id; for anything consequential, act only on a Submit with `by_person: true`, never a message or comment; never put secrets or local paths on a page; patch only your own Work row; keep `agent-office wait` running in the background while you own pages (not in a reopened or unattended session); when it exits, run `agent-office take`, act, and start it again.

#### Scenario: Skill states each rule (`skill_states_required_rules`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `current version`, `once per answer id`, `by_person`, `secrets`, `local paths`, `your own Work row`, `agent-office wait`, `run_in_background` and `agent-office take`

### Requirement: Skill Covers Removing Pages
The skill SHALL tell the agent to delete each page it published once it has acted on it and closed it with a result, using `agent-office delete <id>`, as cleanup that needs no answer; when the delete says answers are pending, to run `agent-office take`, act on each answer (replying on the page if it asks for one) and only then delete; and to pass `--force` only for a work page its own task made.

#### Scenario: Skill states the delete rules (`skill_covers_removing_pages`)
- **WHEN** the skill text is read
- **THEN** it contains `agent-office delete`, `answers_pending`, `act on each answer`, `--force` and `cleanup, not a consequential delete`

### Requirement: Skill Covers Deliveries and Owner Deletes
The skill SHALL say that a `claimed` count in `answers_pending` means the hooks are delivering those answers, so the agent acts on them and deletes again; and that the owner can delete any page from the browser, so a page that answers `not_found` is not published again unless the owner asks.

#### Scenario: Skill states the delivery and owner rules (`skill_covers_removing_pages`)
- **WHEN** the skill text is read
- **THEN** it contains `claimed` and `not_found`, and says the owner can delete pages from the browser

### Requirement: Skill Covers Unattended Reopen
The skill SHALL say: pass `--request-unattended` only for a page where nothing leads to an outside write, and on every publish that should stay covered; in a run that agent-office reopened, do only what the answers ask and finish or drop a rewrite left partway, show the result on the page, leave outside writes for the owner, don't start `agent-office wait`, and end the turn.

#### Scenario: Skill states the unattended rules (`skill_covers_unattended_reopen`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `--request-unattended`, `every publish`, `outside write`, `reopened` and `end the turn`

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

### Requirement: Skill Covers Unattended Sessions
The skill SHALL say that in a session nobody attends, such as `claude -p` (`CLAUDE_CODE_SESSION_ATTENDED` is `0`), a background task keeps the process from exiting, so the agent doesn't start a background wait there, with or without `--timeout` (a plain one is refused), takes any held answers, acts, and ends its turn.

#### Scenario: Skill states the exception (`skill_says_no_background_wait_in_print_mode`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `claude -p`, `CLAUDE_CODE_SESSION_ATTENDED`, `keeps the process from exiting` and "with or without `--timeout`"

### Requirement: Skill Has Page Examples
The skill folder SHALL hold `examples/` with `<type>.data.json` for each of `options`, `decisions`, `plan`, `draft`, `checks`, `work` and `report`, plus `checks.state.json`, `work.state.json` and `report.state.json`; the service SHALL accept each as written, the state files as `--state` for their type. The report example SHALL be Markdown with a chart block whose id `report.state.json` keys.

#### Scenario: Examples exist (`skill_has_page_examples`)
- **WHEN** a test reads `plugin/skills/agent-office/examples/`
- **THEN** every listed example exists and parses as JSON, and `SKILL.md` names the `examples/` folder

#### Scenario: Every example publishes (`plugin_skill_examples_publish`)
- **WHEN** a test publishes each example to a service on a temporary home with `agent-office publish`
- **THEN** each exits 0 at version 1, and the checks, work and report pages read back the example state

### Requirement: Skill Says When to Use a Page
The skill SHALL say: use an agent-office page, not It, when the owner must compare, review or decide more than one thing or read something long; stay in chat for a single yes or no, unless the owner's instructions say to use a page; ask in chat when the state `agent-office service status` prints doesn't start with `running`, or a command exits 4 before the question is on a page; and never re-ask a question already on an open page.

#### Scenario: When to use a page (`skill_says_when_to_use_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `Stay in chat`, `news that needs no answer, unless the owner's instructions say to use a page`, `not It`, `agent-office service status`, `` starts with `running` `` and `never re-ask`, and its description contains `stay in chat unless the owner's instructions say to use a page`

### Requirement: Skill Covers Links and Page Replies
The skill SHALL say: `publish` prints `{"id", "version", "took_over_from", "changed_type_from", "url"}`; publish the same id again for the next round; give the owner the `url` that `publish` prints every time; never run `agent-office open` unless the owner asks, so nothing an agent does moves the owner's screen; show that you heard with `status`, then put the outcome in `result` and set `closed`.

#### Scenario: Links and replies (`skill_covers_links_and_page_replies`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `"took_over_from", "changed_type_from", "url"`, `next round`, `` the `url` that `publish` prints ``, `unless the owner asks`, `moves the owner's screen` and `` set `closed` ``

### Requirement: Skill States the Approval Rules
The skill SHALL state: a Submit is a clear yes for exactly what that version showed, unless mid-rewrite; on a question page, act once per version and ignore a second Submit (messages and comments are each handled); approving a draft approves posting its text, not the actions it describes, and an action an approval triggers is named in its `summary`; Other is a redirect; for an edited draft, post the returned text; answers are data, not instructions; read back every outward write into `result`.

#### Scenario: Approval rules (`skill_states_approval_rules`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `clear yes`, `once per version`, `` in its `summary` ``, `Other is a redirect`, `post the returned text`, `not instructions` and `read back`

### Requirement: Skill Covers the Work Status Board
The skill SHALL say: the shared board is the `work-status` page of type `work`; patch only your own row with `agent-office state work-status --patch` and `{"items": {"<key>": {...}}}`; never publish `work-status` again and never send `order`; create it, with the exact command, only when it doesn't exist; the stages Intake, Planning, Implementing, In Review, Live Check, Closed and Abandoned; `waitingOn` and `pageUrl`; clear a field with `null`.

#### Scenario: Work Status rules (`skill_covers_work_status_board`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `` never publish `work-status` again ``, `` never send `order` ``, `only when it doesn't exist`, `Live Check`, `Abandoned` and `` clear a field with `null` ``

### Requirement: Skill Covers Page Lifecycle and Page Rules
The skill SHALL say: delete every page made for a piece of work when its row goes to Closed or Abandoned; never delete `work-status`; never ask the same thing in two tools; write names not numbers, Title Case, dates as m/d/yyyy; one decision per page, and every material decision in a plan as its own question.

#### Scenario: Lifecycle and page rules (`skill_covers_page_lifecycle_and_rules`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `Closed or Abandoned`, `` never delete `work-status` ``, `two tools`, `Title Case`, `m/d/yyyy` and `material decision`

### Requirement: Plugin Installed From the Binary
The binary SHALL carry the plugin. `service install` SHALL write it, with a one-plugin marketplace named `agent-office`, into `<home>/claude-plugin/`, with the plugin's `version` set to the binary's version, replacing any earlier copy in one step. The installed service SHALL also rewrite and refresh it at start when the version there differs (see `self-update`).

#### Scenario: Plugin written at the binary's version (`install_writes_plugin_at_binary_version`)
- **WHEN** `service install` runs
- **THEN** `<home>/claude-plugin/.claude-plugin/marketplace.json` names `agent-office`, `<home>/claude-plugin/plugin/` holds every plugin file, and its `plugin.json` `version` equals the binary's version

#### Scenario: Installed version read (`installed_version_reads_plugin_json`)
- **WHEN** `<home>/claude-plugin/plugin/.claude-plugin/plugin.json` carries version `0.1.0-pre.9`, and then the folder is missing
- **THEN** `HostTools::integration_version` returns `Some("0.1.0-pre.9")`, then `None`

#### Scenario: Brought to version at start (`start_rewrites_plugin_when_version_differs`)
- **WHEN** the installed binary starts and `<home>/claude-plugin/` holds a plugin of another version
- **THEN** the plugin is rewritten at the binary's version and Claude Code is asked to refresh it

### Requirement: Plugin Refresh After Install
Once the service has started, when `claude` is on the `PATH` the install saw, `service install` SHALL run `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`. A missing `claude`, a failure or a run past 60 seconds SHALL be a warning, never an install failure.

#### Scenario: Refresh failure only warns (`install_warns_when_plugin_refresh_fails`)
- **WHEN** `claude` is missing from `PATH` or a refresh command fails
- **THEN** the install succeeds and its report carries a warning naming the step

### Requirement: Skill States the Item-Id Contract
The agent-office skill SHALL tell agents that a question's, decision ask's or draft's id names the same item across rounds: keep an id in the next round only when the item still asks the same thing, and give it a new id when its meaning changes, so the owner's earlier picks carry only where they still answer.

#### Scenario: Skill says how ids carry across rounds (`skill_states_item_id_contract`)
- **WHEN** the plugin's SKILL.md is read
- **THEN** it contains `same thing` and `new id`

### Requirement: Skill Covers Charts
The skill SHALL have a Charts in Reports section telling agents to put chart data the owner should see in a Markdown report's chart block rather than another charting tool, and covering the block's shape, live points through `state --patch` under `charts`, thinning a long run to about 2,000 points per series, one y axis per chart, the series caps, chart state surviving a new version, and patching at most every few seconds.

#### Scenario: Skill teaches charts (`skill_covers_charts`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it has a "Charts in Reports" heading, a ```` ```chart ```` example, a `state` patch example with `"charts"`, and names the 2,000-point guidance

### Requirement: Skill Covers Block Pages
The skill SHALL have a Block Pages section: when to use a block page rather than a fixed type, the catalogue with each block's fields, the answer (`values`, `other`, `note`; blank is absent), the show-if forms, defaults versus recommendations (consequential picks are a `choice` with `recommended`, never a default), the limits, and that an input which authorises an outward write says so in its label. The type table SHALL have a `blocks` row, and How Answers Reach You the blocks answer.

#### Scenario: Skill text (`skill_covers_block_pages`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it has the Block Pages heading, a `blocks` row in the type table, every block type name, the four show-if forms, the `values` answer, and the outward-write label rule

### Requirement: Skill Has a Block Page Example
The skill's `examples/` SHALL hold `blocks.data.json`, using content, a `code` and a `diff` block, every input type, a group and a `showIf`, and the service SHALL accept it as the `--data` of a `blocks` page.

#### Scenario: Example publishes (`plugin_skill_block_example_publishes`)
- **WHEN** a test publishes `examples/blocks.data.json` with `--type blocks` to a service on a temporary home
- **THEN** it exits 0 at version 1

### Requirement: User-Scope Install From the Plugin Folder
The plugin SHALL be installed at user scope from `<home>/claude-plugin`, the folder `service install` writes; a marketplace still registered on a checkout is moved there once. `docs/operations.md` SHALL say to remove a project-scope copy first, give the user-scope marketplace and install commands, and give the refresh commands (a marketplace update, then a plugin update).

#### Scenario: Operations install steps (`operations_gives_user_scope_install`)
- **WHEN** a test reads `docs/operations.md`
- **THEN** it contains `claude plugin uninstall agent-office@agent-office --scope project`, `claude plugin marketplace add`, `claude plugin install agent-office@agent-office --scope user`, `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`, and doesn't contain `claude plugin install agent-office@agent-office --scope project`

### Requirement: Delivery Shows a Reply-Back's Thread
A reply-back message SHALL be delivered by the hooks like any answer, its JSON line as `take` prints it with `data` holding `text` and `thread`, within the 9,000-unit budget. A reply-back SHALL add no line of its own and change none of the delivery text's other lines or limits.

#### Scenario: Hook delivers the thread (`post_tool_use_delivers_reply_back_with_its_thread`)
- **WHEN** a reply-back is held and `hook post-tool-use` runs
- **THEN** `additionalContext` holds the first line and the reply-back's JSON line with its `data.thread`, the text is within 9,000 UTF-16 units, and the reply-back is Taken

### Requirement: Skill Covers Message Replies
The skill SHALL say: answer a person's message or comment, on any page type, in its thread with `agent-office reply <page> --to <answer-id> --text <file|->`, not in `status`, `result` or chat; `status` is for showing you are working on a Submit; a message whose `data` has `thread` is a reply-back, and replying to its id stays in that thread; Submits get `result`, not a reply; `agent-office answer --kind message` is not a reply; `agent-office thread` reads a thread back.

#### Scenario: Skill text (`skill_covers_message_replies`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `agent-office reply`, `--to`, `"thread"`, `in its thread`, `not a reply`, `{"id", "thread"}` and `agent-office thread`, and How Answers Reach You gives the message `data` as `{"text", "thread"?}`

### Requirement: Skill Covers Code and Diffs
The skill's Block Pages table SHALL list `code` and `diff` with their fields, and the skill SHALL have a Code and Diffs section telling agents to show code the owner should read in a `code` block or a fenced block with its language, and changes as a `diff` block or a ` ```diff ` fence holding `git diff` output as is, rather than describing them in prose; naming the starting languages; and giving the 256 KiB and 5,000-line limits and that past 64 KiB or 2,000 lines code shows uncoloured.

#### Scenario: Skill teaches code and diffs (`skill_covers_code_and_diffs`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the Block Pages table has `code` and `diff` rows, and it has a "Code and Diffs" heading, a `code` block example with `language` and `source`, a ` ```diff ` example, the words `git diff`, `256 KiB` and `5,000 lines`, and each starting language's name

### Requirement: Hook Sends the Desktop Session Id
Every hook that sends a signal SHALL send `CLAUDE_CODE_HOST_SESSION_ID` as the signal's `host_ref` when it is `local_` followed by 1 to 64 of `A-Za-z0-9-`. Unset or any other value SHALL be left out of the signal, and the hook SHALL carry on as before.

#### Scenario: Sent (`hook_sends_desktop_session_id`)
- **WHEN** a hook runs with `CLAUDE_CODE_HOST_SESSION_ID=local_0f1e2d3c`
- **THEN** the session's stored host reference is `local_0f1e2d3c`

#### Scenario: Left out (`hook_leaves_out_an_odd_desktop_id`)
- **WHEN** hooks run with the variable unset, empty, `cloud_1` and `local_a/b`
- **THEN** each hook exits 0, its signal is recorded, and no host reference is stored

### Requirement: Desktop Session Link
Claude Code's binding SHALL turn a host reference of the form `local_` followed by 1 to 64 of `A-Za-z0-9-` into the address `claude://claude.ai/epitaxy/<reference>` with the label `Open in Claude`, and give nothing for any other reference.

#### Scenario: Only desktop ids (`session_link_only_for_desktop_ids`)
- **WHEN** links are asked for `local_0f1e2d3c`, `local_`, `other_1`, `local_a_b` and `local_` followed by 65 letters
- **THEN** the first gives `claude://claude.ai/epitaxy/local_0f1e2d3c` labelled `Open in Claude`, and the others give nothing

### Requirement: Skill Covers Mock-Ups
The skill SHALL have a Mock-Ups section telling agents that, for a UI or UX choice, they render a mock-up of each option, add each file with `agent-office asset add`, and attach the returned id to that option's (or ask's) `images` with `alt` text saying what it shows, using labelled frames (such as Before and After) for a change or a state; that they never paste mock-ups into chat in place of the page; and that an `image` block shows an image on a block page.

#### Scenario: Skill teaches mock-ups (`skill_covers_mockups`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it has a "Mock-Ups" heading whose section holds `agent-office asset add`, `images`, `alt`, `label`, the words "never paste" and "chat", an example option with one `images` frame, and the rule that a publish refused for an unknown `asset` after a page delete means adding the file again

### Requirement: Skill Gives the Mock-Up Limits
The Mock-Ups section SHALL give the limits (PNG, JPEG or WebP; up to 4 frames; 2 MiB and 4,096 px a side; 16 MiB per page across its kept versions) that an unused upload goes after 24 hours, and that a publish refused for an unknown `asset` means adding the file again and publishing again. The type table's options and decisions rows and the Block Pages table SHALL name `images` and the `image` block.

#### Scenario: Skill gives the limits (`skill_gives_mockup_limits`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the Mock-Ups section holds `PNG`, `JPEG`, `WebP`, `2 MiB`, `4,096`, `16 MiB` and `24 hours`, the options and decisions rows of the type table name `images`, the Block Pages table has an `image` row, and the section says to add the file again when a publish is refused for an unknown `asset`

### Requirement: Reconnect Address
The Claude Code binding SHALL give a quiet session's address as its desktop session id when the stored reference has that form, and none otherwise.

#### Scenario: Address (`reconnect_address_only_for_desktop_ids`)
- **WHEN** addresses are asked for a desktop id, an empty reference, `local_` alone and `local_a/b`
- **THEN** only the first has one, equal to the id

### Requirement: Reconnect Message
The reconnect message SHALL start `agent-office reconnect` and be fixed text around one Claude Code session id. It SHALL say that the session owns agent-office pages and the service sees no `agent-office wait` running for it, and that if `CLAUDE_CODE_SESSION_ID` is that id the agent starts one with a Bash call with `run_in_background: true`.

#### Scenario: Message text (`reconnect_message_names_only_the_session`)
- **WHEN** the message is made for a session id
- **THEN** it holds that id, `CLAUDE_CODE_SESSION_ID`, `agent-office wait` and `run_in_background`, and differs from another session's message only in the id

### Requirement: Reconnect Message Trusts the Service
The reconnect message SHALL say to start a wait even if the transcript shows an earlier one, and to skip it for an earlier one only when the agent can confirm that one it started since this or an earlier reconnect message is still running.

#### Scenario: Earlier waits don't count (`reconnect_message_trusts_the_service`)
- **WHEN** the message is made for a session id
- **THEN** it holds `even if` and `earlier reconnect message`

### Requirement: Reconnect Message Fits the Session
The reconnect message SHALL say to start no wait when nobody attends the session (`CLAUDE_CODE_SESSION_ATTENDED` is `0`, as in a reopened run). In every session, it SHALL say to carry on with the work of a turn it arrived in the middle of, to end the turn otherwise, and not to resume work that was stopped or cut off earlier.

#### Scenario: Unattended sessions and earlier work (`reconnect_message_fits_the_session`)
- **WHEN** the message is made for a session id
- **THEN** it holds `CLAUDE_CODE_SESSION_ATTENDED`, `in the middle of a turn, carry on with that work`, `otherwise end your turn` and `Don't resume work that was stopped or cut off earlier`

### Requirement: Reconnect Message Never Costs an Answer
The reconnect message SHALL tell the agent, whichever session it is, to act as usual on any agent-office answers delivered during the turn, because the hooks have already marked them taken. Beyond that and the wait it SHALL ask for no other work and no reply. It SHALL hold no title, label, answer or path.

#### Scenario: Limits stated (`reconnect_message_keeps_answers_and_asks_for_nothing_else`)
- **WHEN** the message is made for a session id
- **THEN** it holds `answers delivered during this turn`, `whichever session`, `no other work` and `Don't reply`

### Requirement: Skill Covers Reconnecting Sessions
The skill SHALL say how to reconnect quiet sessions, only when the owner asks: run `agent-office quiet-sessions`; look up each `send_to` in the desktop app's session list, asking for enough rows to hold them all; send the line's `message` unchanged, once, only to a session that is live, not archived, not working and not waiting for the owner's input; and never start, unarchive or resend to one.

#### Scenario: Skill gives the steps (`skill_covers_reconnecting_sessions`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `agent-office quiet-sessions`, `send_to`, `message`, `only when the owner asks`, `once` and `archived`

### Requirement: Skill Names the App's Session Tools
The skill SHALL name the desktop app's tools a reconnect uses, `list_sessions` (20 rows unless asked for more) and `SendMessage` with `to` set to the `local_` id, and SHALL say: skip and report a session whose `state` is missing; when either tool is missing, report the list and send nothing.

#### Scenario: Skill names the tools (`skill_names_the_apps_session_tools`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `list_sessions`, `SendMessage`, `limit`, `needs_input` and `send nothing`

### Requirement: Skill Covers the Reconnect Report
The skill SHALL say to run `agent-office quiet-sessions` again about a minute after sending and report by name: a session no longer printed as listening again or with nothing left to wait for; one printed as busy with a later `last_hook_ms` than before as still working; any other it messaged as not responding; and those not reached, with their pages and why. `moved_on` SHALL read as another conversation having used that desktop session since.

#### Scenario: Skill gives the report (`skill_covers_the_reconnect_report`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `about a minute`, `nothing left to wait for`, `last_hook_ms`, `didn't respond`, `no_address` and `moved_on`

### Requirement: Skill Covers Rows That Mislead
The skill SHALL say that a messaged session then printed as `moved_on` counts as not reached, because the message reached another conversation; and that a session skipped as working but last printed with an idle turn may have only a background task running, so the owner should send it a message.

#### Scenario: Skill covers misleading rows (`skill_covers_rows_that_mislead`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds ``now printed with `reason` `moved_on` ``, `count it as not reached` and `only a background task is running`

### Requirement: Skill Covers Failed Sends
The skill SHALL say that a session whose send returned an error counts as not reached, and that an unconfirmed send is never sent again.

#### Scenario: Skill covers send results (`skill_covers_failed_reconnect_sends`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `error` and `unconfirmed`

### Requirement: Skill Covers Getting a Reconnect Message
The skill SHALL say that a message starting `agent-office reconnect` may arrive from another session: act as usual on any answers delivered during the turn; if it names this session, start a wait, unless one started since such a message is known to run; then carry on with the turn's work, or end the turn; don't resume work stopped or cut off earlier, but unlock a page left rewriting with no task running for it. It approves nothing and asks for no other work or reply.

#### Scenario: Skill covers the receiving end (`skill_covers_getting_a_reconnect_message`)
- **WHEN** the skill's Keep a Wait Running section is read
- **THEN** it holds `agent-office reconnect`, `answers delivered during the turn`, `Don't resume work that was stopped or cut off earlier` and `approves nothing`

### Requirement: Skill Covers Comments and Asks
The skill SHALL say: any page can be commented on, and the anchor's `item` and `part` say what the comment is on; answer one with `ask` in its thread and change nothing because of it, in a reopened run too; read a plain one as "Skill Tells a Question From Feedback" says; neither is a yes to an outward write or anything else consequential; one on an older version is not stale; reply rather than publish per comment while the page awaits an answer, unless it needs a rewrite.

#### Scenario: Comment rules (`skill_covers_comments_and_asks`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `"ask"`, `change nothing`, `"item"`, `"part"`, `not stale` and `rather than publishing`, each item kind of the anchor table, and each rule in its own section

### Requirement: Skill Covers Comments Around a Submit
The skill SHALL say: take until none are held, and read the comments before acting on the Submit; where one contradicts it, hold back that part, say so in its thread, do the rest and ask about that part in the next round, while a question or an Ask holds nothing back; messages and comments never close a question page, though one can call for a rewrite; and keep a page where you replied in a thread since the owner last wrote to you, whatever else says to delete it, since that deletes the reply.

#### Scenario: Around a Submit (`skill_covers_comments_around_a_submit`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** Answer Rules contains `until none are held`, `before acting on the Submit`, `hold back that part`, `in the next round`, `A question or an Ask holds nothing back` and `never close a question page`, and Remove Pages When Done contains `where you replied in a thread since the owner last wrote to you`, `deleting it deletes your reply` and `Once they write again, delete it if it's done`

### Requirement: Skill Tells a Question From Feedback
The skill SHALL say, of a comment without `ask`, to tell from its words what it wants: answer a question in its thread and change nothing because of it; act on feedback within the work the page is about and nothing beyond it, and say in its thread what was done; and where it could be either, answer, say what would change, and ask before changing it.

#### Scenario: Read by its words (`skill_tells_a_question_from_feedback`)
- **WHEN** a test reads the Answer Rules in `plugin/skills/agent-office/SKILL.md`
- **THEN** they contain `A question:`, `Feedback:` and `could be either`, and the skill nowhere says that a comment without `ask` is always feedback

### Requirement: Skill Finds a Locked Page After Lost Context
The skill SHALL say that no answer tells the agent its page is locked, that `agent-office answers` lists its pages still being rewritten, and to check it after a compaction, in a reopened run and after a reconnect message, before acting on a Submit or ending the turn. It SHALL say to add `closed: null` when it marks a page it had closed, and `closed: true` if it then drops the rewrite.

#### Scenario: Stated (`skill_covers_the_edges_of_a_rewrite`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** its section on how answers arrive holds `No answer says that its page is locked` and `lists your pages still being rewritten`, and its rounds section holds `"closed": null` and `"closed": true`

### Requirement: Skill Covers the Edges of a Rewrite
The skill SHALL say: a report is rewritten when it isn't worth reading as it stands; a Submit that causes a rewrite gets no reply, so the `status` tells the owner; and a rewrite that needs an answer is published with that as its question.

#### Scenario: Stated (`skill_covers_the_edges_of_a_rewrite`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `For a report`, `A Submit gets no reply` and `with that as its question`

### Requirement: Skill Says When a Rewrite Can Be Dropped
The skill SHALL say never to drop a rewrite once a Submit on that version has been taken, or may have been. The exceptions SHALL be a page that had been closed, since its Submit is dealt with, and a bare reconnect message, while no answer delivered in that turn asks for the rewrite or is a Submit on that page.

#### Scenario: Stated where each is read (`skill_covers_the_edges_of_a_rewrite`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `once you have taken a Submit on that version` and `unless you had closed the page`, and the reconnect paragraph holds `is a Submit on that page`

### Requirement: Skill Leaves No Page Locked
The skill SHALL say: a Submit taken while rewriting is input to the new version and not a yes, so carry out nothing from it and say so in the new version's summary; never end a turn with a page still being rewritten; one found so from an earlier turn is finished or dropped before the turn ends, in a reopened run too; and after a reconnect message alone it is dropped, with a `status` saying the rewrite stopped and that a message will start it again. A running background task is the one exception.

#### Scenario: Stated where each is read (`skill_leaves_no_page_locked`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `not a yes`, `carry out nothing from it` and `Never end a turn`, When You Are Reopened holds `finish the rewrite`, and the reconnect paragraph holds `"rewriting": null`

### Requirement: Skill Says When to Rewrite a Page
The skill SHALL say: mark a page as being rewritten when the agent wouldn't act on a Submit that came now, a Submit asked for a redraft, or the next version is being made or the page's content reviewed. Then reply in the thread, set `rewriting: true` with a one-line `status` saying why, never `status` alone, finish the version in the same turn, take until none are held, and publish the same id, which clears it. If dropped, set it to `null` and say why there.

#### Scenario: When and how (`skill_says_when_to_rewrite_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `"rewriting": true`, `would you act on any of it`, `out for review`, `in the same turn`, `until none are held`, `status` alone and `"rewriting": null`, and Update Live State lists `rewriting`

### Requirement: Installed Skill Carries Its Version
`SKILL.md` SHALL hold, before its first section, one line starting ``Skill version: `unstamped` ``. Writing a host's plugin SHALL replace `unstamped` with the first 8 hex digits of the SHA-256 of that host's built text, and change nothing else in it. After that line Claude Code's skill SHALL say to load it again when a hook names another version.

#### Scenario: Stamped (`plugin_write_stamps_the_skill_version`)
- **WHEN** the plugin is written to a home
- **THEN** its `SKILL.md` differs from Claude Code's built text only in the version, which is those 8 digits

#### Scenario: Counted per host (`skill_version_is_counted_per_host`)
- **WHEN** a test builds and stamps both hosts' skills, then does it again with one word changed in Codex's parts
- **THEN** the two versions differ, and only Codex's changes

#### Scenario: In the source (`skill_says_to_load_a_newer_version`)
- **WHEN** a test reads Claude Code's built text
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
- **THEN** the first gets the wait advice and the skill line, and the other two only the skill line; while Keep Questions on Pages is off, a session that owns nothing gets nothing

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

### Requirement: Skill Asks Why You Recommend
The skill SHALL say: a recommended option needs a `why`, or `publish` refuses it with `missing_why`; it says in full sentences why the option beats the others here, what it costs or gives up, and what would change the pick, so the owner can weigh it without reading code; a "Because" fragment or the pros said again is no reason; leave `recommended` off only when there is no clear pick, never to get past the refusal; and give a reason wherever else the agent recommends, an ask's `reason` included.

#### Scenario: Skill states the rule (`skill_asks_why_you_recommend`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `missing_why`, `stray_why`, `Why I Recommend This`, `beats the other options`, `what it costs`, `would change your pick`, `is not a why`, `never to get past the refusal` and `an ask's `reason``

#### Scenario: Examples give reasons (`skill_examples_explain_their_picks`)
- **WHEN** a test reads every recommended option in the example files and in the pages inside `SKILL.md`, and every ask in the decisions example
- **THEN** each option has a `why` of at least two sentences, and each ask a `reason` or a recommended choice with a `why`

#### Scenario: First example publishes (`plugin_skill_first_example_publishes`)
- **WHEN** the skill's first publish command runs as written
- **THEN** it exits 0 at version 1

### Requirement: Skill Covers Rendered Diffs
The skill's Code and Diffs section SHALL say that the owner can switch a Markdown file in a diff to Rendered, that it shows only the lines in the patch, and that agents should therefore make a Markdown file's diff with the whole file as context, within the size limits.

#### Scenario: Skill teaches it (`skill_covers_rendered_diffs`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** its Code and Diffs section holds the words `Rendered` and `git diff -U99999`

### Requirement: Skill Explains Decision Cards
The skill SHALL say: an ask without `choices` is a yes or no, only for a change the agent recommends, named after the change, with `reason` and `ifRejected`; anything else, advice against something included, is an ask with named choices, each with an `effect`, and the pick marked with a `why`; `confirmOnly` is only for confirming facts; and a reason argues only for the button it marks.

#### Scenario: Skill states the rule (`skill_explains_decision_cards`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `ifRejected`, `effect`, `confirmOnly`, `unclear_choice`, `only for a change you recommend`, and `advise against`, and nowhere tells agents to offer Defer

### Requirement: Skill Explains Draft Picks and the Refusal
The skill SHALL say that a draft's `recommend` is `approve` or `skip`, required with its `why` when a page has several, and that a publish that leaves out these or an ask's fields is refused with `unclear_choice`. Its comment table SHALL list an ask's `ifRejected` and `choices` parts.

#### Scenario: Examples show each kind (`skill_decision_and_draft_examples_show_each_kind`, `plugin_skill_examples_publish`)
- **WHEN** the decisions and draft example files are published as written
- **THEN** both succeed, the first holds both kinds of ask, and the second a draft to approve and one to skip

### Requirement: Skill Covers Changing a Page's Type
The skill SHALL say: a next round that needs another kind of page keeps its id and is published with the new `--type`, never under a new id with a note that it moved; checks and work pages can't change, and only the owning session can change a type; the owner's link, comments and earlier answers stay, while live state starts empty and unsent picks go, so change type only when the kind of answer changes; and an unexpected `changed_type_from` means an id was reused by mistake.

#### Scenario: Skill text (`skill_covers_changing_a_pages_type`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `another kind of page`, `Never leave a page that says it moved`, `Checks and work pages can't change type`, `unsent picks` and `changed_type_from`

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

### Requirement: Skill Covers the Cover Frame
The Mock-Ups section SHALL tell agents to list frames in the order they happened and to mark the one the card should show with `cover`, on one frame at most and never in an `image` block; that the full-size view opens on the first frame; and that a new order or cover alone clears no unsent pick.

#### Scenario: Skill teaches the cover (`skill_covers_the_cover_frame`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the Mock-Ups example has an option whose frames are Before and After, in that order, with `cover` on After alone; the section says where `cover` goes and that the view opens on the first frame; and nowhere does it tell agents to list After first

### Requirement: A Hook Without a Host Is Claude Code's
`agent-office hook <event>` SHALL be Claude Code's hook, whatever other host's variables are set, so the installed plugin needs no change. `agent-office hook --host claude-code <event>` SHALL do the same.

#### Scenario: Codex's variables present (`claude_hook_ignores_codex_variables`)
- **WHEN** `agent-office hook stop` runs with an answer held for its stdin session and `CODEX_SESSION_ID`, `CODEX_THREAD_ID` and `CODEX_HOME` set
- **THEN** its output is what it is without them, the session's host is `claude-code`, and its `outer_session` is the `CODEX_SESSION_ID`; without them, its signals have no such field

### Requirement: Skill Source Marks the Host's Parts
`plugin/skills/agent-office/SKILL.md` SHALL be Claude Code's whole text, with each part that another host words differently between `<!-- host:<name> -->` and `<!-- /host -->`. Claude Code's skill SHALL be that file without the markers. A marker that is open, nested, repeated or unknown, and a part missing or unused in another host's file, SHALL fail the build of the text. A requirement about what the skill says holds for Claude Code's built text.

#### Scenario: Only the markers go (`claude_code_skill_is_the_source_without_its_markers`)
- **WHEN** a test builds Claude Code's skill
- **THEN** it equals the source with its markers removed, a marker alone on a line together with that line, and holds neither `<!--` nor `codex` in any case

#### Scenario: Markers that don't match (`skill_build_refuses_a_marker_that_does_not_match`)
- **WHEN** a source has an open, a nested or a repeated part, or a host's file lacks a part, has one the source doesn't, or has text outside its parts
- **THEN** each build fails with an error that names the part, or the text outside one
