# Tasks: Add Codex Answers and Waking

Work each group test-first: write the failing tests, see them fail, implement, see them pass, then commit (never signed). Each test is named in a spec scenario or below. See `design.md` for the constraints and interfaces. Needs `serve-several-agent-hosts` merged.

No automated test may start a real `codex` or `claude`, or read the owner's `~/.codex` or `~/.claude`. Use a fake program, a temporary home and `AGENT_OFFICE_HOME`.

Branch review tier: **T3** (the installer path, agent instructions, and a new outside program run by the service). Six reviewers and one verifier, ending "Human approval required".

## 0. Baseline

Review tier: T0 (no code).

- [x] 0.1 Fetch; branch from a `main` that holds `serve-several-agent-hosts`. Check the names under "What This Needs" in `design.md` against the code and correct them there. Test: `openspec validate add-codex-answers-and-waking --strict` passes
- [x] 0.2 Run the Acceptance commands on the untouched branch and record counts and any existing failure under Baseline in `design.md`. In `docs/roadmap.md`, mark the row in progress. Test: `sh scripts/docs/check-links.sh` passes

## 1. Shared Hook Code

Review tier: T2 (timing and concurrency). Claude Code's behaviour must not move.

- [x] 1.1 `crates/agent-office/src/host/delivery.rs`, moved from `host/claude_code/delivery.rs`: `delivery_text` takes a `Limit`. Tests there: `skill_line_stands_alone` moves along; new `limit_measures_as_told` (the same answers under a UTF-16 and a byte limit), `overflow_line_names_the_hosts_take`
- [x] 1.2 `crates/agent-office/src/host/hooks.rs`: the gate, `deliver`, Stop and the context, moved from `host/claude_code/hook.rs`, driven by a `Profile`; `host/claude_code/hook.rs` keeps the profile, the texts and `ABOUT`. Tests: every test in `crates/agent-office/tests/hooks.rs` and `runner.rs` passes with no edit, and `crates/agent-office/tests/seam.rs` passes, so `host/hooks.rs` names no host

## 2. Codex Binding

Review tier: T2 (a new boundary, file locks).

- [x] 2.1 `crates/agent-office/src/host/codex/env.rs`: session id, records folder, the UUID check. `host/codex/mod.rs`: `Codex`, in both lists. Tests in `env.rs`: `codex_session_id_wins_over_thread_id`, `only_a_uuid_is_a_codex_session`; in `host/mod.rs`: `both_host_lists_name_the_same_hosts` passes
- [x] 2.2 `crates/agent-office/src/host/codex/liveness.rs`, using `service::lock::is_held`; `Liveness::Unknown` in `host/mod.rs`, held back like `Open` in `service/runner.rs`. Test in `crates/agent-office/tests/liveness.rs`: `codex_liveness_reads_the_writer_lock`, with another process holding the lock
- [x] 2.3 `crates/agent-office/src/host/codex/hook.rs` (the profile) and `host/mod.rs` (`HookArgs` accepts `[event]` and `["--host", id, event]`, anything else warns and exits 0; `interrupt` is a Codex event only). The `interrupt` hook's test needs 5.1's signal, so do that part of 5.1 first. Tests in new `crates/agent-office/tests/codex_hooks.rs`: `codex_hooks_deliver_held_answers`, `codex_hook_takes_its_id_from_stdin_only`, `codex_hook_ignores_claude_variables`, `codex_hook_fails_open`, `codex_stop_is_quiet_without_a_wait`, `codex_session_start_counts_held_answers`, `codex_helper_hook_keeps_the_turn`, `codex_interrupt_ends_the_turn_quietly`, `codex_budget_counts_bytes`, `codex_records_dir_follows_codex_home` (for the hook); in `hooks.rs`: `claude_hook_ignores_codex_variables`. Before `HookArgs` changes, two more in `hooks.rs`, for what no test noticed when it was broken on purpose in group 1: `helper_signal_has_no_keep_turn` (a Claude Code helper agent's signal), and `stop extra` and `interrupt` as further cases of `hook_unknown_event_exits_0`
- [x] 2.4 `crates/agent-office/src/service/runner.rs`: `HoldBack::NoResume`, code `no_resume`, for a host whose `can_resume` is false. Test in `runner.rs`: `runner_holds_back_a_host_without_resume`, with the setting turned on before the Codex session exists

## 3. The CLI Knows Its Host

Review tier: T2 (exported signatures, exit codes).

- [x] 3.1 Before any code, repeat the test of 12/31/2026 on the versions now installed, both ways round, offline, with scratch `CODEX_HOME` and `CLAUDE_CONFIG_DIR`, a fake model, and hooks that write only the ids in question to a file: each app's hooks get their own id on stdin and see the outer one's variable. That test planted the other app's id by hand, so this time a command of one app really starts the other. Add two more cases it didn't cover: a helper agent's hook, and a chat on a shared Codex server started with a made-up `CLAUDE_CODE_SESSION_ID`. If anything needs a real model turn, ask the owner first. If either direction fails, always refuse instead: drop 3.2 and the lookup in 3.3, and take out cli "Two Hosts Present" (its refusal stays, for every case), session-tracking "Sessions Record the One Outside" and "Which of Two Sessions Is Inside", agent-socket-api "Inner Session Route", and `outer_session` in the scenarios `codex_hook_ignores_claude_variables` and `claude_hook_ignores_codex_variables`. Test: both results are in `design.md`
- [x] 3.2 `crates/ao-core/src/sessions.rs`: `record_signal`'s `outer`, `inner_session`. `crates/agent-office/src/service/agent_api.rs`: `outer_session` on `SignalRequest`, `GET /inner-session`. `crates/agent-office/src/host/hooks.rs`: every signal sends the outer id. Tests in `crates/ao-core/tests/sessions.rs`: `outer_session_follows_every_signal`, `inner_session_covers_every_record`; in `crates/agent-office/tests/service.rs`: `inner_session_over_socket`; `codex_hook_ignores_claude_variables` and `claude_hook_ignores_codex_variables` (2.3) gain their `outer_session` check
- [x] 3.3 `crates/agent-office/src/cli/mod.rs`: `pick_host`, `--host` on `SessionArg`, `Caller`, and the question to the service. Test there: `pick_host_covers_every_case` (a table of each flag with none, one and both variables set)
- [x] 3.4 `crates/agent-office/src/cli/publish.rs`, `take.rs`, `answer.rs`, `reply.rs`, `thread.rs`, `delete.rs`, `wait.rs` (the users of `SessionArg`) and `quiet.rs`: use the caller's host and session; `publish` sends `host` when it isn't `claude-code`; `quiet` leaves out every host's own session. Tests in `crates/agent-office/tests/cli.rs`: `caller_is_the_only_host_present`, `both_hosts_present_picks_the_inner_session`, `both_hosts_present_is_refused_without_a_record`, `both_hosts_present_is_refused_when_records_contradict`, `host_flag_picks_that_hosts_session`, `session_flag_matches_its_host`, `quiet_sessions_leaves_out_each_hosts_own_session` (two hosts, each with a session of its own in the environment: both are left out, not only the first host's); `missing_session_exits_2` and the test common setup clear Codex's variables; `help_text_is_unchanged` gains only the `--host` line and the new `--session` text
- [x] 3.5 `crates/agent-office/src/cli/wait.rs` and `publish.rs`: `wait_not_needed`, `hooks_not_heard`, the unattended refusal; texts in `host/codex/env.rs`. Tests in `crates/agent-office/tests/cli.rs`: `wait_refuses_without_timeout_in_codex`, `publish_warns_when_codex_hooks_are_not_heard`, `publish_is_softer_once_hooks_were_heard`, `publish_never_warns_in_claude_code`, `request_unattended_is_refused_in_codex`; `wait_refuses_without_timeout_when_unattended`, `relative_config_dir_is_made_absolute` and the `quiet_sessions_*` tests pass unchanged
- [x] 3.6 `crates/agent-office/src/service/agent_api.rs`: the quiet sessions route leaves out hosts the service wakes. Test in `crates/agent-office/tests/service.rs`: `quiet_sessions_route_leaves_out_hosts_the_service_wakes`

- [x] 3.7 `crates/agent-office/src/cli/take.rs`: the limit from `HostTools::take_limit`, applied when stdout isn't a regular file (its metadata says so); `more_held`, `answer_too_long`. Tests in `crates/agent-office/tests/cli.rs`: `take_in_codex_stops_before_its_limit`, `take_in_codex_sends_a_long_answer_to_a_file`, `take_in_claude_code_has_no_limit`; `take_defaults_to_max_8` and `take_when_stdout_closed_releases` pass unchanged. Also `take_in_codex_counts_every_byte`, `take_in_codex_releases_when_stdout_closes_halfway`, `take_in_codex_says_when_the_rest_comes_back_later` and `take_command_a_codex_hook_prints_runs`

## 4. Plugins and Skill

Review tier: T3 (written by the installer and at start; instructions agents follow; a file that can't change later).

- [x] 4.1 `codex/hooks-plugin/.codex-plugin/plugin.json` and `codex/hooks-plugin/hooks/hooks.json`, as in Global Constraints. Before freezing them, by hand, with a scratch `CODEX_HOME` and no login (no model runs): build the folder, `codex plugin marketplace add` it, `codex plugin add` both plugins, and check `codex plugin list --json` shows them installed and `config.toml` names them. Record the result in `design.md`. Tests in new `crates/agent-office/tests/codex_plugin.rs`: `codex_hooks_file_names_host_and_limits`, `codex_hooks_plugin_never_changes`
- [x] 4.2 The split, in a commit of its own. `plugin/skills/agent-office/SKILL.md` gets the fifteen pairs of markers and no other change; new `crates/agent-office/src/host/skill.rs`; `host/claude_code/plugin.rs` builds, then stamps. Tests in `host/skill.rs`: `claude_code_skill_is_the_source_without_its_markers`, `skill_build_refuses_a_marker_that_does_not_match`. In this commit only, the first also compares the SHA-256 of the built text with `shasum -a 256` of the file in the parent commit; the next commit drops that line. `skill()` in `crates/agent-office/tests/plugin_files.rs` returns `skill_text()`, and no `skill_*` test changes otherwise; `plugin_write_stamps_the_skill_version` compares with the built text
- [x] 4.3 `codex/skill-parts.md`, sixteen parts, each with its source's hash, from the outline in `design.md` (Group 4), in whole sentences. Tests in `codex_plugin.rs`: `codex_skill_differs_only_in_its_parts`, `codex_skill_names_nothing_of_claude_code`, `codex_skill_covers_waiting_and_waking`, `codex_skill_says_early_to_read_it_in_parts`, `codex_parts_follow_their_source`. Test in `host/skill.rs`: `skill_version_is_counted_per_host`. Read the built text from top to bottom once. `.github/workflows/release.yml`: add `codex/**` beside `plugin/**` in `paths`, since a push that changes only `.md` files elsewhere builds nothing, and add `codex/skill-parts.md` to `workflow_skips_docs_only_push` in `scripts/release/test.sh`
- [x] 4.4 `crates/agent-office/src/host/plugin_files.rs`, moved from `host/claude_code/plugin.rs`, and `host/codex/plugin.rs`, which embeds `codex/`'s files by name, so `build.rs` needn't watch them. Tests: those in `host/claude_code/plugin.rs` and `plugin_files.rs` pass unchanged; new `codex_folder_is_swapped_in_one_step` in `host/codex/plugin.rs` (an earlier copy is replaced whole, and the hooks plugin's bytes are the same before and after)
- [x] 4.5 `crates/agent-office/tests/launchd.rs`: `install_writes_codex_plugins`, and the uninstall test also sweeps `codex-plugins.tmp-<pid>`. `crates/agent-office/tests/service.rs`: `start_writes_missing_codex_plugins`. `install_writes_plugin_at_binary_version` (in `crates/agent-office/src/host/claude_code/plugin.rs`) and `start_rewrites_plugin_when_version_differs` (in `tests/service.rs`) pass unchanged

## 5. Store: One Wake per Batch

Review tier: T2 (concurrency).

- [ ] 5.1 `crates/ao-core/src/sessions.rs`: the signal `interrupt`, `wake_candidates`, `begin_wake`, `cancel_wake`, `sessions_holding`, and the four new fields of `OwnerStatus`. Tests in `crates/ao-core/tests/sessions.rs`: `interrupt_ends_the_turn_until_the_next_signal`, `waiting_since_is_the_latest_of_three_times` (a table: nothing held, each of the three times latest, no wake yet, and none of the new fields in the JSON), `begin_wake_records_only_when_due`, `cancel_wake_restores_the_earlier_time`, `wake_candidates_follow_the_rules` (a table: busy, busy for 40 minutes, interrupted, no signal, open run, nothing held, only a Claimed answer, another host, an older answer already woken, a newer one). In `crates/ao-core/tests/events.rs`: `idle_hook_after_stale_turn_emits_session_changed`, `interrupt_of_an_idle_turn_emits_session_changed`, `start_after_an_interrupt_emits_session_changed` (`SessionChanged` also for a changed stored turn or mark; built with group 2's fixes)

## 6. The Wake Loop

Review tier: T3 (the service runs an outside program that spends the owner's usage).

- [ ] 6.1 `crates/agent-office/src/host/codex/wake.rs`: the program search, the command and the message. Tests there: `wake_uses_exact_argv_and_env`, `wake_refuses_an_id_that_is_not_a_uuid`, `codex_is_found_on_path_then_in_the_usual_places`
- [ ] 6.2 `crates/agent-office/src/service/waker.rs`: the config and the loop. Its 30 s timer runs while `sessions_holding` names any session of a host the service wakes: one held back before, one mid-turn, and one no event led to. It stops when there is none; `service/mod.rs` starts it after the runner and stops it at shutdown. Tests in `waker.rs`: `wake_overrides_need_test_hooks`, `test_hooks_without_wake_program_run_nothing`, `no_wake_once_a_hook_has_claimed`, `unknown_liveness_never_wakes`, `no_wake_while_an_update_holds_runs`, `stuck_since_needs_an_idle_turn_and_two_minutes`
- [ ] 6.3 New `crates/agent-office/tests/fixtures/fake-codex.sh` and `crates/agent-office/tests/wake.rs`, against a real service on a temporary home: `held_answer_wakes_an_idle_open_session`, `answer_after_stops_claim_is_woken`, `busy_session_is_never_woken`, `interrupted_session_is_not_woken`, `closed_session_is_woken_once_opened`, `answers_in_a_row_share_one_wake`, `answers_left_after_a_wake_are_not_woken_again`, `restart_does_not_repeat_a_wake`, `a_new_answer_after_two_minutes_wakes_again`, `wake_carries_no_answer_text`, `wake_runs_in_the_home_folder_with_the_sessions_path`, `hanging_wake_is_killed_and_not_retried`, `failed_wake_is_retried_up_to_three_times`, `missing_program_holds_the_wake_back`, `only_hosts_the_service_wakes_are_woken`. `a_new_answer_after_two_minutes_wakes_again` and the rest use the short times from the test hooks

## 7. Honest Status and Docs

Review tier: T2 for 7.1 and 7.2 (a field's meaning), T1 for the rest.

- [ ] 7.1 `crates/agent-office/src/service/reach.rs`, and `browser_api.rs`'s three owner reads and `agent_api.rs`'s two wait reads use it; `unreachable_since` in `host/claude_code/mod.rs` and `host/codex/mod.rs`; `Waiters::fill` goes; the wake loop sends `ListeningChanged` for a closed session and for a stuck answer. Tests in `crates/agent-office/tests/wake.rs`: `lost_stop_reads_not_listening` (the test sets the row's times in the database before the service starts), `timed_out_wake_reads_not_listening`, `answer_left_by_a_woken_turn_reads_not_listening`. Tests in `reach.rs`: `each_host_answers_for_its_own_sessions` (the same facts, given to each host). Tests in `crates/agent-office/tests/browser_api.rs`: `api_owner_codex_session_follows_its_lock`, `api_owner_interrupted_session_is_not_listening`, `api_owner_unheard_codex_session_is_not_listening`, `closed_session_with_an_answer_sends_listening_changed`; `api_owner_reads_carry_not_listening_since` passes unchanged
- [ ] 7.2 `web/e2e/harness.ts` can hold a Codex lock file, and `web/e2e/agent.spec.ts` gets `session_the_service_wakes_reads_idle_while_open`. In `web/src/agent/indicator.ts` and `AgentDot.vue`, only the comments that say "wait" where any way of waking is meant. Test: it passes, and `git diff origin/main -- web/src` shows comments only
- [ ] 7.3 `docs/decisions/0003-wake-codex-by-queue.md` and its row in `docs/decisions/README.md`: what was tested, D1, D7 to D10, D14, D16 and D19 to D23, and what would reopen it. New `docs/architecture/bindings/agent-host/codex.md`, listed in the contract page. `docs/architecture/bindings/agent-host/README.md`: a host is now woken by the service. "What isn't ready for a second host yet" changed with group 3, because it said commands take their session from the first host. Nothing else there changes, and if something must, say why in `design.md`. `docs/architecture/concepts.md`: the Wake entry, the idle path, and the Session Registry and Change Feed lines that define listening as a connected wait. `flows.md`, `runtime.md` and `README.md`: the wake, the new files, and how a command finds its session when both apps' ids are present. `docs/development.md`, Repo Layout: a row for `codex/`, and how to edit the skill: a rule for both hosts goes outside the markers, and a change inside them is looked at in `codex/skill-parts.md` too, where the new hash goes in. `AGENTS.md`, Conventions: the line that names only the Claude Code plugin also names Codex's two. `docs/architecture/security.md`: the new outside program, what it is given, and that hook trust is the owner's. `docs/architecture/storage.md`: who writes and reads `woken_ms`, and that `outer_session` settles which session a command runs in. Test: `sh scripts/docs/check-links.sh` passes
- [ ] 7.4 `docs/operations.md`: install, trust, update and remove for Codex, "A Codex Session Doesn't Get Its Answers" under Troubleshooting, the `<home>/codex-plugins/` row, and that a sandboxed session can't reach the socket. `docs/guide.md`: what "not listening" means for Codex. `README.md`: Codex is supported, with the by-hand install. Test in `crates/agent-office/tests/codex_plugin.rs`: `operations_gives_codex_install`
- [ ] 7.5 `docs/releases/<version>.md` for the release that will carry this change ([Releasing](../../../docs/operations.md#releasing)); if another change has started that file, add to it. What a Codex session can do now, the by-hand install and trust steps with a full link, the one command to run after each update, what "not listening" means, and that `--host` is there for when one app was started from the other and a command can't tell. Test: `sh scripts/docs/check-links.sh` passes, and the file isn't blank

## 8. Acceptance

- [ ] 8.1 Run and record in `design.md`:
  - `cargo fmt --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test`
  - `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e`
  - `git diff --exit-code origin/main -- plugin/hooks plugin/.claude-plugin plugin/skills/agent-office/examples macos .claude-plugin` (nothing changed there)
  - `sed -E '/^<!-- (host:[a-z-]+|\/host) -->$/d; s/<!-- (host:[a-z-]+|\/host) -->//g' plugin/skills/agent-office/SKILL.md`, compared with `git show origin/main:plugin/skills/agent-office/SKILL.md`, shows no difference
  - `sh scripts/docs/check-links.sh`
  - `openspec validate add-codex-answers-and-waking --strict`
- [ ] 8.2 With the fake `codex` and a scratch home, run the built service for 10 minutes with one Codex session that has an answer held and a free lock. Record that no program ran and the CPU time used. Test: no line in the fake's log
- [ ] 8.3 With the owner, who says yes first, because these use Codex turns and change `~/.codex`. On a build installed the usual way, record each in `design.md`:
  - Remove the stopgap plugin, add both plugins, and trust the hooks in the app, all by hand this once. Note what the screen shows, and what `codex plugin list --json` and the app server's `hooks/list` say afterwards: the next step, Connect Codex, has to read this as connected.
  - The app lists all five hooks, and each runs, with a manifest both at the plugin's root and in `.codex-plugin/`. The app's engine is another build than the one tested by hand. If it lists none, ship `.codex-plugin/` alone. Do this before the release that freezes the plugin.
  - Before trusting: publish, and see `hooks_not_heard` and "Idle, not listening".
  - With the app started from the Dock, a hook's signal arrives.
  - An answer during a turn arrives in it. An answer to an idle session wakes it, 10 of 10 within 15 s, in the app and in the CLI.
  - Three answers in a row cause one wake.
  - Click to another chat for two minutes, answer, and see "not listening"; go back, and the answer arrives within 45 s.
  - Interrupt a turn: the page reads "Idle, not listening" within seconds. Answer, and see no wake; the next message brings the answer.
  - An answer close to each size limit arrives whole, one in plain English and one in multi-byte text (Japanese, say), since our limits count bytes and Codex counts tokens. A 30,000-byte one, which the hooks send to `take`, is written to a file and read to its last line. One just under 9,000 bytes, printed by `take` with no file, is shown whole.
  - In the desktop app, fork a chat, publish from the fork and answer: the answer arrives in the fork, not in the original.
  - Ask for a page without naming the skill: the agent loads it, and reads the file to its last line. Then ask for a rule that stands only in the middle of the file, such as how many frames an image block holds: the answer is right without opening the file again. It publishes a page with a mock-up image, and the picture shows.
  - Resume a session that has an answer held: the agent sees SessionStart's note, and the answer comes with the next message.
  - An answer made late in a turn, with no tool call after it, arrives through Stop: the turn goes on and acts on it.
  - A real helper agent goes on working after its parent has stopped: the parent still reads idle, and an answer wakes it.
  - The agent never starts a wait, and acts on each answer once.
  - A Claude Code session, at the same time, is answered and woken as before.

When this change is archived, make the Purpose line of `openspec/specs/session-wake/spec.md` say "an agent session that is idle but still open" and name both decisions, 0001 and 0003.

After the merge (tracked in the roadmap, not here): update to the next release, run the one refresh command, and check the hooks are still trusted.
