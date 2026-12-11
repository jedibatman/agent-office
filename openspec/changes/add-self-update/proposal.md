# Proposal: Add Self-Update

## Why

[`add-release-builds`](../archive/2026-12-06-add-release-builds/) publishes signed GitHub releases: a prerelease for merges to `main` and a stable release for each tag the owner pushes. Installing one is still a set of commands by hand. The owner's goal is that the installed app knows when an update is out and, if the owner has switched it on, installs it on its own (owner, 12/6/2026). This change is the second half of milestone M6.

## What Changes

- **Update settings.** Settings gains an Updates section: the running version, a channel (Stable or Prerelease), and a mode: Off, Notify (the default) or Install Automatically. Stored in the database (schema 9).
- **Update check.** The service asks GitHub for releases through the owner's `gh` login, at start and every 6 hours, and on Check Now. It picks the newest release on the chosen channel that is newer than the running build.
- **Update notice.** When one is found, a small Update Available notice shows in the header and one macOS notification is posted for that version (Notify mode).
- **Install, guarded.** Install Now in Settings, `agent-office update` on the CLI, or Install Automatically, all run one installer: download, verify the checksum and the pinned code signature, check the new build against a copy of the database, keep a backup copy as a record, swap the files, and restart the service. There is no rollback (fail forward); every guard runs before the swap.
- **Quiet moments.** Automatic installs wait until no unattended run is going and no answer has been made for 10 minutes, and never replace a dev build.

## Capabilities

### New Capabilities

- `self-update`: the update setting, check, choice of release, installer and its guards, and `agent-office update`.

### Modified Capabilities

- `browser-ui`: the Updates section in Settings and the header notice.
- `notifications`: update notifications.

## Impact

- **Rust:** new `crates/ao-core/src/updates.rs` and migration `0009_updates.sql` (6 went to block pages, 7 to `add-agent-host-seam` and 8 to `add-message-replies`; recheck against `origin/main` before merging); new `crates/agent-office/src/update/` (check, choose, install); `service/mod.rs` (the checker task and the post-restart record), `service/browser_api.rs` (update routes), `service/notify.rs`, `service/runner.rs` (a new `hold_new_runs` flag, apart from shutdown), `service/agent_api.rs` (update routes for the CLI), `launchd.rs` (the plist carries the install's `PATH`), `host/mod.rs` (a plain function for the start-up plugin check, D4 step 8), `cli/update.rs` (`update`).
- **Web:** `web/src/views/Settings.vue`, a header notice component, `api.ts`, `events.ts`, `types.ts`.
- **Docs:** README (Updates), roadmap (M6).
- **Outside the repo (owner's yes):** reinstall the service once so its plist carries `PATH`; the owner picks Prerelease and, when ready, Install Automatically.
- **Ordering:** after `add-release-builds` merges and its cut-over is done (needs `VERSION`, `signing.rs`, `service check`, the plugin install, now `host/claude_code/plugin.rs` behind `host::write_integration` and `host::refresh_integration`, and real releases to test against). It rebases onto `add-agent-host-seam`'s module layout: `runner.rs` reaches the host through `AgentHost`, and no `.rs` file under either crate's `src/`, outside `src/host/`, may name Claude Code.
