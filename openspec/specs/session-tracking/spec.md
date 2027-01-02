# session-tracking Specification

## Purpose

What the service knows about each session from its hooks: when it was last heard from, whether a turn is running, and whether a background `wait` is listening for it.

## Requirements

### Requirement: Lifecycle Signals Record Activity
`POST /signals` with `{session, folder, records_dir, signal, keep_turn?}` SHALL insert or update the session's row (folder and records folder updated, `last_seen_ms` and `last_hook_ms` set to now) and set its turn: `prompt`, `step` and `stop_delivered` set it busy; `start` and `stop_idle` set it idle. With `keep_turn: true` the signal SHALL be recorded and the turn left as it was, whatever the signal.

#### Scenario: First hook registers the session (`hook_event_registers_new_session`)
- **WHEN** a `start` signal arrives for a session the store has never seen
- **THEN** the session's row exists with its folder and records folder, and its turn is idle

#### Scenario: Prompt starts a turn (`user_prompt_submit_sets_busy`)
- **WHEN** a `prompt` signal arrives
- **THEN** the session's turn is busy

#### Scenario: Empty stop ends a turn (`stop_idle_sets_idle`)
- **WHEN** a `stop_idle` signal arrives after a `step`
- **THEN** the session's turn is idle

#### Scenario: Compaction mid-turn (`session_start_from_compact_keeps_turn`)
- **WHEN** a `start` signal with `keep_turn: true` arrives while the turn is busy, or a `step` with `keep_turn: true` arrives while it is idle
- **THEN** the turn is unchanged, and the session's `last_hook_ms` is updated (Claude Code's binding sends this for a SessionStart from compaction)

### Requirement: Lifecycle Signals Are Checked
A `signal` that neither Lifecycle Signals Record Activity nor Interrupted Turns names, a bad session id, or a relative `folder` or `records_dir` SHALL be refused with `InvalidData` naming the field (422 `invalid_data` on the socket), writing nothing. A body with a field the route doesn't know, such as `event`, `source` or `config_dir`, SHALL be refused with 422 `invalid_data`.

#### Scenario: Unknown event (`unknown_hook_event_is_refused`)
- **WHEN** a signal named `pre_compact` or `session_start` is parsed
- **THEN** it is refused with `InvalidData{path:"signal"}`

#### Scenario: Bad session or folder in the store (`record_hook_refuses_bad_session_or_relative_folder`)
- **WHEN** a signal carries a session id starting with `-` or a relative folder
- **THEN** it is refused with `InvalidData` naming `session` or `folder`, and no row is written

#### Scenario: Bad fields on the socket (`post_session_hook_refuses_bad_fields`)
- **WHEN** `POST /signals` carries a bad `session`, a relative `folder` or `records_dir`, or an unknown `signal`
- **THEN** it gets 422 `invalid_data` naming that field

### Requirement: Stale Turns Count as Over
A turn SHALL read as idle once more than 30 minutes have passed since the session's last signal, whatever was last recorded.

#### Scenario: Busy turn with no hook for 30 minutes (`busy_turn_without_hook_for_30_min_reads_idle`)
- **WHEN** a session's last signal was a `step` 30 minutes and 1 ms ago
- **THEN** its status reports the turn as idle, while at exactly 30 minutes it still reads busy

### Requirement: Session Status
`GET /sessions/{id}` SHALL return `{id, turn, last_hook_ms, owns_pages, held, waiting, run_open}`: `turn` is `busy` or `idle`, `last_hook_ms` is null for a session seen only through publishing, `owns_pages` is true when it owns at least one page, `held` is its held count, `waiting` is true while at least one `wait` for it is connected, and `run_open` is true while it has an open unattended run. An unknown session SHALL be `NotFound` (404 `not_found` on the socket).

#### Scenario: Status of a publishing session (`session_status_reports_pages_and_held`)
- **WHEN** a session has published a page with one answer held and has sent no hook
- **THEN** its status has `owns_pages: true`, `held: 1`, `last_hook_ms: null`, `turn: "idle"` and `run_open: false`

#### Scenario: Open run reported (`session_status_reports_open_run`)
- **WHEN** a session has an open run
- **THEN** its status has `run_open: true`, and `false` once the run is closed

#### Scenario: Unknown session in the store (`session_status_unknown_is_not_found`)
- **WHEN** the store is asked for the status of a session it has never seen
- **THEN** it returns `NotFound`

#### Scenario: Unknown session on the socket (`get_session_unknown_is_404`)
- **WHEN** a client reads `GET /sessions/{id}` for a session the store has never seen
- **THEN** it gets 404 `not_found`

### Requirement: Connected Waits Are Counted
A `GET /events?session=<id>` subscriber SHALL count as a connected `wait` for that session from when its stream starts until it disconnects. The count SHALL live only in the service's memory: a service restart starts it at zero, and a `wait` that reconnects counts again. The service SHALL also remember since when a session has had no connected wait: the moment its last one disconnected, or the service's start if none has connected since then.

#### Scenario: Subscriber connected (`waiting_counts_events_subscriber_with_session`)
- **WHEN** an `/events?session=` subscriber for a session is connected
- **THEN** the session's status has `waiting: true`

#### Scenario: Subscriber gone (`waiting_drops_when_subscriber_disconnects`)
- **WHEN** that subscriber disconnects (for example, `wait` exits because an answer is held)
- **THEN** the session's status has `waiting: false`

#### Scenario: Service restart (`waiting_is_zero_after_service_restart`)
- **WHEN** the service restarts while no `wait` has reconnected yet
- **THEN** the session's status has `waiting: false`

#### Scenario: Wait reconnects (`waiting_counts_again_after_wait_reconnects`)
- **WHEN** the service restarts while `agent-office wait` runs, and `wait` reconnects
- **THEN** the session's status has `waiting: true` again

#### Scenario: Since when nobody listens (`not_listening_since_is_last_drop_or_start`)
- **WHEN** session A has had no wait since the service started, B has one connected, and C had two that have both disconnected
- **THEN** A reads the service's start time, B reads null, and C reads the time its second wait disconnected

### Requirement: Answers Stay With the Page's Session
A new session id SHALL NOT receive answers held for pages another session owns, even in the same folder (owner decision 12/3/2026, for `/clear`). Republishing the page from the new session takes it over and moves its held answers, as M1's take-over does.

#### Scenario: New session in the same folder (`new_session_in_same_folder_gets_no_old_answers`)
- **WHEN** session A owns a page with an answer held, and session B registers in the same folder and claims
- **THEN** B gets nothing, and the answer is still held for A

### Requirement: Signals Record the Session's PATH
`POST /signals` SHALL accept an optional `path`. One of at most 16 KiB SHALL be stored as the session's `PATH`; a longer or missing one SHALL leave the stored value unchanged.

#### Scenario: PATH recorded (`hook_records_path_up_to_16_kib`)
- **WHEN** a signal carries a `path`, and a later one carries a 17 KiB `path`, and a later one none
- **THEN** the stored `PATH` is the first one throughout

### Requirement: Session Label
Every session SHALL have a display label made from its recorded folder, so the browser can name it without seeing the folder: the label the rule of the session's host gives for that folder, else the folder's last component. Claude Code's rule: when the folder's path has the components `.claude` and `worktrees` in a row followed by a name, the label is the component just before `.claude`.

#### Scenario: Labels from folders (`session_label_from_folder`)
- **WHEN** sessions are recorded with the folders `/u/repos/agent-office`, `/u/repos/agent-office/.claude/worktrees/objective-kare-432a8f`, `/u/repos/agent-office-add-unattended-reopen` and `/`, with Claude Code's rule
- **THEN** their labels are `agent-office`, `agent-office`, `agent-office-add-unattended-reopen` and the first 8 characters of the last session's id (the fallback below)

#### Scenario: Core default and a supplied rule (`session_label_uses_rule_then_last_component`)
- **WHEN** labels are made with no rule, and with a rule that labels one folder `x` and gives nothing for another
- **THEN** with no rule a worktree folder is labelled by its last component; with the rule the first folder is `x` and the second its last component

#### Scenario: Each host's own rule (`label_rule_is_the_sessions_host`)
- **WHEN** two sessions share a folder, one of `host-a`, whose rule labels it `x`, and one of `host-b`, whose rule gives nothing
- **THEN** the first is labelled `x` and the second by the folder's last component

### Requirement: Label Fallback and Length
A folder with no usable component, or a session with no row, SHALL be labelled with the first 8 characters of its id. A label SHALL be at most 64 characters, cut at a character boundary.

#### Scenario: Fallback and cut (`session_label_falls_back_and_is_cut`)
- **WHEN** labels are made for an unknown session id and for a folder whose last component is 100 characters
- **THEN** the first is the id's first 8 characters and the second is that component's first 64 characters

### Requirement: Owner Status for the Browser
The store SHALL report, for a set of session ids, each session's label, its turn with the stale-turn rule applied at the time given, its `last_hook_ms`, `run_open`: whether it has a run with no end time, and `open_label`: the label that the rule of the session's host gives for its stored host reference, or null when there is no reference, no rule, or the rule gives none.

#### Scenario: Stale rule and open run (`owner_status_applies_stale_rule_and_reports_open_run`)
- **WHEN** session A's last signal was a `step` 30 minutes and 1 ms ago and A has an open run, and session B's last signal was a `prompt` 1 minute ago and B has a run that has ended
- **THEN** A reads `turn: idle` and `run_open: true`, and B reads `turn: busy` and `run_open: false`, each with its label and `last_hook_ms`

#### Scenario: Open label from the rule (`owner_status_reports_open_label_from_rule`)
- **WHEN** a rule labels references starting `local_` as `Open`, session A has the reference `local_1`, session B has `other_1`, session C has none, and an unknown session is asked for too
- **THEN** A's `open_label` is `Open` and the other three are null

#### Scenario: Not another host's rule (`open_label_uses_the_sessions_host`)
- **WHEN** sessions of `host-a` and `host-b` both have the reference `local_1`, and only `host-a`'s rule gives a label for it
- **THEN** only the first has an `open_label`

### Requirement: Signals Record the Host Reference
`POST /signals` SHALL accept an optional `host_ref`, the agent host's opaque reference for the session, of 1 to 128 of `A-Za-z0-9_-`, and store it. A signal without one SHALL leave the stored value unchanged, or clear it when the signal changes the session's host. Any other value SHALL be refused with `InvalidData` naming `host_ref`, writing nothing. A signal that changes the stored value SHALL send `SessionChanged`.

#### Scenario: Recorded and kept (`signal_records_and_keeps_host_ref`)
- **WHEN** a signal carries `host_ref: "local_1"`, a later one from the same host carries none, and a later one carries `local_2`
- **THEN** the stored reference is `local_1` after the first two and `local_2` after the third

#### Scenario: Another host (`host_change_clears_the_host_ref`)
- **WHEN** a session of `host-a` has the reference `local_1`, a signal from `host-b` carries none, a later one from `host-b` carries `b_1`, and one from `host-a` then carries `local_2`
- **THEN** the stored reference is none, then `b_1`, then `local_2`, and each of the three signals sends one `SessionChanged`

#### Scenario: Refused (`signal_refuses_bad_host_ref`)
- **WHEN** signals carry an empty reference, one of 129 characters, and ones holding `/`, a space, a quote and a line break
- **THEN** each is refused with `InvalidData{path:"host_ref"}` and no row is written or changed

#### Scenario: Browsers hear of it (`host_ref_change_sends_session_changed`)
- **WHEN** an idle session's `stop_idle` signal carries its first reference, the next `stop_idle` carries the same one, and a `prompt` then carries a new one
- **THEN** the first sends one `SessionChanged` with `idle`, the second none, and the third exactly one, with `busy`

### Requirement: The Page's Host Reference
The store SHALL give the host and the host reference of the session that owns a page: no reference when it has none, neither when the session has no row, and `NotFound` for a page that doesn't exist.

#### Scenario: Owning session (`page_host_ref_reads_the_owning_session`)
- **WHEN** session A (reference `local_1`) publishes a page, session B (no reference) takes it over, and a missing page is asked for
- **THEN** the reference is `local_1`, then none, each with its session's host, and the missing page is `NotFound`

### Requirement: Quiet Session Candidates
The store SHALL list the sessions that could need a reconnect: those with no open run that own a page that is not closed and not of type `work`, or a page of any kind with a Held answer. A `checks` page SHALL count as not closed only while one of its steps is `pending` or `running`.

#### Scenario: Which pages count (`quiet_candidates_need_an_open_page_or_a_held_answer`)
- **WHEN** sessions own, in turn, an open report, only a closed page, a closed page with a Held answer, only an open work page, and an open work page with a Held answer
- **THEN** the first, third and fifth are listed, each with the page that made it qualify, and the other two are not

#### Scenario: Finished checks (`quiet_candidates_leave_out_finished_checks`)
- **WHEN** sessions own, in turn, a checks page with a running step, one with a pending step, one whose steps are all `pass`, `fail` or `skipped`, one with no steps, and a finished one with a Held answer
- **THEN** the first, second and fifth are listed and the other two are not

#### Scenario: Open run (`quiet_candidates_leave_out_an_open_run`)
- **WHEN** a session with an open page has an open run
- **THEN** it is not listed, and it is once the run is closed

### Requirement: Quiet Session Fields
Each quiet session candidate SHALL give the session's `id`, `label`, `turn` with the stale-turn rule applied, `last_hook_ms`, `held` count, `host` (null for an owner with no session row), `host_ref` (null when none), `pages` (the id and title of each page that made it qualify, oldest first) and `ref_moved_on`: whether another session of the same host with the same `host_ref` has a later `last_hook_ms`.

#### Scenario: Shared reference (`quiet_candidates_mark_a_reference_that_moved_on`)
- **WHEN** sessions A and B have the same `host_ref`, B heard from later, and A owns an open page
- **THEN** A is listed with `ref_moved_on: true`, and with `false` once A is the later one

#### Scenario: The same reference in two hosts (`reference_moves_on_only_within_its_host`)
- **WHEN** sessions of `host-a` and `host-b` have the same `host_ref`, the second heard from later, and the first owns an open page
- **THEN** the first is listed with `ref_moved_on: false`, and each listed session carries its `host`

### Requirement: Quiet Session Order
Quiet session candidates SHALL run from the latest `last_hook_ms` to the oldest, sessions with none last. A page owner with no session row SHALL be listed with the fallback label, an idle turn and no reference.

#### Scenario: Order and unknown owners (`quiet_candidates_are_newest_first`)
- **WHEN** three sessions with open pages were heard from at different times and a fourth only published
- **THEN** they are listed newest first with the fourth last, its `last_hook_ms` null and its turn idle

### Requirement: Sessions Record Their Host
Every session SHALL have a host: the id of the agent host that runs it, 1 to 32 of `a-z0-9-`, starting with a letter. A lifecycle signal SHALL set it, whatever was stored. A publish SHALL set it only while the session has never sent a signal. A malformed id SHALL be refused with `InvalidData` naming `host`, writing nothing. A signal that changes the stored host SHALL send `SessionChanged`.

#### Scenario: A signal sets the host (`signal_sets_the_sessions_host`)
- **WHEN** a session published under host `host-a`, and a signal then arrives for it from `host-b`
- **THEN** its host is `host-b`, one `SessionChanged` is sent for the change, and the next signal from `host-b` that changes nothing sends none

#### Scenario: A publish doesn't move it (`publish_keeps_a_signalled_host`)
- **WHEN** a session whose signal recorded `host-a` publishes under `host-b`
- **THEN** its host is still `host-a`, while a session that never sent a signal takes the host of its latest publish

#### Scenario: Refused (`malformed_host_is_refused`)
- **WHEN** a signal and a publish carry an empty host, one of 33 characters, and ones holding a capital, a space, `/` and a leading digit
- **THEN** each is refused with `InvalidData{path:"host"}` and no row is written or changed

### Requirement: Session Ids Are Shared by All Hosts
The session id SHALL stay the only key of a session, whatever its host. Pages, answers and runs SHALL keep naming a session by id alone.

#### Scenario: Two hosts side by side (`two_hosts_keep_their_own_pages_and_answers`)
- **WHEN** session A of `host-a` and session B of `host-b` in the same folder each own a page with an answer held, and each claims
- **THEN** each gets only its own page's answer

### Requirement: A Host the Build Doesn't Know
A session whose stored host isn't built into the running service SHALL keep its pages and answers. It SHALL have the default label, its folder's last component, and a null open label.

#### Scenario: Unknown host (`unknown_host_session_keeps_its_pages_and_default_label`)
- **WHEN** the database holds a session of the host `gone`, with the folder `/u/repos/alpha`, a host reference and a page with an answer held
- **THEN** its owner status reads `alpha` with a null `open_label`, and a claim returns the answer

### Requirement: Interrupted Turns
`POST /signals` SHALL also take the signal `interrupt`, which sets the turn idle and marks the session's last turn as interrupted. Any other signal that sets the turn SHALL clear the mark; one with `keep_turn` SHALL leave both.

#### Scenario: Marked and cleared (`interrupt_ends_the_turn_until_the_next_signal`)
- **WHEN** a busy session sends `interrupt`, then a `step` with `keep_turn`, then a `prompt`
- **THEN** its turn is idle and marked, then the same, then busy with no mark, and `SessionChanged` is sent for the first and the last

### Requirement: Sessions Record the One Outside
Every signal SHALL set the session's `outer_session`: the session id of another host that the hook found in its environment. A signal without one SHALL clear it, and a hook SHALL leave the field out rather than send null. Nothing SHALL read it but the inner session route: not who gets an answer, a wake, a label, a reopen or the browser.

#### Scenario: Set and cleared (`outer_session_follows_every_signal`)
- **WHEN** a session's signals carry an outer id, then the same with `keep_turn`, then none
- **THEN** it is stored, still stored, then empty, and none of the three sends an event for it

### Requirement: Which of Two Sessions Is Inside
Of two sessions, the store SHALL name the one whose `outer_session` is the other, if the other's isn't it and both have sent a signal. Otherwise it SHALL say it can't tell: `contradiction` when each names the other, else `unknown`.

#### Scenario: Every record (`inner_session_covers_every_record`)
- **WHEN** it is asked about pairs where one names the other, each names the other, neither does, one was never heard, one has no row, and the middle and last of a chain of three
- **THEN** it names the inner one for the first and the chain, `contradiction` for the second and `unknown` for the rest, whichever order the ids are given in

### Requirement: The Session's Last Wake
The store SHALL keep the time of each session's last wake, set only together with a check that the session may be woken now, and able to be put back to its earlier value when the wake didn't go out. A signal SHALL leave it unchanged.

#### Scenario: Set once (`begin_wake_records_only_when_due`)
- **WHEN** two wakes are begun at once for a session with one held answer, and one for a session with none
- **THEN** exactly one succeeds, and the second session's time is unchanged

#### Scenario: Put back (`cancel_wake_restores_the_earlier_time`)
- **WHEN** a wake is begun and cancelled, and in another run a second one is begun before the first is cancelled
- **THEN** the first session's time is as before, and the second's is the later wake's
