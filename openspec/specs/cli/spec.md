# cli Specification

## Purpose

The `agent-office` commands that agents and hooks run to publish and delete pages, patch state, submit, take and wait for answers, with JSON-lines output and fixed exit codes.

## Requirements

### Requirement: Context Discovery
The CLI SHALL take the session from `--session`, else from the variable of the agent host it runs under (see Which Host a Command Runs Under), and exit 2 with "no session id" if neither is set. The folder SHALL be the current directory; the records folder is that host's. Requests SHALL use the socket with the token file and a 10 s timeout, from which the `/events` stream SHALL be exempt. `hook` takes its session, folder and 3 s timeout from its host's plugin spec and always exits 0.

#### Scenario: No session (`missing_session_exits_2`)
- **WHEN** a command that needs a session runs with neither `--session` nor any host's session variable
- **THEN** it exits 2 with "no session id"

### Requirement: Session Id and Config Dir Checks
A session id that isn't 1 to 128 characters of `[A-Za-z0-9_-]`, or starts with `-`, SHALL exit 2 with "invalid session id" before any request. A relative records folder from the host's variable (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`) SHALL be made absolute from the current directory before it is sent.

#### Scenario: Bad session id (`bad_session_id_exits_2`)
- **WHEN** a command runs with `--session=--exec=evil`, a session id holding a line break or space, or such an id in the host's session variable
- **THEN** it exits 2 with "invalid session id" and sends nothing

#### Scenario: Relative config dir (`relative_config_dir_is_made_absolute`)
- **WHEN** `publish` runs with a relative `CLAUDE_CONFIG_DIR`
- **THEN** the session's recorded config dir is that path under the current directory

### Requirement: Exit Codes and Output
Every command SHALL write JSON lines with snake_case fields on stdout and exit 0 on success, 1 on a service error (5xx) not covered by another code, 2 on a usage error, 3 when the service refuses (with `{code}` on stderr), and 4 when the service is unreachable. `hook` is exempt: it always exits 0 (see claude-code-plugin).

#### Scenario: Service error (`service_error_exits_1`)
- **WHEN** the service replies with a 5xx error
- **THEN** the command exits 1

#### Scenario: Refused request (`publish_create_only_conflict_exits_3_with_exists`)
- **WHEN** the service refuses a command's request
- **THEN** the command exits 3 and writes `{code}` on stderr

#### Scenario: Timeout may have applied (`timeout_says_the_request_may_have_been_applied`)
- **WHEN** a request gets no reply within 10 s because the store is busy
- **THEN** the command exits 4 with a detail saying there was no reply within 10 s and the request may still have been applied, and the queued request still commits

#### Scenario: Deep input (`deep_input_is_too_large`)
- **WHEN** `--data`, `--state`, `--patch` or `--anchor` input is nested 200 levels deep
- **THEN** the command exits 3 with `{"code": "too_large", "detail": "too_large: depth"}` and sends nothing

#### Scenario: Usage error lists choices (`invalid_type_exits_2_with_choices`)
- **WHEN** `publish` gets an unknown `--type`
- **THEN** it exits 2 and lists the valid types

### Requirement: Publish Command
`agent-office publish --id <id> --type <type> --title <t> --data <file|-> [--state <file>] [--create-only] [--request-unattended]` SHALL publish the page and print `{"id", "version", "took_over_from", "changed_type_from", "url"}` (see Publish Prints the Page Link). `--request-unattended` SHALL request unattended reopen for the published version only; a publish without it SHALL clear any earlier request.

#### Scenario: Prints the version (`publish_prints_version`)
- **WHEN** an agent publishes a new page
- **THEN** it prints the id, version 1, `took_over_from`, `changed_type_from` as `null`, and `url`

#### Scenario: Unattended request is recorded (`publish_request_unattended_records_requested_version`)
- **WHEN** an agent publishes with `--request-unattended`
- **THEN** the page records the published version as the unattended-requested version and reads `unattended_requested: true`

#### Scenario: A plain republish clears it (`publish_without_flag_clears_unattended_request`)
- **WHEN** the agent publishes the same page again without `--request-unattended`
- **THEN** the page reads `unattended_requested: false`

#### Scenario: Create-only conflict (`publish_create_only_conflict_exits_3_with_exists`)
- **WHEN** an agent publishes with `--create-only` to an existing page id
- **THEN** it exits 3 with the `Exists` code

#### Scenario: Type change (`publish_prints_the_type_a_page_changed_from`)
- **WHEN** an agent publishes its options page again with `--type plan`
- **THEN** it prints version 2 with `changed_type_from` `options` and the same `url`

### Requirement: State Command
`agent-office state <id> --patch <file|-> [--if-revision N]` SHALL apply the merge patch and print `{"revision"}`.

#### Scenario: Patch prints the new revision (`state_prints_revision`)
- **WHEN** an agent patches a page's state
- **THEN** it prints the new revision

### Requirement: Answer Command
`agent-office answer <page> --version N [--kind answer|message|comment] --data <file|-> [--anchor <file|->] [--client-id X]` SHALL submit and print `{"id"}`. `--anchor` SHALL be passed through as the comment's anchor (see answers, "Messages and Comments"); `--data -` with `--anchor -` SHALL be a usage error (exit 2). `--client-id` SHALL default to a generated ULID. Answers made this way SHALL never be person-made.

#### Scenario: CLI answers are not person-made (`answer_prints_id_and_is_not_person_made`)
- **WHEN** an agent submits with `agent-office answer`
- **THEN** it prints the answer id and the stored answer is not person-made

#### Scenario: Comment with an anchor (`answer_comment_with_anchor`)
- **WHEN** an agent submits `--kind comment` with `--anchor` to a report page, and one whose anchor names an option to an options page
- **THEN** each stored answer is a comment whose anchor matches, and `take` prints it with that anchor

### Requirement: Take Command
`agent-office take [--max N]` (default 8) SHALL claim, write one JSON line per answer (`{"id", "page", "version", "kind", "data", "anchor", "made_ms", "by_person"}`), flush, then ack with the tokens. If writing fails it SHALL release them. It SHALL renew every 10 s while still writing. Once the write has succeeded it SHALL exit 0 even if the ack fails, reporting the failure on stderr.

#### Scenario: Prints and acks (`answer_then_take_prints_and_acks`)
- **WHEN** an answer is held and `take` runs
- **THEN** it prints the answer once and the answer is Taken

#### Scenario: Default batch size (`take_defaults_to_max_8`)
- **WHEN** ten answers are held and `take` runs without `--max`
- **THEN** it prints and acks eight, and two stay Held

#### Scenario: Ack fails after printing (`take_exits_0_when_ack_fails`)
- **WHEN** `take` has printed its answers and the ack can't complete
- **THEN** it exits 0 and writes `{"code": "ack_failed"}` on stderr

#### Scenario: Stdout closed (`take_when_stdout_closed_releases`)
- **WHEN** `take` cannot write because stdout is closed
- **THEN** it releases the claimed answers, which are Held again

### Requirement: Wait Command
`agent-office wait [--timeout SECS]` SHALL claim nothing. It SHALL subscribe, check the held count, and exit 0 printing `{"held": n}` once n > 0; with no `--timeout` it SHALL wait forever, unless a Wait Refuses requirement applies. On timeout it SHALL exit 0 printing `{"held": 0, "timed_out": true}` if the last held read on a live connection returned 0, or `{"timed_out": true}` if no held read has succeeded yet or it is reconnecting. It SHALL never mark anything taken.

#### Scenario: Already held (`wait_returns_immediately_when_already_held`)
- **WHEN** answers are already held when `wait` starts
- **THEN** it exits 0 at once printing the held count

#### Scenario: New answer (`wait_returns_on_new_answer`)
- **WHEN** an answer becomes held while `wait` runs
- **THEN** it exits 0 printing `{"held": 1}`

#### Scenario: Timeout (`wait_times_out_quietly`)
- **WHEN** no answer is held before the timeout
- **THEN** it exits 0 printing `{"held": 0, "timed_out": true}`

#### Scenario: Timeout while reconnecting (`wait_timeout_during_reconnect_omits_held`)
- **WHEN** the service is killed while `wait` waits, and the timeout fires while it is reconnecting
- **THEN** it exits 0 printing `{"timed_out": true}`, without `held`

#### Scenario: Timeout before any held read (`wait_timeout_before_any_held_read_omits_held`)
- **WHEN** the timeout fires while the first held read is still waiting on a busy store
- **THEN** it exits 0 printing `{"timed_out": true}`, without `held`

#### Scenario: Does not claim (`wait_does_not_claim`)
- **WHEN** `wait` returns because answers are held
- **THEN** those answers are still Held

### Requirement: Wait Survives a Service Restart
If the service restarts while `wait` runs, `wait` SHALL re-read `socket-token`, reconnect for up to 30 s, check the held count again and go on waiting. If it cannot reconnect it SHALL exit 4. Opening `/events` SHALL retry a 401 once with the token read again; a 401 that persists at start SHALL exit 4.

#### Scenario: Restart mid-wait (`wait_survives_service_restart`)
- **WHEN** the service restarts while `wait` is waiting and an answer is then held
- **THEN** `wait` reconnects with the new token and exits 0 printing the held count

#### Scenario: Token refused at start (`wait_retries_401_once_then_exits_4`)
- **WHEN** opening `/events` gets 401, and again after the token is read once more
- **THEN** `wait` exits 4 with `{"code": "unreachable"}`

#### Scenario: Service stays down (`wait_exits_4_when_service_stays_down`)
- **WHEN** the service does not come back within 30 s
- **THEN** `wait` exits 4

### Requirement: Answers Command
`agent-office answers` SHALL print `{"count", "pages", "rewriting"}` for the session: the held count, the ids of the pages with held answers, and the ids of its pages being rewritten.

#### Scenario: Held answers listed (`answers_lists_held_pages`)
- **WHEN** a session has held answers on two pages
- **THEN** `answers` prints the held count and both page ids

#### Scenario: A page being rewritten (`answers_lists_pages_being_rewritten`)
- **WHEN** a session has a page with `rewriting: true` and no held answers
- **THEN** `answers` prints a count of 0 and lists that page under `rewriting`

### Requirement: Open Command
`agent-office open [<page-id>] [--waiting] [--print]` SHALL ask the service for a pairing code over the socket, build `http://127.0.0.1:<port>/#pair=<code>` (or `/pages/<page-id>#pair=<code>`, or with `--waiting` `/waiting#pair=<code>`) with the port from `service.json`, open it in the default browser and print `{"opened": true}`. It SHALL need no session. A page id outside `[a-z0-9-]{1,64}`, or a page id with `--waiting`, SHALL exit 2. The usual exit codes apply.

#### Scenario: Bad page id (`open_bad_page_id_exits_2`)
- **WHEN** `agent-office open 'Bad Id'` runs
- **THEN** it exits 2 and asks the service for nothing

#### Scenario: Service down (`open_exits_4_when_service_unreachable`)
- **WHEN** `agent-office open` runs with no service
- **THEN** it exits 4

#### Scenario: Waiting URL (`open_print_waiting_targets_waiting_view`)
- **WHEN** a debug build runs `agent-office open --waiting --print`
- **THEN** it prints `http://127.0.0.1:<port>/waiting#pair=` followed by a 43-character code

#### Scenario: Not with a page (`open_waiting_with_page_id_exits_2`)
- **WHEN** `agent-office open some-page --waiting` runs
- **THEN** it exits 2 and asks the service for nothing

### Requirement: Print Flag in Debug Builds Only
In debug builds only, `open --print` SHALL launch nothing and print `{"url"}` instead. A release build SHALL have no `--print`, so a live code is never printed where an agent's transcript keeps it.

#### Scenario: Print the pairing URL (`open_print_prints_pairing_url`)
- **WHEN** `agent-office open plan-1 --print` runs against a running service
- **THEN** it prints `{"url": "http://127.0.0.1:<port>/pages/plan-1#pair=<43 characters>"}` and launches nothing

#### Scenario: No print in release (`open_print_is_absent_in_release`)
- **WHEN** a release build runs `agent-office open --print`
- **THEN** it exits 2 as an unknown argument and asks the service for nothing

### Requirement: Pairing URL Never in Process Arguments
`open` SHALL start the browser by running `/usr/bin/osascript -` with `open location "<url>"` written to its stdin, so the code never appears in any process's arguments. A launcher failure SHALL exit 1.

#### Scenario: Code stays off the command line (`open_passes_url_on_stdin_not_argv`)
- **WHEN** `agent-office open` launches the browser, with the launcher replaced by a test double that records its arguments and stdin
- **THEN** the arguments are exactly `-` and the URL is only on stdin

### Requirement: Wait Names Its Session
`agent-office wait` SHALL subscribe to `/events` with its session (`?session=`), so the service counts it as a connected `wait` for that session while it listens. Everything else about `wait` is unchanged.

#### Scenario: Counted while it waits (`wait_subscribes_with_its_session`)
- **WHEN** `wait` is running for a session
- **THEN** its `/events` request carries that session, and the session's status reports `waiting: true`

### Requirement: Delete Command
`agent-office delete <id> [--force]` SHALL delete the page for the session found by Context Discovery and print `{"id", "last_version"}`. `--force` SHALL be sent as `force` and is needed only for work pages. A page id outside `[a-z0-9-]{1,64}` SHALL exit 2 before any request. A refusal (`not_found`, `not_owner`, `protected`, `answers_pending`) SHALL exit 3 with `{code, detail}` on stderr. The command SHALL have no way to discard Held answers.

#### Scenario: Delete prints the last version (`delete_prints_id_and_last_version`)
- **WHEN** an agent publishes a page twice and then runs `agent-office delete <id>`
- **THEN** it prints `{"id": "<id>", "last_version": 2}`, exits 0, and the page is gone

#### Scenario: Held answers refuse the delete (`delete_with_held_answer_exits_3`)
- **WHEN** the page has a Held answer and `agent-office delete <id>` runs
- **THEN** it exits 3 with `answers_pending` on stderr, and after `agent-office take` the same delete succeeds

#### Scenario: Work page needs force (`delete_work_page_without_force_exits_3`)
- **WHEN** `agent-office delete` runs on the session's work page without `--force`, then with it
- **THEN** the first exits 3 with `protected` and the second exits 0

#### Scenario: Bad id (`delete_bad_page_id_exits_2`)
- **WHEN** `agent-office delete 'Bad Id'` runs
- **THEN** it exits 2 and sends nothing

### Requirement: Wait Refuses When Nobody Attends
When the host says nobody attends the session and no `--timeout` is given, `wait` SHALL exit 3 before connecting, writing `{"code": "unattended", "detail"}` on stderr with a detail that says to take, act and end the turn. With `--timeout`, or when the host says nothing or anything else, it SHALL wait as usual. Claude Code says so with `CLAUDE_CODE_SESSION_ATTENDED` set to exactly `0`; Codex has no such sign.

#### Scenario: Unattended session (`wait_refuses_without_timeout_when_unattended`)
- **WHEN** `CLAUDE_CODE_SESSION_ATTENDED` is `0` and `wait` runs without `--timeout`
- **THEN** it exits 3 with code `unattended` on stderr and nothing on stdout, and the session shows no connected wait; with the service stopped it still exits 3, not 4

#### Scenario: A timed wait still runs (`wait_with_timeout_still_waits_when_unattended`)
- **WHEN** `CLAUDE_CODE_SESSION_ATTENDED` is `0` and `wait --timeout 1` runs
- **THEN** it times out as usual, printing `{"held": 0, "timed_out": true}`

### Requirement: Publish Prints the Page Link
`publish`'s `url` SHALL be `http://127.0.0.1:<port>/pages/<id>`, with the port read from `service.json` after the service accepted the publish. If that file can't be read or parsed, `url` SHALL be `null` and the command SHALL still exit 0. It SHALL never hold a pairing code.

#### Scenario: Page link (`publish_prints_page_url`)
- **WHEN** an agent publishes page `p1` while the service listens on port P
- **THEN** `url` is `http://127.0.0.1:P/pages/p1` and contains no `#pair=`

#### Scenario: No service file (`publish_url_is_null_without_service_json`)
- **WHEN** `service.json` is removed while the service runs and an agent publishes
- **THEN** the page is published, `url` is `null`, and the command exits 0

### Requirement: Version Flag and Reported Version
`agent-office --version` SHALL print `agent-office <version>`. The service's `/ping` SHALL answer with `version`, and `service status` SHALL include `version` when the service answered.

#### Scenario: Version flag (`version_flag_prints_version`)
- **WHEN** `agent-office --version` runs
- **THEN** it prints `agent-office ` followed by the build's version and exits 0

#### Scenario: Status shows version (`status_reports_running_version`)
- **WHEN** `service status` runs while the service answers
- **THEN** its JSON includes `version` equal to the running service's version

### Requirement: Service Check
`agent-office service check --home <dir>` SHALL open or create the database in `<dir>`, apply migrations, run SQLite's integrity and foreign key checks, and print `version`, `schema` and `integrity: "ok"`, without starting the service. It SHALL refuse with `already_running` when the service lock in `<dir>` is held, and SHALL exit 1 with `{code, detail}` when any step fails.

#### Scenario: Fresh home (`service_check_migrates_empty_home`)
- **WHEN** `service check` runs on an empty folder
- **THEN** it exits 0 and reports the newest schema version

#### Scenario: Live home refused (`service_check_refuses_locked_home`)
- **WHEN** `service check` runs on a home whose lock a service holds
- **THEN** it exits 1 with `already_running` and the database is untouched

#### Scenario: Newer database (`service_check_refuses_newer_schema`)
- **WHEN** the database's schema is newer than the build
- **THEN** it exits 1 with the schema error

### Requirement: Reply Command
`agent-office reply <page> --to <answer-id> --text <file|-> [--client-id X] [--session S]` SHALL send the session's reply and print `{"id", "thread"}`. The session comes from Context Discovery. `--text` is plain UTF-8 text read from a file or stdin; every `\n` and `\r` at its end is removed, and nothing else (leading text, inner line breaks and trailing spaces before them are kept). `--client-id` SHALL default to a generated ULID; repeating it repeats the reply.

#### Scenario: Reply prints its id and thread (`reply_prints_id_and_thread`)
- **WHEN** the owning session runs `agent-office reply` with a message's id and `"line one\nline two \r\n\n"` on stdin, then runs it again with the same `--client-id`
- **THEN** both print the same `{"id", "thread"}` with the message's id as `thread`, and one reply is stored with the text `"line one\nline two "`

### Requirement: Reply Command Exit Codes
`reply` SHALL exit 2 before any request for a page id outside `[a-z0-9-]{1,64}`, a missing `--to` or `--text`, a `--text` file that can't be read, non-UTF-8 text, or no session id; 3 with `{code, detail}` on stderr when the service refuses (`not_found`, `not_owner`, `invalid_data`, `too_large`, `client_id_reused`); 4 when the service is unreachable; and 1 on a 5xx reply.

#### Scenario: Usage errors (`reply_usage_errors_exit_2`)
- **WHEN** `reply` runs with the page id `Bad Id`, without `--to`, without `--text`, with a `--text` file that doesn't exist, with a `--text` file holding invalid UTF-8, and with no session id
- **THEN** each exits 2 and sends nothing

#### Scenario: Refusals (`reply_refusals_exit_3`)
- **WHEN** `reply` targets a Submit, sends blank text, or runs from a session that doesn't own the page
- **THEN** each exits 3 with `invalid_data`, `invalid_data` and `not_owner` on stderr

### Requirement: Take Shows a Reply-Back's Thread
A reply-back message SHALL reach the agent through `take` like any message, its line unchanged in shape, with its `data` holding `text` and `thread`, so the agent can tie it to the thread's first message.

#### Scenario: Thread in the take line (`take_prints_reply_back_with_its_thread`)
- **WHEN** a person sends a reply-back in a thread and `take` runs
- **THEN** its line holds exactly `id`, `page`, `version`, `kind`, `data`, `anchor`, `made_ms` and `by_person`, with `kind: "message"` and `data` `{text, thread}`

#### Scenario: Wait ignores replies (`wait_ignores_reply_events`)
- **WHEN** `agent-office wait` is waiting for a session and that session replies on one of its pages
- **THEN** `wait` keeps waiting, and returns only when an answer is held for it

### Requirement: Thread Command
`agent-office thread <page> <answer-id> [--session S]` SHALL print the thread one JSON line per entry, in thread order: `{"id", "kind", "by_person", "made_ms", "text"}`, plus `to` on a reply, `anchor` on a comment and `ask` on an Ask. It SHALL change nothing. It SHALL exit 2 before any request for a page id outside `[a-z0-9-]{1,64}`, a missing answer id, or no session id; a refusal exits 3 with `{code, detail}` on stderr, an unreachable service 4, a 5xx 1.

#### Scenario: Read a thread back (`thread_prints_entries_in_order`)
- **WHEN** a message has a reply, a held reply-back and a second reply, and the owning session runs `agent-office thread` with the reply-back's id
- **THEN** it prints four lines in order (the message, the reply, the reply-back, the reply), each in that shape, and the reply-back is still Held

#### Scenario: An Ask read back (`thread_prints_ask_on_an_ask`)
- **WHEN** a person asks about an option, and the owning session replies and runs `agent-office thread` with the comment's id
- **THEN** the first line holds the anchor with its item and `"ask":true`, and the reply's line has neither

#### Scenario: A message with no replies yet (`thread_of_unreplied_message_prints_it_alone`)
- **WHEN** the owning session runs `agent-office thread` on a person-made message nobody has replied to
- **THEN** it prints that message as the only line

#### Scenario: Usage errors (`thread_usage_errors_exit_2`)
- **WHEN** `thread` runs with the page id `Bad Id`, without an answer id, and with no session id
- **THEN** each exits 2 and sends nothing

#### Scenario: Refusals (`thread_refusals_exit_3`)
- **WHEN** `thread` names a Submit, runs from a session that doesn't own the page, or names an unknown page
- **THEN** each exits 3 with `invalid_data`, `not_owner` and `not_found` on stderr

### Requirement: Service Stop Command
`agent-office service stop` SHALL boot the service's LaunchAgent job out and wait up to 5 s for it to unload, printing `{"stopped": true}`, or `{"stopped": false}` when the job wasn't loaded. It SHALL leave the menu job alone. A bootout that fails while the job is loaded SHALL exit 1, and so SHALL a home with no service plist naming it, before any launchctl call.

#### Scenario: Stop (`service_stop_boots_out_and_waits`)
- **WHEN** `launchd::stop` runs with a fake `Launchctl` whose service job is loaded and unloads after two polls
- **THEN** it booted out the service's label only, polled until unloaded, and reports stopped

#### Scenario: Printed (`service_stop_prints_stopped`)
- **WHEN** `agent-office service stop` runs with the `launchctl` stand-in reporting the job loaded, then unloaded
- **THEN** it prints `{"stopped": true}` and exits 0

#### Scenario: Bootout fails (`service_stop_bootout_failure_exits_1`)
- **WHEN** the stand-in fails the bootout while the job is loaded
- **THEN** it exits 1

#### Scenario: Not loaded (`service_stop_when_not_loaded_reports_false`)
- **WHEN** the job isn't loaded
- **THEN** it reports not stopped, calls no bootout and succeeds

#### Scenario: Another home (`service_stop_refuses_another_home`)
- **WHEN** there is no service plist, or it names another home
- **THEN** `launchd::stop` fails naming `agent-office service install` and calls no launchctl verb

### Requirement: Service Start Command
`agent-office service start` SHALL bootstrap the service plist when the service job isn't loaded and `kickstart` it when it is; then load the menu job when needed and `kickstart` it without `-k`; then wait up to 15 s for `/ping`, printing `{"state": "running", "version"}`. A missing service plist (detail: run `agent-office service install`) or a failed service launchctl call SHALL exit 1; a failed menu-job call SHALL only warn on stderr; no `/ping` answer in time SHALL exit 4.

#### Scenario: Unloaded (`service_start_bootstraps_when_unloaded`)
- **WHEN** `launchd::start` runs with the service job not loaded
- **THEN** the service plist is bootstrapped and not kickstarted

#### Scenario: Loaded (`service_start_kickstarts_when_loaded`)
- **WHEN** the service job is loaded
- **THEN** it is kickstarted and not bootstrapped

#### Scenario: Menu brought back (`service_start_loads_and_kickstarts_menu`)
- **WHEN** the menu job is loaded but not running after a Quit
- **THEN** it is kickstarted without kill

#### Scenario: Not installed (`service_start_without_plist_exits_1`)
- **WHEN** no service plist exists
- **THEN** the command exits 1 naming `agent-office service install` and calls no launchctl verb

#### Scenario: Printed (`service_start_prints_running_version`)
- **WHEN** `agent-office service start` runs against a running test service with the stand-in
- **THEN** it prints `{"state": "running", "version"}` with the service's version and exits 0

#### Scenario: No answer (`service_start_ping_timeout_exits_4`)
- **WHEN** no service answers `/ping` within the wait (shortened under test hooks)
- **THEN** it exits 4

### Requirement: Menu Command
`agent-office menu` SHALL load the menu job when it isn't loaded and `kickstart` it without `-k`, so a running menu is left alone, and print `{"menu": "started"}`. A bootstrap that fails while the job is then loaded SHALL count as loaded. A home with no service plist naming it SHALL exit 1 (detail: run `agent-office service install`), writing and running nothing.

#### Scenario: Menu (`menu_command_loads_and_kickstarts_without_kill`)
- **WHEN** `launchd::start_menu` runs with the menu job loaded, and again with it not loaded
- **THEN** the first kickstarts without kill; the second bootstraps then kickstarts

#### Scenario: Printed (`menu_command_prints_started`)
- **WHEN** `agent-office menu` runs with the stand-in
- **THEN** it prints `{"menu": "started"}` and exits 0

#### Scenario: Another home (`menu_command_refuses_another_home`)
- **WHEN** `agent-office menu` runs while the service plist names another home
- **THEN** it exits 1 naming `agent-office service install`, the stand-in records no call, and the menu plist is untouched

#### Scenario: Loaded meanwhile (`menu_command_tolerates_a_concurrent_bootstrap`)
- **WHEN** the stand-in fails the menu's bootstrap and then reports the job loaded
- **THEN** it kickstarts the menu, prints `{"menu": "started"}` and exits 0

### Requirement: Asset Command
`agent-office asset add <FILE|->` SHALL read the file, or stdin for `-`, send its bytes to `POST /assets` and print the reply as one JSON line, `{"asset", "media_type", "width", "height", "bytes", "existing"}`. It needs no session. A file that can't be read SHALL be a usage error (exit 2) naming the argument, never its contents; a file over 2 MiB SHALL exit 3 with `too_large` without being sent; a refusal SHALL exit 3 with `{code}` on stderr, as Exit Codes and Output says.

#### Scenario: Add prints the id (`asset_add_prints_the_id`)
- **WHEN** an agent runs `agent-office asset add mock.png` on a 300 by 200 PNG, then pipes the same file to `agent-office asset add -`
- **THEN** both exit 0 and print the file's SHA-256, `image/png`, its sides and size, the second with `existing: true`

#### Scenario: Refused or unreadable (`asset_add_refusals_exit_codes`)
- **WHEN** `asset add` is given a missing file, a text file, and a 3 MiB file
- **THEN** it exits 2 naming the argument, exits 3 with `{"code": "invalid_data"}` on stderr, and exits 3 with `{"code": "too_large"}` without contacting the service

#### Scenario: Upload, then publish (`asset_add_then_publish_options_with_mockups`)
- **WHEN** an agent adds two PNGs, publishes an options page whose two options each name one of them with `alt`, and then publishes a version naming a third id it never added
- **THEN** the first publish exits 0 at version 1, and the second exits 3 with `invalid_data` and a detail naming `questions[0].options[0].images[0].asset`

### Requirement: Quiet Sessions Command
`agent-office quiet-sessions` SHALL print one JSON line per quiet session, in the service's order: `{"id", "label", "turn", "last_hook_ms", "held", "pages", "send_to", "message", "reason"}`. It SHALL read the list and leave out the session it runs in; when any are left it SHALL read again after 5 s and print only the sessions in both reads, as the second gave them. With none it SHALL print nothing and exit 0. It SHALL send nothing and change nothing.

#### Scenario: Quiet session printed (`quiet_sessions_prints_one_line_each`)
- **WHEN** a session with a desktop id owns an open page and has no `wait`
- **THEN** one line names it, its page, its address in `send_to` and its `message`, with `reason` null

#### Scenario: Back within 5 s (`quiet_sessions_drops_one_that_starts_listening`)
- **WHEN** one of two quiet sessions connects a `wait` between the two reads
- **THEN** only the other is printed

#### Scenario: Nothing quiet (`quiet_sessions_prints_nothing_when_all_listen`)
- **WHEN** every session with an open page has a `wait` connected
- **THEN** it prints nothing and exits 0 after one read

#### Scenario: The caller (`quiet_sessions_leaves_out_the_caller`)
- **WHEN** the only quiet session is the one named by a host's session variable
- **THEN** it prints nothing after one read

#### Scenario: No session of its own (`quiet_sessions_runs_without_a_session_id`)
- **WHEN** it runs with no host's session variable set and one session is quiet
- **THEN** that session is printed and the exit code is 0

### Requirement: Quiet Sessions Needs Both Reads
When either read fails, `agent-office quiet-sessions` SHALL print no session and exit with the code any command gives for that failure.

#### Scenario: Service gone between the reads (`quiet_sessions_prints_nothing_when_the_second_read_fails`)
- **WHEN** the service stops after the first read found a quiet session
- **THEN** nothing is printed on stdout and the exit code is 4

### Requirement: Quiet Sessions Say When They Can't Be Messaged
A line SHALL have `send_to` and `message` null and a `reason` when the session can't be messaged: `no_address` when it has no `host_ref`, or its host's binding gives no address for it, else `moved_on` when `ref_moved_on` is true. Otherwise `reason` SHALL be null and both others set.

#### Scenario: Reasons (`quiet_sessions_give_a_reason_without_an_address`)
- **WHEN** three quiet sessions have no reference, a reference not in the host's form, and one a later session also has
- **THEN** their reasons are `no_address`, `no_address` and `moved_on`, each with `send_to` and `message` null

#### Scenario: Each host's own address (`quiet_session_line_uses_its_own_host`)
- **WHEN** lines are made for two quiet sessions with the same desktop reference, one of a host that gives it an address and one of a host that gives none
- **THEN** the first has `send_to` and `message` set and the second has the reason `no_address`

### Requirement: Which Host a Command Runs Under
Commands that need a session SHALL take `--host <id>`. The host SHALL be the one `--host` names; else the one whose session variable equals `--session`; else the only one whose variable is set; else, with `--session`, Claude Code; else the one the service names (Two Hosts Present). An unknown `--host` SHALL exit 2 listing the known ones.

#### Scenario: One host (`caller_is_the_only_host_present`)
- **WHEN** `publish` runs with only Claude Code's session variable set, and then with only Codex's
- **THEN** the sessions' hosts are `claude-code` and `codex`, and the first request has no `host` field

#### Scenario: The flag settles it (`host_flag_picks_that_hosts_session`)
- **WHEN** both variables are set and `publish` runs with `--host codex`, then with `--host claude-code`
- **THEN** each page belongs to that host's session, with that host's records folder, and the service isn't asked which is inside

#### Scenario: A session given by hand (`session_flag_matches_its_host`)
- **WHEN** both variables are set and `take` and `publish` run with `--session` equal to the Codex id, and with an id neither names
- **THEN** none is refused; the first page's session is `codex` and the second's `claude-code`

### Requirement: Two Hosts Present
When several hosts' session variables are set and neither flag settles it, a command that needs a session SHALL ask the service which session is inside the other, and run as that one. When the service can't tell, the command SHALL exit 2, naming the hosts found and `--host`, and write and take nothing.

#### Scenario: Either way round (`both_hosts_present_picks_the_inner_session`)
- **WHEN** a Codex hook has run with Claude Code's session variable set, and each of `publish`, `take`, `answers`, `reply`, `thread`, `delete` and `wait --timeout 1` then runs with both set, and in another run the same the other way round
- **THEN** each acts for the Codex session in the first, and for the Claude Code session in the second

#### Scenario: No record (`both_hosts_present_is_refused_without_a_record`)
- **WHEN** the same commands run with both variables set and no hook ever heard, and with only one of the two sessions heard
- **THEN** each exits 2 naming `claude-code`, `codex` and `--host`, and nothing is written or taken

#### Scenario: Each names the other (`both_hosts_present_is_refused_when_records_contradict`)
- **WHEN** each session's last hook saw the other's id, and `publish` runs with both set; then the Codex session's next hook sees none, and it runs again
- **THEN** the first exits 2, and the second acts for the Claude Code session

### Requirement: Wait Refuses Where It Can't Wake
In a host the service wakes, `wait` without `--timeout` SHALL exit 3 before connecting, writing `{"code": "wait_not_needed", "detail"}` on stderr with a detail that says to end the turn and that agent-office wakes the session. With `--timeout` it SHALL wait as usual.

#### Scenario: In Codex (`wait_refuses_without_timeout_in_codex`)
- **WHEN** `wait` runs in Codex with no `--timeout`, with the service running and with it stopped, and then with `--timeout 1`
- **THEN** the first two exit 3 with `wait_not_needed` and the third times out as usual

### Requirement: Publish Says When Hooks Aren't Heard
After a publish from a host the service wakes, the CLI SHALL read the session's status. When its hooks have never been heard or its turn reads idle, it SHALL write `{"code": "hooks_not_heard", "detail"}` on stderr and still exit 0. A failed read SHALL say nothing.

#### Scenario: Not trusted (`publish_warns_when_codex_hooks_are_not_heard`)
- **WHEN** a Codex session that never sent a signal publishes, and one whose turn is busy does
- **THEN** both print the usual line and exit 0, and only the first writes `hooks_not_heard`, whose detail says that answers can't reach it until the owner trusts the hooks, where to do that, and to use `take` until then

#### Scenario: Heard before (`publish_is_softer_once_hooks_were_heard`)
- **WHEN** a Codex session publishes whose last signal was `stop_idle`, and one whose busy turn was last heard 31 minutes ago
- **THEN** each writes `hooks_not_heard` with a detail that says the hooks may have stopped, names two harmless causes (a command of over 30 minutes, a helper agent whose parent has stopped) and doesn't say they aren't trusted

#### Scenario: Claude Code (`publish_never_warns_in_claude_code`)
- **WHEN** a Claude Code session that never sent a signal publishes
- **THEN** stderr is empty and only the publish request is sent

### Requirement: Take Stays Within What the Host Shows
In a host that cuts long command output, `take` SHALL print at most 9,000 bytes unless stdout is a regular file: whole lines from the first answer on, with the rest released and `{"code": "more_held", "detail"}` on stderr. When the first line alone is longer, it SHALL take nothing and exit 3 with `answer_too_long` and a detail that gives the command writing to a file. Codex is such a host; Claude Code is not.

#### Scenario: Several answers (`take_in_codex_stops_before_its_limit`)
- **WHEN** three answers whose lines are 4,000 bytes each are held and `take --host codex` writes to a pipe, twice
- **THEN** the first prints two whole lines and writes `more_held`, the third answer is Held, and the second prints it

#### Scenario: The reader goes away (`take_in_codex_releases_when_stdout_closes_halfway`)
- **WHEN** three answers whose lines are 4,450 bytes each are held, and stdout closes after some of the output of `take --host codex`
- **THEN** it exits 1 and all three are Held

#### Scenario: One long answer (`take_in_codex_sends_a_long_answer_to_a_file`)
- **WHEN** an answer whose line is 30,000 bytes is held and `take --host codex` writes to a pipe, then to a file
- **THEN** the first prints nothing, exits 3 with `answer_too_long` and leaves it Held, and the second writes it whole and it is Taken

#### Scenario: Claude Code (`take_in_claude_code_has_no_limit`)
- **WHEN** the same long answer is held for a Claude Code session and `take` writes to a pipe
- **THEN** it is printed whole and Taken

### Requirement: No Unattended Request Where It Can't Run
`publish --request-unattended` in a host whose sessions can't be reopened SHALL exit 2 saying so, and send nothing.

#### Scenario: In Codex (`request_unattended_is_refused_in_codex`)
- **WHEN** a Codex session publishes with `--request-unattended`
- **THEN** it exits 2, and the page doesn't exist
