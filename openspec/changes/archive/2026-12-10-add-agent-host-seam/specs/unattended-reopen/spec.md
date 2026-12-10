## REMOVED Requirements

### Requirement: A Run Starts Only When the Session Is Closed and Quiet
**Reason**: A missing `sessions` folder read as closed, which failed open (Known Gap). Replaced by the requirement below, which holds the run back instead.
**Migration**: None; the runner now waits with reason `no_session_records` until the folder exists.

## ADDED Requirements

### Requirement: A Run Starts Only When the Session Is Closed, Quiet and On Record
Before a run the runner SHALL ask the agent-host binding whether the session is live and when its record last changed, and SHALL start a run only when it isn't live and its record exists and is 20 s unchanged. When the binding can't find the session's records, the run SHALL be held back with reason `no_session_records` and rechecked after 30 s. For Claude Code the record is its newest transcript, `<records_dir>/projects/*/<session>.jsonl`, and the records are `<records_dir>/sessions/*.json`.

#### Scenario: Live process (`live_session_is_not_reopened`)
- **WHEN** a session file names the session with this test's own pid and its real start time
- **THEN** no run starts

#### Scenario: Own process found (`session_file_with_own_pid_is_live`)
- **WHEN** a session file names the session with this test's pid and the `procStart` that `ps` reports for it
- **THEN** the session is live

#### Scenario: Reused pid (`reused_pid_with_other_start_time_is_not_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` 37 s away from the pid's start time
- **THEN** the session is not live

#### Scenario: Time zone shift (`start_time_off_by_whole_hours_counts_as_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` exactly 1 h away from the pid's start time
- **THEN** the session counts as live

#### Scenario: Rounding (`start_time_a_second_off_counts_as_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` 1 s or 2 s away from the pid's start time
- **THEN** the session counts as live

#### Scenario: Unknown file shape (`session_file_without_session_id_named_by_live_pid_counts_as_live`)
- **WHEN** a session file has no `sessionId` and is named by a live pid, or by the session id (`session_file_without_session_id_named_by_the_session_counts_as_live`)
- **THEN** the session counts as live; the same file under another name, or one naming another session, is passed over

#### Scenario: Unreadable sessions folder (`unreadable_sessions_folder_counts_as_live`)
- **WHEN** the `sessions` folder exists but can't be read
- **THEN** the session counts as live

#### Scenario: No sessions folder (`missing_sessions_folder_holds_the_run_back`)
- **WHEN** the records folder has no `sessions` folder
- **THEN** the liveness check reports no records, so the session doesn't count as closed

#### Scenario: No run without records (`run_waits_while_session_records_are_missing`)
- **WHEN** an eligible answer is held for a closed, quiet session whose records folder has no `sessions` folder, and the folder is then made
- **THEN** no run starts while it is missing, the runner logs `no_session_records`, and the run starts once the folder exists

#### Scenario: Unparseable start time (`unparseable_proc_start_counts_as_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` in another format
- **THEN** the session counts as live

#### Scenario: Busy transcript (`recent_transcript_change_defers_the_run`)
- **WHEN** the transcript changed more recently than the quiet window (20 s; shortened by a test hook)
- **THEN** no run starts until the transcript has been quiet for the whole window

#### Scenario: Several transcripts (`transcript_age_reads_newest_match`)
- **WHEN** two project folders hold a transcript for the session, modified 60 s and 5 s ago
- **THEN** its transcript age is about 5 s

#### Scenario: No transcript (`missing_transcript_means_no_run`)
- **WHEN** no transcript file exists for the session
- **THEN** no run starts


## MODIFIED Requirements

### Requirement: The Run Command
The agent-host binding SHALL build, and the runner SHALL execute, `claude --resume <session> --print --permission-mode dontAsk --allowedTools Bash(agent-office:*)` as an argv list (no shell) in the session's hook-recorded folder, in its own process group, with `PATH` from the session's hooks (or the fallback list) and `CLAUDE_CONFIG_DIR` set only when the session's records folder is not `<user home>/.claude`. Its stdout and stderr SHALL be discarded.

#### Scenario: Command, folder and env (`run_uses_exact_argv_folder_and_env`)
- **WHEN** a run starts with a fake `claude` that records its argv, working folder and environment
- **THEN** the argv is exactly the command above, the folder is the session's, `PATH` is the session's recorded one, and `CLAUDE_CONFIG_DIR` is set for a non-default config dir
