# Design: Add Self-Update

## Context

See `proposal.md` for why. Sources: [`add-release-builds`](../archive/2026-12-06-add-release-builds/) (its D1 owner choices, the version, signing, `service check` and plugin install), the roadmap's Direction section, the main specs `service-lifecycle`, `browser-api`, `browser-ui`, `live-updates`, `agent-socket-api`, `cli`, `claude-code-plugin`, `notifications` and `unattended-reopen`, the install code in `launchd.rs`, the runner in `service/runner.rs`, and the owner's answers on `release-updates-direction`. Nothing here comes from It.

**Shape of the change.** One installer used three ways (CLI, Install Now, automatic), a checker task in the service, two small tables, four browser routes, three agent routes, one event, a second notifier verb, a Settings section and a header notice.

## Goals / Non-Goals

**Goals:**
- The installed app knows when a newer release is out on its channel, within 6 hours or at once on Check Now.
- One click, one command, or nothing at all (Install Automatically) installs it.
- Every check that can stop a bad update runs before the swap, since nothing is rolled back.

**Non-Goals:**
- Rollback or downgrade (fail forward, owner 12/5/2026). Backups are a record only.
- Updating from a public feed without `gh`, delta updates, or a separate updater app.
- Updating agent sessions already open: they pick up the plugin on `/reload-plugins` or restart, as today.

## Plan Corrections (12/11/2026)

A drift review against main 042abe6 found the plan written 12/6/2026 behind the code. These corrections are the planner's, not new product decisions; each is folded into the D-section named.

1. Browser JSON fields are snake_case, as `browser-api` requires everywhere (D6).
2. `installing` is stored in `update_state.installing_json`, set and cleared by committed store writes, so `UpdateChanged` always follows a commit; it is cleared at every start and on every path that doesn't restart (D2, D4).
3. The running version lives in `crates/agent-office/src/version.rs`; `ao_core::updates` takes whether the build is a prerelease or dev build as an argument (D2).
4. The start-up integration check runs only for the installed binary in its own home, through `host::integration_version` (D4 step 8).
5. Out-of-process service tests use debug-only test-hook timings; pure timer logic stays in in-process tests with a paused clock (D3, D5).
6. e2e tests drive the real service with the fake `gh` (`AGENT_OFFICE_TEST_GH`) and fixture release JSON, not a fake-state route (D3).
7. Update notifications use a second helper verb, `post-update`, whose click opens `/settings/updates` through `agent-office open --updates` (D8).
8. Specs in force that this change contradicts get MODIFIED deltas (specs).
9. Test files and names match the repo: `crates/ao-core/tests/db.rs`, `crates/ao-core/tests/updates.rs`, `crates/agent-office/tests/notify.rs`, `api_*` browser tests; bad bodies are 422 `invalid_data` (tasks).
10. Update errors are a separate type in the binary crate with a fixed code, HTTP status and CLI exit code each (D10).
11. Agent routes are plural like the others: `POST /updates/check|settings|install` (D9).
12. `service::run` returns how it stopped, so `service run` can exit 75 (D4 step 7).
13. Web files: `useUpdates` in `web/src/live.ts`, the event in `web/src/types.ts`, the header notice inline in `web/src/App.vue` (D6).
14. `semver` and `sha2` become normal dependencies of `crates/agent-office` (tasks 2, 3).
15. Docs follow AGENTS.md's Keeping Docs Current; recovery text goes in `docs/operations.md`, not the README (D4, tasks 9).
16. Task 0.1's facts were rechecked on 12/11/2026 (tasks 0).

## Decisions

### D1. Owner Choices

Recorded in `add-release-builds` D1 (12/6/2026). Those that shape this change: own updater; private repo through the owner's `gh` login; Notify by default with Install Automatically as a setting; this Mac on Prerelease; self-signed certificate; plugin inside the binary.

**Plan approval (12/6/2026).** The owner approved the M6 plan on the page `add-release-builds-plan` (version v1) with: Q4 automatic installs at any quiet moment; Q5 no native dialog to turn on Install Automatically; Q6 agents may install with `agent-office update` (they can't change the mode). Approval covers implementing this change after `add-release-builds`, and archiving it on its branch once review is clean; every step outside the repo still gets its own yes.

### D2. Settings and State (Schema 9)

Migration `crates/ao-core/src/migrations/0009_updates.sql`, a plain migration (no rebuild, no backup file). 6 is block pages, 7 is `add-agent-host-seam`'s `records_dir` rename and 8 is `add-message-replies`; recheck the number against `origin/main` before merging (AGENTS.md, Migration Numbers).

- `update_setting`, one row: `mode TEXT NOT NULL DEFAULT 'notify'` (`off`, `notify`, `auto`), `channel TEXT` (`stable`, `prerelease`, or NULL), `changed_ms`.
- `update_state`, one row: `last_check_ms`, `last_error` (a code and a one-line detail), `latest_version`, `latest_tag`, `latest_url` (the release page), `notified_version`, `skipped_json` (versions whose preflight failed), `last_install_json` (`{from, to, outcome, ms}`), `installing_json` (`{to, started_ms}` or NULL).

**The running version.** `VERSION` lives in `crates/agent-office/src/version.rs`; `ao-core` doesn't know it. `ao_core::updates` takes `prerelease_build: bool` where it resolves the channel: a NULL channel reads as `prerelease` when the running build is a prerelease or dev build, `stable` otherwise. `crates/agent-office/src/update/mod.rs` computes the flag once with `semver` (a dev build, `0.0.0-dev+<commit>`, has a prerelease part) and the setting carries `channel_picked` (false while NULL).

**Writes and events.** `ao_core::updates` adds `Store` methods that read and write both rows. Each real change runs in one write transaction and emits `Event::UpdateChanged` there, so it goes out only after the commit (`live-updates`); a write that changes nothing sends nothing. Ending an install clears `installing` and records `last_install` in one write, so it sends one event. Two more `Store` methods serve the installer: `Store::last_person_answer_ms()`, the newest `made_ms` of a person-made answer (`made_by_person = 1`; agent-made answers don't count, since the window is about the owner being active; coordinator's call, 12/11/2026), and `Store::vacuum_into(path)`, which runs `VACUUM INTO` on the store's own connection on the store thread, so no second connection opens the database (`service-lifecycle`, Single Writer Store). `Event::UpdateChanged` carries no fields (`{"type": "update_changed"}` on the wire); the UI reloads `GET /api/updates`.

**`installing`.** Set by a committed write when an installer in the service takes `update.lock` (D4), as `{to, started_ms}`, so Settings shows the install for its whole run. Cleared by a committed write on every installer path that doesn't restart. Left set by the restart path (D4 step 7) and cleared at every service start before anything else reads `update_state` (D4 step 8). The CLI's own path (service stopped) never sets it.

An older build refuses schema 9 (the usual rule; fail forward).

### D3. Check

- A service task: first check 2 minutes after start, then every 6 hours, and on Check Now. Mode Off still allows Check Now; the timer doesn't run.
- It runs `gh api -H "Accept: application/vnd.github+json" "repos/<repo>/releases?per_page=50"`, with `<repo>` a build constant (`AGENT_OFFICE_REPO`, default `jedibatman/agent-office`), a 30 s limit, and the `PATH` from the plist (D7). Our code never reads, stores or logs the token; `gh` handles it.
- **Choosing:** drop drafts and releases whose tag isn't `v<semver>` or that lack the tarball asset for this architecture; on Stable drop prereleases; drop a release whose page link doesn't start with `https://github.com/<repo>/releases/`; take the highest semver. It is available when above the running `VERSION` and not in `skipped`.
- **Errors** set `last_error` without clearing what was last found: `gh_missing` (not on `PATH`), `gh_failed` (non-zero exit or past the limit; the first line of stderr, at most 200 characters), `bad_response` (JSON that doesn't parse). A check never fails its route: Check Now answers with the state, error included. No notification for errors; Settings shows them.

**Timings and stand-ins.** `update/config.rs` builds `UpdateConfig::from_vars(get, test_hooks)` the way `RunnerConfig::from_vars` does: with test hooks on (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only; `service::hooks_requested` becomes `pub(crate)`), it reads the positive millisecond counts `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `AGENT_OFFICE_UPDATE_CHECK_MS` and `AGENT_OFFICE_UPDATE_RELOOK_MS`, and the stand-in programs `AGENT_OFFICE_TEST_GH`, `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL`; with them off it reads nothing. Out-of-process tests (`tests/service.rs`, `tests/notify.rs`, `tests/browser_api.rs`, e2e) use these, since a paused tokio clock can't reach another process. Pure timer logic (`check_timer_stops_when_off`, the automatic loop in D5) is tested in-process with a paused clock.

**The fake `gh`.** `crates/agent-office/tests/fixtures/fake-gh.sh` stands in for `gh` in every out-of-process test. `gh api …` prints the file named by `AO_FAKE_GH_RELEASES` (or exits `AO_FAKE_GH_EXIT` with one stderr line when that is set); `gh release download <tag> … --dir <d>` sleeps `AO_FAKE_GH_DOWNLOAD_SLEEP` seconds when set, then copies `$AO_FAKE_GH_ASSETS/<tag>/*` into `<d>`, or exits 1 when that folder is missing; every call appends its argv to `AO_FAKE_GH_LOG` when set. Fixture release lists live in `crates/agent-office/tests/fixtures/releases/` (`available.json`, `none.json`, `bad.json`, the last not JSON).

**The fake `launchctl`.** `AGENT_OFFICE_TEST_LAUNCHCTL` names one program that stands in for both `launchctl` and `lsregister`: under test hooks the update code uses a `Launchctl` that runs it with argv `launchctl <args>` or `lsregister <args>`, and `crates/agent-office/tests/fixtures/fake-launchctl.sh` appends that argv to `AO_FAKE_LAUNCHCTL_LOG` and exits 0. With test hooks on and the stand-in unset, the swap stops with `swap_failed` before replacing anything, so no test ever runs the real tools.

**The fake release.** `fake_release(dir, version, check_exit)` in `crates/agent-office/tests/common/mod.rs` writes `agent-office-<version>-aarch64-apple-darwin.tar.gz` and its `.sha256` into `dir/v<version>/`, in the release-delivery layout (`agent-office-<version>/bin/agent-office`, `agent-office-<version>/notifier/AgentOfficeNotifier.app`), ready for `AO_FAKE_GH_ASSETS`. Its binary is a shell script: `--version` prints the version, `service check` exits `check_exit`, and `service install` appends its argv to a log beside it and exits 0. Nothing in it is signed, so these tests always run with the fake `codesign` (`AGENT_OFFICE_TEST_CODESIGN`); only the ignored `real_codesign_rejects_adhoc_binary` checks a real signature.

### D4. Installer

`crates/agent-office/src/update/install.rs`.

**One at a time.** `<home>/update.lock` is taken with a try-lock for the whole run; a second installer refuses with `update_running` rather than waiting. In the service, taking the lock sets `installing` (D2).

**Who runs it.** The service, whenever it is running: Install Now, automatic installs and `agent-office update` all end up there (the CLI asks over the agent socket, D9). Only when the service isn't running does the CLI run steps 1–4 itself, holding `<home>/service.lock` as `service check` does so no service starts under it and writing the store directly (`skipped`, `last_install`), then write `update-state.json` (step 7's shape) and run the unpacked release's own `bin/agent-office service install`, which is exactly the manual install and also rewrites the plist. So the only installer that can meet an unattended run is the service's, under the hold in step 5. Install Now and `POST /updates/install` refuse early, before downloading, in this order: `update_running` (the lock's try-lock fails), `run_open` (the same open-runs function as step 5), then `nothing_to_install`; before that last test they run a check when none has found a release yet or `--to` is given. Step 5 checks the gate again under the hold.

**Its own task.** Every install in the service runs in a task of its own (`tokio::spawn`, as `RunnerHandle::stop` does); Install Now, the agent route and the automatic loop wait on a `oneshot` for its answer, so a caller that gives up (the CLI at 300 s) or is dropped (axum drops a handler whose client went away) doesn't cancel it. The task holds an install guard whose `Drop` clears `hold_new_runs` and `installing` (with `last_install` in the same write, step outcome or `cancelled`) and frees the lock on every path but the restart, which disarms it; so even an aborted task leaves nothing set. `Drop` can't await, so it queues its store write on the store thread (`StoreHandle::queue`) without waiting for it. A caller that gives up doesn't stop the install, which runs on to its outcome (a restart leaves `installing` set by design, D2).

**Deferrals.** An automatic install held back by an early refusal or by the gate records nothing in `last_install` and sends no event, so the 5-minute re-look doesn't churn the state.

**Tools.** Production runs `/usr/bin/codesign` and `/usr/bin/tar` by absolute path and `gh` from `PATH`. Unit tests use traits (`Gh`, `Codesign`, and the existing `Launchctl`) with fakes. CLI and service tests use the stand-ins of D3 (the fake `gh`, the fake `launchctl`, a fake `codesign`) and the fake release, read only under the test hooks; the CLI's own path builds the same `UpdateConfig`.

**Outcomes.** Every install that gets past the lock, except an automatic install stopped at the step 5 gate (see Deferrals), records `last_install` `{from, to, outcome, ms}`: `installed`, `not_applied`, `swap_failed`, `cancelled` (the install task was aborted), or the D10 code that stopped it.

1. **Download:** remove `<home>/updates/<version>/` if present, then `gh release download <tag> --repo <AGENT_OFFICE_REPO> --pattern <asset> --pattern <asset>.sha256 --dir <home>/updates/<version>/` (120 s limit). `gh` not on `PATH` is `gh_missing`; a non-zero exit or the limit is `download_failed`.
2. **Verify:** the checksum matches (`sha2`, else `checksum_mismatch`); the `tar -tvzf` listing holds only regular files and directories, every path relative and under `agent-office-<version>/`, none containing `..` (else `bad_archive`, before extracting); extract with `tar -xzf`; `codesign --verify --strict -R=<signing::AGENT_OFFICE_REQ>` on the binary and `-R=<signing::NOTIFIER_REQ>` on the notifier (else `signature_mismatch`); the new binary's `--version` prints the expected version (else `wrong_version`). A failure here holds that version back in memory until the next timed check, so automatic mode doesn't download it again every 5 minutes; it isn't set aside for good.
3. **Preflight:** remove `<home>/updates/<version>/check/` if present, `Store::vacuum_into(<home>/updates/<version>/check/agent-office.sqlite)` on the store thread, then `<new> service check --home <that folder>`. A failure (`preflight_failed`) adds the version to `skipped` and stops; an automatic install never tries it again (`agent-office update --to <version>` can).
4. **Record backup:** remove any file of the same name, then `Store::vacuum_into(<home>/backups/agent-office-pre-<version>.sqlite)`; keep the newest 3. On the CLI's own path the CLI holds `service.lock`, so its store connection is the only one. A record only; nothing restores it.
5. **Gate and hold:** set a new runner flag, `hold_new_runs`, separate from `shutting_down` (which ends the candidate loop for good, leaves finishing runs open and changes how processes are signalled). `try_start` checks it where it already checks `shutting_down` and returns a hold-back with a recheck; clearing it wakes the candidate loop. Then copy the slots while holding the runs map lock, let it go, and take each slot's lock in turn, as `shutdown()` does, and check the gate (D5). A run is open when the runs map isn't empty (a run `try_start` has slotted but not yet recorded counts) or `Store::open_runs()` returns any; the store read matters because `/test-hooks/open-run` opens runs with `open_bare_run`, which never touches the map. `try_start` checks the flag again under the map lock. If the gate fails, clear the hold and stop (`run_open`, or for an automatic install, look again later). From here no unattended run can start.
6. **Swap:** swap the notifier first, with `launchd::install_notifier`, and register it again through `Launchctl::register_app`; then copy the new binary to `<home>/bin/agent-office.new` and, last, rename it over `<home>/bin/agent-office` (the running process keeps its open copy), so a failure before the rename leaves the old binary in place. The plugin is not touched here: the running (old) service would write its own embedded plugin and `VERSION`, not the new one's. If a step fails part-way, record `swap_failed`, clear the hold and `installing`, and keep running; the next start runs whatever is on disk (fail forward).
7. **Restart:** write `<home>/update-state.json` `{from, to, started_ms, auto}`, then leave through the service's normal shutdown path (the one a signal takes). `service::run` returns `Result<Stopped, Error>` instead of `Result<(), Error>`, here `Ok(Stopped::UpdateRestart)`, and `run_foreground` in `cli/service.rs` turns that into exit code 75 (a signal still gives 0, an error 1); launchd's KeepAlive starts the new binary within its 10 s throttle. `installing` stays set until the next start. This path can't re-bootstrap its own job, so it never rewrites the plist (D7). If writing the file fails, record `swap_failed`, clear the hold and `installing`, and keep running.
8. **At every start** (`update/start.rs`, called from `service/mod.rs`):
   - On the store thread, right after open runs are closed and before any request, the sweeper or any other reader: clear `installing`; then, if `update-state.json` exists, record `installed` when this build's `VERSION` is its `to`, else `not_applied`, and delete the file. A missing or garbled file records nothing and is deleted. `updates/` keeps the newest 2 version folders.
   - After the notifier starts: post the D8 notice for an automatic install that just succeeded; compare the plist (D7); run the integration check below in the background (serving doesn't wait); start the checker task (D3) and the automatic loop (D5).
   - **Integration check.** It runs only when (a) the running executable, canonicalised, is `<home>/bin/agent-office` canonicalised, so dev `service run`s and test services started from `target/` never touch an installed integration, and (b) `host::integration_version(home)` is `Some(v)` with `v` other than `VERSION`. Then it runs `host::write_integration(home)` and `host::refresh_integration` with the service's `PATH`, logging any warnings: only the new binary carries the new plugin. `host::integration_version(home) -> Option<String>` (None when not installed) is a plain function in `host/mod.rs` that calls `claude_code::plugin::installed_version(home)`, which reads `version` from `<home>/claude-plugin/plugin/.claude-plugin/plugin.json`. Nothing outside `src/host/` may contain the text "claude" in any case, and `host/mod.rs` names the binding only through `claude_code::` paths (`crates/agent-office/tests/seam.rs`), so the update code says "integration" throughout.

A crash-looping new build is not rolled back. Recovery is installing a newer release by hand ([`docs/operations.md`](../../../docs/operations.md)).

### D5. Quiet Moments

The gate, one function in `update/auto.rs` used by every caller (checked under the hold, D4 step 5):

- **Automatic install:** mode is `auto`; a version is available and not held back; the running build isn't a dev build; no unattended run is open (the store or the runs map, as in D4 step 5); and no person-made answer has been made in the last 10 minutes (`Store::last_person_answer_ms`). Otherwise it looks again every 5 minutes, recording nothing.
- **Install Now and `agent-office update`:** only no unattended run open (`run_open` otherwise), since someone asked (planner's call; `agent-office update` can be run by an agent too, plan question Q6).

Open `wait` connections are fine: they reconnect within 30 s, and answers are kept in the database.

**Testing.** The gate and the automatic loop take their inputs (mode, availability, build kind, open runs, last answer time, now) through a small trait, so `auto_install_waits_for_open_run` and `auto_gate_waits_ten_quiet_minutes` run in-process with a paused clock and a fake installer. Every test service is a dev build, so out of process only `auto_install_skips_dev_build` can run, with the D3 timings.

### D6. Browser

- Routes (the paired session and `X-Agent-Office: 1`, like every other route; snake_case fields as `browser-api` requires): `GET /api/updates` → `{version, dev, mode, channel, channel_picked, last_check_ms, last_error, latest: {version, url} | null, available, installing, last_install, plist_outdated}`, where `last_error` is `{code, detail} | null`, `installing` is `{to, started_ms} | null` and `last_install` is `{from, to, outcome, ms} | null`; `POST /api/updates/settings` `{mode?, channel?}` (bad values or unknown fields: 422 `invalid_data`); `POST /api/updates/check` (answers with the same shape as the GET, error included); `POST /api/updates/install` (202 once the lock is taken and the run is under way, or 409 `update_running`, `run_open` or `nothing_to_install` (in that order) before that). Handlers in `service/browser_api.rs`.
- Event `update_changed` over `/api/events`; the UI reloads `/api/updates`.
- **Web files.** `web/src/types.ts`: an `Updates` type and `{ type: 'update_changed' }` in the `Event` union. `web/src/live.ts`: `useUpdates()`, like `useSettings()`, reading `/api/updates` again on `update_changed`. `web/src/api.ts`: the three POST calls. `web/src/router.ts`: `/settings/updates` (name `settings-updates`) shows the Settings view scrolled to its Updates section without moving focus.
- **Settings › Updates** (`web/src/views/Settings.vue`): "Version <v>" (with "development build" for a dev build); Channel, a two-button group Stable / Prerelease; Updates, a three-choice radio group Off / Notify / Install Automatically, with one line of help each; "Last checked <relative time>" or the error; Check Now; when available, "<version> is available", a release link, and Install Now. While installing: "Installing <version>…" and the buttons disabled; the page reconnects on its own when the service comes back.
- **Header notice:** inline in `web/src/App.vue`'s header, using `useUpdates()`: when `available` and mode isn't Off, a compact "Update <version>" link to `/settings/updates`. It appears without moving focus or scrolling (the hard rule).
- Turning on Install Automatically needs no native dialog: it can only install a release signed with the pinned certificate.

### D7. `PATH` in the Plist

`launchd::render_plist` gains a `path` argument and adds `PATH` to `EnvironmentVariables`: install passes the `PATH` `service install` was run with, or `/usr/bin:/bin:/usr/sbin:/sbin` without one. That's how the service finds `gh` and the agent host's program. At start, only for the installed binary (the same test as D4 step 8 (a)), the service renders the plist with its own `PATH` (which launchd took from the plist) and compares it with the file on disk; when they differ, or the plist lacks `PATH`, it sets `plist_outdated` (in memory, shown in Settings as "Run agent-office service install to finish updating") rather than fixing it. Unlike `last_error`, no check clears it. The comparison is a pure function in `launchd.rs`.

### D8. Notifications

The helper (`macos/notifier/main.swift`) today knows one verb, `post <page-id> <title>`, with the "Waiting on you" title built in, and a click runs `agent-office open <page-id>`. It gains a second verb, `post-update <title> <body>`, which posts with the given title and body and marks the notification as an update; a click on one runs `agent-office open --updates` (same CLI and home rules as today), which opens `/settings/updates`. Any other first argument still exits 2.

`service/notify.rs`: the `Notifier` trait gains `post_update(&self, title: &str, body: &str)`. `AppNotifier` runs the helper with argv `post-update <title> <body>`, never through a shell, with the same time limit and exit-code logging (logs say `update` and the version, never other text); `NoNotifier` drops it with the same one warning. The `AGENT_OFFICE_NOTIFIER` stand-in under test hooks records both verbs (the fake already logs any argv). What to post is decided in `update/notice.rs`:

- Notify mode, or auto mode on a dev build (which never installs on its own): "Update available", body "Agent Office <version>", once per version (`notified_version`).
- Automatic install: title "Agent Office updated", body the version, after a successful restart; "Update held back", body "<version> failed its check", when a preflight fails.

The helper ships in the same signed tarball as the binary, and D4 swaps both before the restart, so any build that posts update notices runs beside a helper that knows the verb.

### D9. CLI

`agent-office update [--check] [--channel stable|prerelease] [--to <version>]` in `cli/update.rs`. With the service running, the CLI sends the request over the agent socket. The agent routes are plural like the others (`/pages`, `/answers/claim`, `/pair-codes`), in `service/agent_api.rs`:

- `POST /updates/check` runs a check and answers `{version, latest, available}`.
- `POST /updates/settings` takes only `{channel}`; any other field, `mode` included, is 422 `invalid_data`. Agents can't change the mode, which only the browser sets.
- `POST /updates/install` `{to?}` runs D4 steps 1–5 before it answers, so verify and preflight failures reach the CLI: a refusal or failure as `{code, detail}` (D10), or `{restarting: <to>}`. The CLI allows it 300 s. Only after `restarting` does the CLI wait up to 60 s (`AGENT_OFFICE_TEST_UPDATE_WAIT_MS` in debug builds, like `open`'s `AGENT_OFFICE_TEST_LAUNCH_TIMEOUT_MS`) for `/ping` to answer with the new version, then print the outcome; no answer in time is `restart_timeout`, naming the version it waited for. With the service stopped, the CLI does the work itself (D4) and prints the outcome once the release's `service install` exits 0; the new service records `last_install` when it starts.

`--check` runs a check and prints `{version, latest, available}`; with no flag it installs the available release; `--to <version>` installs that release even when a failed preflight put it in `skipped`, but never one at or below the installed version (the `/ping` version, or `<home>/bin/agent-office --version` when the service is stopped; not the CLI's own build), which is refused as `nothing_to_install`. Prints one JSON line with the outcome; errors go to stderr as `{code, detail}` with the D10 exit code.

`agent-office open --updates` (`cli/open.rs`) opens `http://127.0.0.1:<port>/settings/updates#pair=<code>`; it can't be given with a page id (exit 2).

### D10. Error Codes

`ao_core::Error` has a fixed, exhaustive `code` and `status_for` (`crates/ao-core/src/error.rs`, `service/agent_api.rs`) shared by the store and every route; installer failures aren't store errors. So they get their own type, `update::UpdateError` in `crates/agent-office/src/update/error.rs`, with a `Core(ao_core::Error)` variant for store errors (whose status and code stay `status_for`'s) and one variant per code below. It has `code()`, `status()` and `exit_code()`, answers with the same `{code, detail}` body and logs codes only, like `ApiError`. `run_open` already exists as `ao_core::Error::RunOpen` and is reused through `Core`. State conflicts are 409; a release a guard refused is 422 (the request was fine, the release can't be installed); a tool that failed is 500. Exit codes follow `cli/mod.rs`: 3 for a refusal (4xx), 1 for a failure (5xx), 4 when the service didn't answer.

| Code | HTTP | CLI Exit | Where |
|---|---|---|---|
| `run_open` | 409 | 3 | Gate (D4 step 5; existing `ao_core::Error::RunOpen`) |
| `update_running` | 409 | 3 | Lock (D4) |
| `nothing_to_install` | 409 | 3 | Nothing available, or `--to` at or below the installed version (D9) |
| `invalid_data` | 422 | 3 | Bad settings body (existing `ao_core::Error::InvalidData`) |
| `checksum_mismatch` | 422 | 3 | Verify (D4 step 2) |
| `bad_archive` | 422 | 3 | Verify (D4 step 2) |
| `signature_mismatch` | 422 | 3 | Verify (D4 step 2) |
| `wrong_version` | 422 | 3 | Verify (D4 step 2) |
| `preflight_failed` | 422 | 3 | Preflight (D4 step 3) |
| `gh_missing` | 500 | 1 | Download (D4 step 1) |
| `download_failed` | 500 | 1 | Download (D4 step 1) |
| `restart_timeout` | — | 4 | CLI only: no `/ping` with the new version in time (D9) |

`gh_failed` and `bad_response` are check outcomes kept in `last_error` (D3), never route errors. `swap_failed`, `cancelled`, `installed` and `not_applied` are `last_install` outcomes only.

## Planner's Calls

Decisions this design makes that the owner didn't state; the plan page asks about the ones marked Q.

- Q4: automatic installs run at any quiet moment (no open run, no answer for 10 minutes), not only overnight (D5).
- Q5: turning on Install Automatically needs no native macOS confirmation, unlike unattended reopen (D6).
- Q6: an agent can start an install with `agent-office update` (signed releases only, same guards); agents can't change the mode (D9).
- Install Now and `agent-office update` skip the 10-minute answer window, since someone asked (see Q6) (D5).
- Timings: first check 2 minutes after start, then every 6 hours; re-look every 5 minutes (D3, D5).
- Kept as a record: the newest 3 database copies and 2 downloaded versions (D4).
- A dev build is never replaced automatically; it gets the notice (D5).
- A channel not yet picked follows the running build (D2).

## Global Constraints

- Check interval 6 h; first check 2 min after start; quiet window 10 min; re-look 5 min; `gh api` limit 30 s; download limit 120 s; CLI install request 300 s; restart wait 60 s; backups kept 3; staged versions kept 2; exit code 75 for an update restart.
- Test-hook overrides (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only): `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `AGENT_OFFICE_UPDATE_CHECK_MS`, `AGENT_OFFICE_UPDATE_RELOOK_MS`, `AGENT_OFFICE_TEST_GH`, `AGENT_OFFICE_TEST_CODESIGN`, `AGENT_OFFICE_TEST_LAUNCHCTL`; the CLI's `AGENT_OFFICE_TEST_UPDATE_WAIT_MS` in debug builds.
- Repo slug from the build constant; architecture asset `aarch64-apple-darwin`.
- Never log, store or show the token. No local paths on pages or in the UI (the Settings section shows versions and links only).

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Store | migrations | `0009_updates.sql`, `ao_core::updates` (`Store` methods taking `prerelease_build`), `Store::last_person_answer_ms`, `Store::vacuum_into`, `Event::UpdateChanged` (no fields) |
| 2 Check | `version::VERSION`, store, `Gh` trait, `semver` | `update::config::UpdateConfig`, `update::choose`, `update::check`, checker task, fake `gh` and release fixtures |
| 3 Verify and preflight | `signing`, `service check`, `sha2` | `update::error::UpdateError` (D10), `update::install::{download, verify, preflight, backup}`, `update.lock`, `installing` set and cleared |
| 4 Swap and restart | `host::write_integration`, `host::refresh_integration`, new `host::integration_version` (met by `claude_code::plugin::installed_version`), `launchd::install_notifier`, `Launchctl::register_app`, the runner's hold | `update::install::run`, `update::start` (start-up steps), `update::auto` (gate and loop), `render_plist(home, logs, path)`, `plist_outdated`, `hold_new_runs`, `service::run` → `Stopped`, exit 75, the install task and its guard, the fake `launchctl` and the fake release, agent routes `POST /updates/check`, `/updates/settings`, `/updates/install`, browser `GET /api/updates` |
| 5 CLI | 2–4 | `agent-office update` (`cli/update.rs`) |
| 6 Browser API | 1–4 | `POST /api/updates/settings`, `/api/updates/check`, `/api/updates/install`, `update_changed` on `/api/events` |
| 7 UI | 6 | `Updates` type, `useUpdates`, `/settings/updates`, Settings › Updates, header notice |
| 8 Notifications | 1–4, `notify` | `Notifier::post_update`, helper verb `post-update`, `agent-office open --updates`, `update::notice` |

## Review Focus

- No path where an unsigned, mismatched or failed-preflight build is swapped in.
- No unattended run can open between the gate and the restart; the hold and `installing` are cleared on every path that doesn't restart.
- The lock refuses a second installer; a retry of the same version starts clean.
- Tarball extraction can't write outside its folder (no links, no absolute or `..` paths).
- Restart: the new service clears `installing` and records the outcome exactly once; a missing or garbled `update-state.json` does nothing harmful.
- A dev or test service never rewrites an installed integration or reports an outdated plist.

## Risks / Trade-offs

- **`gh` signed out or missing** stops checks; Settings shows why. No fallback (owner's pick).
- **A bad release that passes every guard** leaves a broken service until a fix is released and installed by hand. The guards (signature, version, migration on a real copy) make this narrow.
- **The service restarts under open agent sessions.** Hooks and `wait` tolerate it today (30 s reconnect); the quiet gate avoids the busy moments.

## Assumptions

- `gh auth token` works from the LaunchAgent (the login keychain is open in the owner's session). Checked live in group 10.
- `VACUUM INTO` on the store's own connection, run on the store thread between other store calls, gives a consistent copy without blocking the service for long (the database is small).

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer (general-purpose subagent) | 7 material, 10 minor across both changes: race between the run gate and the restart; GitVersion repeating versions under its own prerelease tags; docs filter skipping plugin-only merges; CI keychain steps unproven before merge; retries of one version failing; CLI tests not writable as written; planner's calls not marked | All applied: runner hold under the gate, service runs every install (CLI delegates), re-run vs repeated-version guard, paths re-include for plugin/, keychain steps and a local signing proof in 0.4, clean retries, test-hook stand-ins, Planner's Calls sections; minors applied |
| 2 | Same reviewer, confirmation pass | 2 material (reusing the shutdown flag as the run hold; the agent install route undefined and the CLI wait too short), 5 minor | Separate `hold_new_runs` flag and a locked gate; `/update/install` runs steps 1–5 before answering, CLI 300 s then 60 s; tag re-run compares the tag's commit; agents limited to channel, Q6 added; keychain list saved and restored; test wait override |
| 3 | Same reviewer, confirmation pass | 0 material, 3 minor (gate lock wording, a test that wouldn't fail first, a leftover phrase) — "No further material findings" | Minors applied |
| 4 | Drift review vs main 042abe6 (12/11/2026) | 7 material, 11 minor | Plan Corrections (12/11/2026) 1–16 folded in: snake_case fields; stored `installing`; version argument; guarded start-up integration check through `host::integration_version`; test-hook timings and the fake `gh`; `post-update` helper verb and `/settings/updates`; MODIFIED deltas for every spec in force this change contradicts (schema 9 included); real test files and names; `UpdateError` with a code, status and exit table; plural agent routes; exit 75 through `Stopped`; real web files; dependencies; full docs list |
| 5 | Fresh plan reviewer, 12/11/2026 | 8 material, 7 minor | Installs run in their own task behind a drop guard (cancelled callers leave no hold or `installing`); the gate reads `Store::open_runs()` and the runs map; `Store::last_person_answer_ms` (person-made only) and `Store::vacuum_into` in group 1; `GET /api/updates` moved to group 4; "Update available" also in auto mode on a dev build; one `launchctl`/`lsregister` stand-in; `fake_release` helper; refusal order and a check first; one write for clearing `installing` and `last_install`; MODIFIED deltas restored to the text in force and only appended to (Browser Routes and Start-Up Order are at 493 and 495 of the 500-character limit, so they keep their text and gain scenarios, with the new rules in `self-update`); group 5 at T3; notifier swapped before the binary; fake host program on a closed `PATH`; release link prefix; deferred automatic installs record nothing |
| 6 | Same reviewer, confirmation pass | 0 material, 2 minor — No further material findings | Minors applied: the cancelled-caller test now expects the install to run on, only an aborted task clears the hold and `installing` (the guard's `Drop` queues its write without waiting); an automatic install stopped at the step 5 gate records no outcome |
