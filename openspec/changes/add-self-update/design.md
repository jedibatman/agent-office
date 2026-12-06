# Design: Add Self-Update

## Context

See `proposal.md` for why. Sources: the approved design, [`add-release-builds`](../add-release-builds/) (its D1 owner choices, the version, signing, `service check` and plugin install), the main specs `service-lifecycle`, `browser-api`, `browser-ui`, `notifications` and `unattended-reopen`, the install code in `launchd.rs`, the runner in `service/runner.rs`, and the owner's answers on `release-updates-direction`. Nothing here comes from It.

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

### D2. Settings and State (Schema 6)

Migration `0006_updates.sql`:

- `update_setting`, one row: `mode TEXT NOT NULL DEFAULT 'notify'` (`off`, `notify`, `auto`), `channel TEXT` (`stable`, `prerelease`, or NULL), `changed_ms`.
- `update_state`, one row: `last_check_ms`, `last_error` (a code and a one-line detail), `latest_version`, `latest_tag`, `latest_url` (the release page), `notified_version`, `skipped_json` (versions whose preflight failed), `last_install_json` (`{from, to, outcome, ms}`).

A NULL channel means "not picked yet" and reads as `prerelease` when the running build is a prerelease or dev build, `stable` otherwise. `ao_core::updates` reads and writes both rows and sends `UpdateChanged` on every real change. An older build refuses schema 6 (the usual rule; fail forward).

### D3. Check

- A service task: first check 2 minutes after start, then every 6 hours, and on Check Now. Mode Off still allows Check Now; the timer doesn't run.
- It runs `gh api -H "Accept: application/vnd.github+json" "repos/<repo>/releases?per_page=50"`, with `<repo>` a build constant (`AGENT_OFFICE_REPO`, default `jedibatman/agent-office`), a 30 s limit, and the `PATH` from the plist (D7). Our code never reads, stores or logs the token; `gh` handles it.
- **Choosing:** drop drafts and releases whose tag isn't `v<semver>` or that lack the tarball asset for this architecture; on Stable drop prereleases; take the highest semver. It is available when above the running `VERSION` and not in `skipped`.
- **Errors** set `last_error` without clearing what was last found: `gh_missing` (not on `PATH`), `gh_failed` (non-zero exit; the first line of stderr, at most 200 characters), `bad_response` (JSON that doesn't parse). No notification for errors; Settings shows them.

### D4. Installer

`crates/agent-office/src/update/install.rs`, one function used by all three callers, holding `<home>/update.lock` (`fs4`) for its whole run:

1. **Download** the tarball and its `.sha256` with `gh release download <tag> --pattern … --dir <home>/updates/<version>/` (120 s limit).
2. **Verify:** the checksum matches; `tar -tzf` lists only relative paths under `agent-office-<version>/` with no `..`; extract with `tar -xzf`; `codesign --verify --strict -R=<signing::AGENT_OFFICE_REQ>` on the binary and `-R=<signing::NOTIFIER_REQ>` on the notifier; the new binary's `--version` prints the expected version.
3. **Preflight:** `VACUUM INTO <home>/updates/<version>/check/agent-office.sqlite` from the live database, then `<new> service check --home <that folder>`. A failure adds the version to `skipped`, records `last_install`, and stops; an automatic install never tries it again (`agent-office update --to <version>` can).
4. **Record backup:** `VACUUM INTO <home>/backups/agent-office-pre-<version>.sqlite`; keep the newest 3. A record only; nothing restores it.
5. **Quiet gate (D5)**, checked again just before the swap.
6. **Swap:** copy the new binary to `<home>/bin/agent-office.new`, then rename it over `<home>/bin/agent-office` (the running process keeps its open copy); swap the notifier the way `service install` does and register it again; write the plugin and refresh Claude Code's copy (`plugin_install`, warnings only). Write `<home>/update-state.json` `{from, to, started_ms}`.
7. **Restart:**
   - From the CLI (`agent-office update`): run `<home>/bin/agent-office service install`, which also rewrites the plist; then wait up to 60 s for `/ping` to answer with the new version, and print the outcome.
   - From the service (Install Now, automatic): exit with code 75 after the event stream sends `UpdateChanged` with `installing`; launchd's KeepAlive starts the new binary within its 10 s throttle. The service can't re-bootstrap its own job, so a plist change waits for the next `service install` (D7).
8. **After restart:** the new service reads `update-state.json`; if its `VERSION` is `to`, it records success in `last_install` (and, for an automatic install, posts "Updated to <version>"); otherwise it records `not_applied`. Then it deletes the file. `updates/` keeps the newest 2 version folders.

A crash-looping new build is not rolled back. Recovery is installing a newer release by hand (README).

### D5. Quiet Moments

An automatic install starts only when: mode is `auto`; a version is available; the running build isn't a dev build; no unattended run is open; and no answer has been made in the last 10 minutes. Otherwise it looks again every 5 minutes. Install Now and `agent-office update` refuse only while an unattended run is open (`run_open`), since the owner asked. Open `wait` connections are fine: they reconnect within 30 s, and answers are kept in the database.

### D6. Browser

- Routes (the paired session and `X-Agent-Office: 1`, like every other route): `GET /api/updates` → `{version, dev, mode, channel, channelPicked, lastCheckMs, lastError, latest: {version, url} | null, available, installing, lastInstall}`; `POST /api/updates/settings` `{mode?, channel?}`; `POST /api/updates/check`; `POST /api/updates/install` (202, or 409 `run_open`, or 409 `nothing_to_install`).
- Event `update_changed` over `/api/events`; the UI reloads `/api/updates`.
- **Settings › Updates** (`web/src/views/Settings.vue`): "Version <v>" (with "development build" for a dev build); Channel, a two-button group Stable / Prerelease; Updates, a three-choice radio group Off / Notify / Install Automatically, with one line of help each; "Last checked <relative time>" or the error; Check Now; when available, "<version> is available", a release link, and Install Now. While installing: "Installing <version>…" and the buttons disabled; the page reconnects on its own when the service comes back.
- **Header notice:** when `available` and mode isn't Off, a compact "Update <version>" link in the header that opens Settings at Updates. It appears without moving focus or scrolling (the hard rule).
- Turning on Install Automatically needs no native dialog: it can only install a release signed with the pinned certificate.

### D7. `PATH` in the Plist

`launchd::render_plist` adds `PATH` to `EnvironmentVariables`: the `PATH` `service install` was run with (already passed in), or `/usr/bin:/bin:/usr/sbin:/sbin` without one. That's how the service finds `gh` and `claude`. At start the service compares the plist on disk with what it would render and, when they differ, sets `last_error` to `plist_outdated` ("run agent-office service install") rather than fixing it.

### D8. Notifications

Through the existing notifier, clicking opens Settings at Updates:
- Notify mode: "Update available", body "Agent Office <version>", once per version (`notified_version`).
- Automatic install: "Agent Office updated", body the version, after a successful restart; "Update held back", body "<version> failed its check", when a preflight fails.

### D9. CLI

`agent-office update [--check] [--channel stable|prerelease] [--to <version>]`: `--check` runs a check and prints `{version, latest, available}`; with no flag it installs the available release; `--to <version>` installs that release even when a failed preflight put it in `skipped`, but never one at or below the running version. Prints one JSON line with the outcome; refusals use the usual `{code, detail}` and exit 3.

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
| 4 Swap and restart | `plugin_install`, `launchd` | `update::install::run`, post-restart record, plist `PATH` |
| 5 CLI | 2–4 | `agent-office update` |
| 6 Browser API | 1–4 | `/api/updates*`, `update_changed` |
| 7 UI | 6 | Settings › Updates, header notice |
| 8 Notifications | 1–4, `notify` | update notifications |

## Review Focus

- No path where an unsigned, mismatched or failed-preflight build is swapped in.
- The service never exits for an update while an unattended run is open, and the lock stops two installers at once.
- Tarball extraction can't write outside its folder.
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
