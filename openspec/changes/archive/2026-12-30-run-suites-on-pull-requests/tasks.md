Branch review tier: T3 (the socket's same-user check, installer and updater files, a new workflow, and the sensitive-path list itself). Six reviewers, then the owner's approval.

Groups run in order. The owner answered Q1 to Q4 on 12/30/2026, each as recommended (`design.md`, Owner's Decisions); the steps below follow those answers.

## 1. Same-User Check

Review tier: T3 (who may use the socket).

- [x] 1.1 `crates/agent-office/src/service/auth.rs`: tests first, on the Mac against today's code, with an `Auth` whose user is `own_uid()`, not the helper's fixed 501, which no GitHub runner has. `peer_uid_reads_the_connected_user`: `peer_uid` of one end of a socket pair is `own_uid()`, and `Auth::allows` lets that peer in with the right token. `unreadable_peer_is_refused`: `peer_uid` of a file that isn't a socket is `None`, and the same `Auth` refuses it with the right token. `unconnected_peer_is_refused`: the same for a Unix socket that was never connected. `needs_same_user_and_token`, which refuses another user's id, still passes. Show that the two refusal tests fail when `peer_uid` returns `own_uid()` after a failed read
- [x] 1.2 (Q2) `crates/agent-office/src/service/auth.rs`: `peer_uid` as it is, under `#[cfg(target_os = "macos")]`, and a twin for other systems that reads `SO_PEERCRED`. The twin gives `None` when the call fails, when the length it returns isn't that of `ucred`, and when the user is 4294967295, which is what Linux reports, as a success, for a socket that isn't connected. Tests: the four in 1.1, on both systems; show that `unconnected_peer_is_refused` fails on Linux without the last check; `git diff origin/main` shows no changed line inside the Mac's function

## 2. Rust Suite on Linux

Review tier: T3 (installer and updater files, though the Mac's side doesn't change). "On Linux" here and in group 1 means the container under How to Run It on Linux in `design.md`.

- [x] 2.1 `crates/agent-office/src/launchd.rs`: `quarantined` for macOS only, with a twin that says no. Test: `cargo clippy --all-targets --locked -- -D warnings` compiles on Linux; `install_warns_on_quarantined_app` passes on the Mac
- [x] 2.2 `crates/agent-office/src/service/lock.rs`: a Linux twin of `is_held` that tries a shared lock, with a comment on D6. Tests on Linux: `status_with_lock_and_ping_ok_is_running`, `status_with_lock_and_slow_ping_is_running_slow` and `status_with_lock_but_no_socket_is_never_not_running` in `tests/launchd.rs`
- [x] 2.3 `crates/agent-office/src/update/install.rs`: `TAR` is `/usr/bin/bsdtar` off the Mac. `crates/agent-office/tests/common/mod.rs`: `fake_release` uses `TAR`, and `flock` where there is no `lockf`. Tests on Linux: `update_cli_installs_and_reports_new_version` and `update_refuses_while_run_open` in `tests/cli.rs`, `install_refuses_path_outside_release_folder` in `install.rs`
- [x] 2.4 `crates/agent-office/tests/common/mod.rs`: `http_raw` accepts a reset connection once it has read a reply, which is how Linux ends a request refused before it was read whole. Test on Linux: `error_codes_map_to_http_status` in `tests/service.rs`
- [x] 2.5 `crates/agent-office/tests/liveness.rs`: `shifted` works with GNU `date` too. Tests on Linux: `start_time_a_week_off_is_not_live`, `start_time_a_second_off_counts_as_live`, `start_time_off_by_whole_hours_counts_as_live` and `reused_pid_with_other_start_time_is_not_live`
- [x] 2.6 Ignored off the Mac, each with the tool it needs: `swap_failure_clears_hold_and_keeps_running` and `swap_goes_through_a_checked_copy_across_volumes` in `src/update/install.rs`; `install_removes_its_copy_when_the_app_cannot_be_swapped`, `install_warns_on_quarantined_app`, `plist_carries_install_path`, `plist_has_label_runatload_keepalive_throttle_and_logs` and `menu_plist_has_label_runatload_keepalive_on_failure_and_aqua` in `tests/launchd.rs`; `stamped_notifier_bundle_version_is_the_commit_count`, `unstamped_notifier_bundle_version_is_the_commit_count` and `notifier_stamp_outside_the_repo_fails_only_when_stamped` in `tests/notifier_bundle.rs`. Test: `cargo test --locked` passes on Linux with these 10 ignored beyond the Mac's, and on the Mac with none of them ignored

## 3. Reconnect Message Test

Review tier: T1 (one test).

- [x] 3.1 `crates/agent-office/tests/cli.rs`: `quiet_sessions_prints_one_line_each` checks that `message` starts with the literal `agent-office reconnect for session session-b.`, and no longer calls `reconnect_message` (D9). Show that it fails when `reconnect_message` in `crates/agent-office/src/host/mod.rs` returns an empty string, then put that back

## 4. Pull Request Workflow

Review tier: T3 (a workflow definition).

- [x] 4.1 `scripts/release/test.sh`: one helper that reads the suites from the Tests table, used by `workflow_tests_run_every_suite` and by the new `workflow_pr_runs_every_linux_suite`; `workflow_pr_holds_no_secret`; and a check of the workflow's shape that takes the file's path and refuses anything outside D4's list. Test: `workflow_pr_guard_refuses_a_weaker_check` runs that check on a copy of `pr.yml` for each of these and expects it to fail: `pull_request:` removed; `permissions` removed; `paths-ignore`, `branches` and `types` under `pull_request:`; `pull_request_target`; the job renamed; a second job; `ubuntu-latest`; an empty matrix; `defaults` with a shell that hides failures; `shell` on a step; an `if` on the job; another `if` on a step; `continue-on-error` on the job and on a step; `CI` set in `env`; `|| true` after a suite. It first checks that each copy differs from `pr.yml`, and that the untouched file passes. All the new tests fail while there is no `pr.yml`
- [x] 4.2 (Q4) New `.github/workflows/pr.yml`: `pull_request` and `workflow_dispatch`; one job, `Linux suites`, on `ubuntu-24.04` with a limit of 60 minutes; a newer push cancels the older run; the steps of `test.yml` without the Swift tests, `rust-cache` and pnpm's cache (D10), plus `libarchive-tools`, Playwright's `--with-deps` and the Roboto default (D8). Tests: the three in 4.1; show that `workflow_pr_runs_every_linux_suite` fails with the browser step's command changed
- [x] 4.3 `web/playwright.config.ts`: `forbidOnly: !!process.env.CI`. Show that `CI=true pnpm --dir web e2e` fails at once with a `test.only` added to `web/e2e/theme.spec.ts`, then take that out. Nothing to add for the UI unit tests, which already refuse `only` under `CI`
- [x] 4.4 `web/e2e/comments.spec.ts`: `resize_that_rewraps_the_page_keeps_a_sent_thread_in_sight` is skipped off the Mac, with its reason. Test: `pnpm --dir web e2e` passes on Linux with 1 skipped, and on the Mac with none

## 5. Sensitive Paths

Review tier: T3 (the list itself).

- [x] 5.1 (Q3) `AGENTS.md`: a Sensitive Paths section after Conventions, saying in one line that a change to any of these gets a T3 review, then the list in Q3, one full path per bullet and nothing else in backticks. Test: the review-tier script lists exactly those paths, and over `add-report-charts` (`afd105b0`) and `add-code-blocks` (`24ef89bb`) its rules match `web/src/report/sanitize.ts`

## 6. Docs

Review tier: T0 (docs only).

- [x] 6.1 `docs/development.md`: Repo Layout (`pr.yml`), Prerequisites (what the tests need on Linux; the product stays macOS only), and Tests (what Linux leaves out, the font, `AO_LOAD_LIMIT_MS` in `pr.yml` too, and that a new command goes in the table and both workflows). "Run the tests before you merge" becomes: `Linux suites` runs them on the pull request, but a change to Mac code (`macos/`, or `launchd.rs`, `update/`, `paths.rs`, `auth.rs`, `lock.rs` or `launcher.rs` in the Rust service) still needs the Mac suite before it merges, on your Mac or with `gh workflow run test.yml --ref <branch>`, since nothing else runs the Swift tests and the ten Mac-only Rust tests before its prerelease. Test: `sh scripts/release/test.sh`
- [x] 6.2 `docs/architecture/README.md`: Release tooling names `pr.yml`; the Known Gap on untested prereleases says what is checked before a merge, that it isn't required yet (Q1), and that the Mac-only tests run only by hand or for a stable release. `docs/architecture/flows.md`, Release Pipeline: the same. Test: `sh scripts/docs/check-links.sh`
- [x] 6.3 `docs/architecture/bindings/platform/macos.md`: Agent Channel, Single-Instance Lock, Release Packaging and Release Signature Check, and the notes on `is_held`, the peer check and "the one platform `cfg`", which is no longer the only one. Test: `sh scripts/docs/check-links.sh`
- [x] 6.4 `docs/roadmap.md`: a row for making the check required after ten runs in a row with no false failure (Q1), and this change's own row as in progress. Test: `sh scripts/docs/check-links.sh`

## 7. Acceptance

Record each result in `design.md`, under Validation.

- [x] 7.1 On the Mac, from a fresh checkout, the full suite: `sh scripts/release/test.sh`, `sh scripts/release/notices.sh --check`, `sh scripts/docs/test.sh`, `sh scripts/docs/check-links.sh`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `swift test --package-path macos/notifier`, `pnpm --dir web build`, `typecheck`, `test` and `design:lint`, `cargo build --locked`, `pnpm --dir web e2e`
- [x] 7.2 On Linux, in the container `design.md` describes, every `run:` line of `pr.yml` in order; then the container is removed by its name
- [x] 7.3 With `main` merged in after `feat/require-recommendation-reasons`: 7.1 and the browser suite of 7.2 again
- [x] 7.4 `openspec validate run-suites-on-pull-requests --strict`, and `openspec validate --all --strict` after the archive. The archive commit also moves this change to Done in `docs/roadmap.md`, adds its numbered decisions to `docs/decisions/README.md`, updates the roadmap summary and the links to its folder, and runs `sh scripts/docs/check-links.sh`

After the push (tracked in the pull request, not here): the first run of `Linux suites` on GitHub is green before the merge; its time and any retries go in the pull request. If it fails, see "What Only GitHub Can Prove" in `design.md`. Making it a required check is a separate step with the owner's yes (Q1).
