# Design: Add Self-Update

## Context

See `proposal.md` for why. Sources: the approved design, [`add-release-builds`](../archive/2026-12-06-add-release-builds/) (its D1 owner choices, the version, signing, `service check` and plugin install), the main specs `service-lifecycle`, `browser-api`, `browser-ui`, `notifications` and `unattended-reopen`, the install code in `launchd.rs`, the runner in `service/runner.rs`, and the owner's answers on `release-updates-direction`. Nothing here comes from It.

**Shape of the change.** One installer used three ways (CLI, Install Now, automatic), a checker task in the service, two small tables, four browser routes, one event, a Settings section and a header notice.

## Goals / Non-Goals

**Goals:**
- The installed app knows when a newer release is out on its channel, within 6 hours or at once on Check Now.
- One click, one command, or nothing at all (Install Automatically) installs it.
- Every check that can stop a bad update runs before the swap, since nothing is rolled back.

**Non-Goals:**
- Rollback or downgrade (fail forward, owner 12/5/2026). Backups are a record only.
- Updating from a public feed without `gh`, delta updates, or a separate updater app.
- Updating Claude Code sessions already open: they pick up the plugin on `/reload-plugins` or restart, as today.

## Decisions

### D1. Owner Choices

Recorded in `add-release-builds` D1 (12/6/2026). Those that shape this change: own updater; private repo through the owner's `gh` login; Notify by default with Install Automatically as a setting; this Mac on Prerelease; self-signed certificate; plugin inside the binary.

**Plan approval (12/6/2026).** The owner approved the M6 plan on the page `add-release-builds-plan` (version v1) with: Q4 automatic installs at any quiet moment; Q5 no native dialog to turn on Install Automatically; Q6 agents may install with `agent-office update` (they can't change the mode). Approval covers implementing this change after `add-release-builds`, and archiving it on its branch once review is clean; every step outside the repo still gets its own yes.

### D2. Settings and State (Schema 9)

Migration `0009_updates.sql` (6 is block pages, 7 is `add-agent-host-seam`'s `records_dir` rename and 8 is `add-message-replies`; recheck the number against `origin/main` before merging):

- `update_setting`, one row: `mode TEXT NOT NULL DEFAULT 'notify'` (`off`, `notify`, `auto`), `channel TEXT` (`stable`, `prerelease`, or NULL), `changed_ms`.
- `update_state`, one row: `last_check_ms`, `last_error` (a code and a one-line detail), `latest_version`, `latest_tag`, `latest_url` (the release page), `notified_version`, `skipped_json` (versions whose preflight failed), `last_install_json` (`{from, to, outcome, ms}`).

A NULL channel means "not picked yet" and reads as `prerelease` when the running build is a prerelease or dev build, `stable` otherwise. `ao_core::updates` reads and writes both rows and sends `UpdateChanged` on every real change. An older build refuses schema 9 (the usual rule; fail forward).

### D3. Check

- A service task: first check 2 minutes after start, then every 6 hours, and on Check Now. Mode Off still allows Check Now; the timer doesn't run.
- It runs `gh api -H "Accept: application/vnd.github+json" "repos/<repo>/releases?per_page=50"`, with `<repo>` a build constant (`AGENT_OFFICE_REPO`, default `jedibatman/agent-office`), a 30 s limit, and the `PATH` from the plist (D7). Our code never reads, stores or logs the token; `gh` handles it.
- **Choosing:** drop drafts and releases whose tag isn't `v<semver>` or that lack the tarball asset for this architecture; on Stable drop prereleases; take the highest semver. It is available when above the running `VERSION` and not in `skipped`.
- **Errors** set `last_error` without clearing what was last found: `gh_missing` (not on `PATH`), `gh_failed` (non-zero exit; the first line of stderr, at most 200 characters), `bad_response` (JSON that doesn't parse). No notification for errors; Settings shows them.

### D4. Installer

`crates/agent-office/src/update/install.rs`.

**One at a time.** `<home>/update.lock` is taken with a try-lock for the whole run; a second installer refuses with `update_running` (409 in the browser, exit 3 on the CLI) rather than waiting.

**Who runs it.** The service, whenever it is running: Install Now, automatic installs and `agent-office update` all end up there (the CLI asks over the agent socket, D9). Only when the service isn't running does the CLI run steps 1–4 itself and then the unpacked release's own `bin/agent-office service install`, which is exactly the manual install and also rewrites the plist. So the only installer that can meet an unattended run is the service's, under the hold in step 5.

**Tools.** Production runs `/usr/bin/codesign` and `/usr/bin/tar` by absolute path and `gh` from `PATH`. Unit tests use traits with fakes. CLI and service tests use stand-in programs named by `AGENT_OFFICE_TEST_GH`, `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL`, read only with `AGENT_OFFICE_TEST_HOOKS=1` in debug builds, as `notify.rs` reads its test hooks today.

1. **Download:** remove `<home>/updates/<version>/` if present, then `gh release download <tag> --repo <AGENT_OFFICE_REPO> --pattern <asset> --pattern <asset>.sha256 --dir <home>/updates/<version>/` (120 s limit).
2. **Verify:** the checksum matches; the `tar -tvzf` listing holds only regular files and directories, every path relative and under `agent-office-<version>/`, none containing `..`; extract with `tar -xzf`; `codesign --verify --strict -R=<signing::AGENT_OFFICE_REQ>` on the binary and `-R=<signing::NOTIFIER_REQ>` on the notifier; the new binary's `--version` prints the expected version. A failure here holds that version back in memory until the next timed check, so automatic mode doesn't download it again every 5 minutes; it isn't set aside for good.
3. **Preflight:** remove `<home>/updates/<version>/check/` if present, `VACUUM INTO <home>/updates/<version>/check/agent-office.sqlite` from the live database, then `<new> service check --home <that folder>`. A failure adds the version to `skipped`, records `last_install`, and stops; an automatic install never tries it again (`agent-office update --to <version>` can).
4. **Record backup:** remove any file of the same name, then `VACUUM INTO <home>/backups/agent-office-pre-<version>.sqlite`; keep the newest 3. A record only; nothing restores it.
5. **Gate and hold:** set a new runner flag, `hold_new_runs`, separate from `shutting_down` (which ends the candidate loop for good, leaves finishing runs open and changes how processes are signalled). `try_start` checks it where it already checks `shutting_down` and returns a hold-back with a recheck; clearing it wakes the candidate loop. Then copy the slots while holding the runs map lock, let it go, and take each slot's lock in turn, as `shutdown()` does, and check the gate (D5): a run `try_start` has slotted but not yet recorded counts as open, and `try_start` checks the flag again under the map lock. If the gate fails, clear the hold and stop (`run_open`, or for an automatic install, look again later). From here no unattended run can start.
6. **Swap:** copy the new binary to `<home>/bin/agent-office.new`, then rename it over `<home>/bin/agent-office` (the running process keeps its open copy); swap the notifier with `launchd::install_notifier` and register it again. The plugin is not touched here: the running (old) service would write its own embedded plugin and `VERSION`, not the new one's. If a step fails part-way, record `swap_failed` in `last_install`, clear the hold and keep running; the next start runs whatever is on disk (fail forward).
7. **Restart:** write `<home>/update-state.json` `{from, to, started_ms}`, send `UpdateChanged` with `installing`, and leave through the service's normal shutdown path (the one a signal takes) with exit code 75; launchd's KeepAlive starts the new binary within its 10 s throttle. This path can't re-bootstrap its own job, so it never rewrites the plist (D7).
8. **After restart:** the new service reads `update-state.json`; if its `VERSION` is `to`, it records success in `last_install` (and, for an automatic install, posts the D8 notification); otherwise it records `not_applied`. Then it deletes the file. `updates/` keeps the newest 2 version folders. Separately, at every start (an update or any other change of binary), when the version of the agent host's integration in the home differs from `VERSION`, the service runs `host::write_integration` then `host::refresh_integration`, logging any warnings: only the new binary carries the new plugin. The version check is a new plain function in `host` that the Claude Code binding meets in `host/claude_code/plugin.rs` by reading `version` from `<home>/claude-plugin/plugin/.claude-plugin/plugin.json`, since no `.rs` file under either crate's `src/`, outside `src/host/`, may name Claude Code (the seam test in `tests/seam.rs`).

A crash-looping new build is not rolled back. Recovery is installing a newer release by hand (README).

### D5. Quiet Moments

The gate (checked under the hold, D4 step 5):

- **Automatic install:** mode is `auto`; a version is available and not held back; the running build isn't a dev build; no unattended run is open; and no answer has been made in the last 10 minutes. Otherwise it looks again every 5 minutes.
- **Install Now and `agent-office update`:** only no unattended run open (`run_open` otherwise), since someone asked (planner's call; `agent-office update` can be run by an agent too, plan question Q6).

Open `wait` connections are fine: they reconnect within 30 s, and answers are kept in the database.

### D6. Browser

- Routes (the paired session and `X-Agent-Office: 1`, like every other route): `GET /api/updates` → `{version, dev, mode, channel, channelPicked, lastCheckMs, lastError, latest: {version, url} | null, available, installing, lastInstall, plistOutdated}`; `POST /api/updates/settings` `{mode?, channel?}`; `POST /api/updates/check`; `POST /api/updates/install` (202, or 409 with `run_open`, `update_running` or `nothing_to_install`).
- Event `update_changed` over `/api/events`; the UI reloads `/api/updates`.
- **Settings › Updates** (`web/src/views/Settings.vue`): "Version <v>" (with "development build" for a dev build); Channel, a two-button group Stable / Prerelease; Updates, a three-choice radio group Off / Notify / Install Automatically, with one line of help each; "Last checked <relative time>" or the error; Check Now; when available, "<version> is available", a release link, and Install Now. While installing: "Installing <version>…" and the buttons disabled; the page reconnects on its own when the service comes back.
- **Header notice:** when `available` and mode isn't Off, a compact "Update <version>" link in the header that opens Settings at Updates. It appears without moving focus or scrolling (the hard rule).
- Turning on Install Automatically needs no native dialog: it can only install a release signed with the pinned certificate.

### D7. `PATH` in the Plist

`launchd::render_plist` adds `PATH` to `EnvironmentVariables`: the `PATH` `service install` was run with (already passed in), or `/usr/bin:/bin:/usr/sbin:/sbin` without one. That's how the service finds `gh` and `claude`. At start the service compares the plist on disk with what it would render and, when they differ, sets `plistOutdated` (in memory, shown in Settings as "Run agent-office service install to finish updating") rather than fixing it. Unlike `last_error`, no check clears it.

### D8. Notifications

Through the existing notifier, clicking opens Settings at Updates:
- Notify mode: "Update available", body "Agent Office <version>", once per version (`notified_version`).
- Automatic install: title "Agent Office updated", body the version, after a successful restart; "Update held back", body "<version> failed its check", when a preflight fails.

### D9. CLI

`agent-office update [--check] [--channel stable|prerelease] [--to <version>]`. With the service running, the CLI sends the request over the agent socket (new agent API routes):

- `POST /update/check` runs a check and answers `{version, latest, available}`.
- `POST /update/settings` takes only `{channel}`; agents can't change the mode, which only the browser sets.
- `POST /update/install` `{to?}` runs D4 steps 1–5 before it answers, so verify and preflight failures reach the CLI: a refusal or failure as `{code, detail}`, or `{restarting: <to>}`. The CLI allows it 300 s. Only after `restarting` does the CLI wait up to 60 s (`AGENT_OFFICE_TEST_UPDATE_WAIT_MS` under the test hooks) for `/ping` to answer with the new version, then print the outcome. With it stopped, the CLI does the work itself (D4). `--check` runs a check and prints `{version, latest, available}`; with no flag it installs the available release; `--to <version>` installs that release even when a failed preflight put it in `skipped`, but never one at or below the installed version (the `/ping` version, or `<home>/bin/agent-office --version` when the service is stopped; not the CLI's own build). Prints one JSON line with the outcome; refusals use the usual `{code, detail}` and exit 3.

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

- Check interval 6 h; first check 2 min after start; quiet window 10 min; re-look 5 min; `gh api` limit 30 s; download limit 120 s; restart wait 60 s; backups kept 3; staged versions kept 2; exit code 75 for an update restart.
- Repo slug from the build constant; architecture asset `aarch64-apple-darwin`.
- Never log, store or show the token. No local paths on pages or in the UI (the Settings section shows versions and links only).

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Store | migrations | `ao_core::updates`, `Event::UpdateChanged` |
| 2 Check | `VERSION`, store, `gh` runner trait | `update::check`, `update::choose`, checker task |
| 3 Verify and preflight | `signing`, `service check` | `update::install::{download, verify, preflight, backup}` |
| 4 Swap and restart | `host::write_integration` and `host::refresh_integration` (at start-up only; the code is in `host/claude_code/plugin.rs`), `launchd::install_notifier`, the runner's hold | `update::install::run`, post-restart record, plist `PATH`, `plistOutdated`, `hold_new_runs`, agent routes `POST /update/check`, `/update/settings` and `/update/install` |
| 5 CLI | 2–4 | `agent-office update` |
| 6 Browser API | 1–4 | `/api/updates*`, `update_changed` |
| 7 UI | 6 | Settings › Updates, header notice |
| 8 Notifications | 1–4, `notify` | update notifications |

## Review Focus

- No path where an unsigned, mismatched or failed-preflight build is swapped in.
- No unattended run can open between the gate and the restart; the hold is cleared on every path that doesn't restart.
- The lock refuses a second installer; a retry of the same version starts clean.
- Tarball extraction can't write outside its folder (no links, no absolute or `..` paths).
- Restart: the new service records the outcome exactly once; a missing or garbled `update-state.json` does nothing harmful.

## Risks / Trade-offs

- **`gh` signed out or missing** stops checks; Settings shows why. No fallback (owner's pick).
- **A bad release that passes every guard** leaves a broken service until a fix is released and installed by hand. The guards (signature, version, migration on a real copy) make this narrow.
- **The service restarts under open Claude sessions.** Hooks and `wait` tolerate it today (30 s reconnect); the quiet gate avoids the busy moments.

## Assumptions

- `gh auth token` works from the LaunchAgent (the login keychain is open in the owner's session). Checked live in group 10.
- `VACUUM INTO` runs on the live database while the service holds it (WAL readers are allowed).

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer (general-purpose subagent) | 7 material, 10 minor across both changes: race between the run gate and the restart; GitVersion repeating versions under its own prerelease tags; docs filter skipping plugin-only merges; CI keychain steps unproven before merge; retries of one version failing; CLI tests not writable as written; planner's calls not marked | All applied: runner hold under the gate, service runs every install (CLI delegates), re-run vs repeated-version guard, paths re-include for plugin/, keychain steps and a local signing proof in 0.4, clean retries, test-hook stand-ins, Planner's Calls sections; minors applied |
| 2 | Same reviewer, confirmation pass | 2 material (reusing the shutdown flag as the run hold; the agent install route undefined and the CLI wait too short), 5 minor | Separate `hold_new_runs` flag and a locked gate; `/update/install` runs steps 1–5 before answering, CLI 300 s then 60 s; tag re-run compares the tag's commit; agents limited to channel, Q6 added; keychain list saved and restored; test wait override |
| 3 | Same reviewer, confirmation pass | 0 material, 3 minor (gate lock wording, a test that wouldn't fail first, a leftover phrase) — "No further material findings" | Minors applied |
