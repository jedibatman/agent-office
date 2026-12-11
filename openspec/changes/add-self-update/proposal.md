# Proposal: Add Self-Update

## Why

[`add-release-builds`](../archive/2026-12-06-add-release-builds/) publishes signed GitHub releases: a prerelease for merges to `main` and a stable release for each tag the owner pushes. Installing one is still a set of commands by hand. The owner's goal is that the installed app knows when an update is out and, if switched on, installs it on its own (owner, 12/6/2026), and that this works for anyone who installs Agent Office, with nothing extra installed: no `gh`, no GitHub account (owner, 12/11/2026). Releases move to one public repo first, in a separate change ("Open-source agent-office: clean public repo"). This change is the second half of milestone M6. On 12/11/2026 the owner chose to build the engine now and the controls later, in a menu bar app planned in its own change, `add-menu-bar-app`: this change adds no screen.

## What Changes

- **Update settings.** A channel (Stable or Prerelease) and a mode: Off, Notify (the default) or Install Automatically, stored in the database (schema 9). `agent-office update --channel` picks the channel; `agent-office update --mode` sets the mode through the running service, and turning on Install Automatically needs the owner's click on the native confirm dialog that Unattended reopen already uses, so an agent can ask but only the owner turns it on.
- **Signed update feed.** After each release, CI rebuilds a small manifest for each channel from the published releases (version, download link, checksum, size), signs it with the project's Ed25519 key in minisign format, and uploads it to a fixed `update-feed` release.
- **Update check.** The service fetches its channel's manifest and signature over HTTPS, 2 minutes after start, every 6 hours and on `agent-office update --check`, and checks the signature against keys built into the binary before reading anything in it. No `gh`, no GitHub API, no token.
- **Update notice.** When a newer version is found, one macOS notification is posted for that version (Notify mode), telling the owner to run `agent-office update`. After an automatic install, a notification says how it went.
- **Install, guarded.** `agent-office update` on the CLI, the browser's install route, or Install Automatically, all run one installer: download over HTTPS, check the archive against the signed manifest's checksum and the pinned code signature, check the new build against a copy of the database, keep a backup copy as a record, swap the files, and restart the service. There is no rollback (fail forward); every guard runs before the swap.
- **Last install.** The service records how the last install went; `agent-office update --check` prints it with the mode, channel and last error.
- **API for the menu bar app.** The browser routes for the update state, settings, check and install, and the `update_changed` event, are built and kept for the menu bar app; nothing in the browser UI changes.
- **Quiet moments.** Automatic installs wait until no unattended run is going and no answer has been made for 10 minutes, and never replace a dev build.

## Capabilities

### New Capabilities

- `self-update`: the update setting, the signed manifest check, the installer and its guards, the stored install progress, the update error codes, `agent-office update` with `--mode`, and the owner's confirm for turning on automatic installs.

### Modified Capabilities

- `browser-api`: the update routes, kept for the menu bar app.
- `notifications`: update notifications and a second helper verb.
- `live-updates`: the `update_changed` event.
- `agent-socket-api`: the agent update routes, the mode route with its confirm, and the status of update errors.
- `service-lifecycle`: schema 9, `PATH` in the plist, the start-up steps for updates, exit code 75, and the new test hooks.
- `claude-code-plugin`: the plugin is also brought to the binary's version at start.
- `unattended-reopen`: no run starts while an install holds new runs.
- `release-delivery`: the signed update feed, and pruning that spares it.

## Impact

- **Rust, `ao-core`:** new `crates/ao-core/src/updates.rs`, migration `crates/ao-core/src/migrations/0009_updates.sql` (6 went to block pages, 7 to `add-agent-host-seam` and 8 to `add-message-replies`; recheck against `origin/main` before merging, per AGENTS.md), `Event::UpdateChanged` in `events.rs`. `ao_core::Error` is unchanged: update errors live in the binary crate.
- **Rust, `agent-office`:** new `crates/agent-office/src/update/` (`mod.rs`, `config.rs`, `error.rs`, `http.rs`, `manifest.rs`, `check.rs`, `install.rs`, `auto.rs`, `notice.rs`, `start.rs`); `service/mod.rs` (start-up steps, the checker task, `run` returning how it stopped); `service/browser_api.rs` (update routes, the confirm on `auto`); `service/agent_api.rs` (agent routes `/updates/*`, `/updates/mode` included); `service/dialog.rs` (the confirm dialog takes its message, one lock for both uses); `service/notify.rs` (`Notifier::post_update`); `service/runner.rs` (a `hold_new_runs` flag, apart from shutdown); `launchd.rs` (the plist carries `PATH`); `host/mod.rs` and `host/claude_code/plugin.rs` (`host::integration_version`); `cli/mod.rs` and new `cli/update.rs` (`update`, `--mode`); `cli/service.rs` (exit 75). `semver` and `sha2` become normal dependencies of `crates/agent-office`, and `reqwest` 0.13 (rustls with the platform verifier) and `minisign-verify` are added; the `minisign` crate is a new dev-dependency. The cost is recorded in `design.md` (D3).
- **Signing keys:** `macos/signing/update-keys.pub` (the public key, built into the binary); the secret key only in the public repo's Actions secrets and the owner's offline backup.
- **Release scripts:** new `scripts/release/feed.sh` run by a separate `feed` job in `.github/workflows/release.yml` (the only job given the signing secret); `scripts/release/guard.sh` reports a re-run so the feed job runs then too; `scripts/release/prune.sh` spares `update-feed`; `scripts/release/test.sh` covers both.
- **Notifier helper:** `macos/notifier/main.swift` gains the `post-update` verb.
- **Web:** none. The Settings section, the header notice and the Last Install line were dropped on 12/11/2026; the menu bar app (`add-menu-bar-app`) will show updates through the browser routes.
- **Test fixtures:** the feed server and `fake_release` in `crates/agent-office/tests/common/mod.rs`; signed feed fixtures and the test key pair under `crates/agent-office/tests/fixtures/feed/`; `fake-codesign.sh` and `fake-launchctl.sh` in `crates/agent-office/tests/fixtures/`.
- **Docs** (per AGENTS.md, Keeping Docs Current): `docs/operations.md`, `docs/guide.md`, `docs/development.md`, `docs/architecture/` (`runtime.md`, `storage.md`, `flows.md`, `security.md`, `concepts.md`, `README.md` with its Known Gaps and purpose, `bindings/platform/README.md`, `bindings/platform/macos.md`, `bindings/agent-host/README.md`, `bindings/agent-host/claude-code.md`), `docs/roadmap.md`; `README.md` only if its pointer changes. At archive, its D-decisions go into `docs/decisions/README.md`.
- **Outside the repo (owner's yes):** generate the update signing key pair, store the secret and its password as Actions secrets (in a `release` environment limited to `main` and `v*` tags, with a tag ruleset, if the owner agrees) with an offline backup (never on a page); reinstall the service once so its plist carries `PATH`; the owner picks Prerelease and, when ready, turns on Install Automatically with `agent-office update --mode auto` and a click on the dialog.
- **Ordering:** `add-release-builds`, `add-agent-host-seam` and `add-message-replies` are merged (main 042abe6). This change starts after "Open-source agent-office: clean public repo" has published the public repo: `AGENT_OFFICE_REPO`, the build constant, names it, its Actions hold the signing secret, and the live checks need it and a signed feed. It follows the seam: `runner.rs` reaches the host through `AgentHost`, and nothing under either crate's `src/` outside `src/host/` may contain the text "claude" in any case (`crates/agent-office/tests/seam.rs`).
