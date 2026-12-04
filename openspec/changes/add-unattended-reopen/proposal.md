# Proposal: Add Unattended Reopen, Stop and Notifications (M4)

## Why

agent-office holds an answer until its session takes it. A session that is still open gets it through the M3 hooks or its background `wait`, but a session whose process has ended gets nothing until the owner opens it again. The approved design lets a page reopen its closed session unattended when its agent asks and the owner allows it, with a Stop button as the kill switch, and wants a macOS notification whenever a page starts waiting on the owner. This is milestone M4 in [`docs/roadmap.md`](../../../docs/roadmap.md).

**Goal:** a person-made answer on a page whose agent requested it reopens the closed session once, safely and within hard limits; Stop ends a run and discards what it was given; and a notification opens each page that starts waiting on you.

## What Changes

- **One setting, turned on once** (owner decision 12/3/2026). A switch in a new Settings view of the browser UI. Turning it on shows a native macOS dialog from the service; only its Turn On button sets it. It replaces M1's per-version confirmation, whose two `pages` columns are dropped.
- **Requested per version.** `publish --request-unattended` makes a page eligible only while that version is current.
- **Claim filter.** While a session has an open run, a claim returns only person-made answers on eligible pages, made after the setting was turned on and after the session's last Stop (replaces M1's confirmation conditions).
- **Reopen runner** inside the service. It starts `claude --resume <id> --print --permission-mode dontAsk --allowedTools 'Bash(agent-office:*)'` in the session's hook-recorded project folder only when every guard holds: setting on, no live process for the session, transcript quiet for 20 s, fewer than 2 runs open, no run for that session in the last 5 minutes. It hands up to 8 answers over on stdin with a fixed note, renews their claims every 10 s, caps the run at 15 minutes, acks on exit 0, releases otherwise, and sets answers aside after 3 failed runs. A run left behind by a service restart is ended at the next start.
- **Stop.** A button on the page while its session's run is open: ends the run, stamps the last Stop on every page the session owns, and sets aside the run's answers and every answer held for the session before that moment.
- **Hooks during a run.** The M3 hooks no longer nudge a background `wait`, or advise one at SessionStart, while the session has an open run. Hooks also report the session's `PATH`, which the run reuses.
- **Notifications.** When a page enters Waiting on You, a native notification names it; clicking it opens the page. The mechanism (a small ad-hoc-signed helper app) is confirmed by a one-hour test at the start of the work.
- **UI.** Settings view; an "unattended requested" mark and a running-run banner with Stop on each page.
- **Skill.** The agent-office skill says when to pass `--request-unattended` and how to behave in a reopened run.

## Capabilities

### New Capabilities

- `unattended-reopen`: the setting and its dialog, eligibility, the runner's guards, command, input, renewal, limits and outcomes, Stop, and cleanup after a restart.
- `notifications`: when a notification is posted, what it says, and what a click does.

### Modified Capabilities

- `answers`: the unattended run claim filter.
- `page-store`: the unattended request belongs to one version; publish no longer moves a hook-recorded folder.
- `session-tracking`: hooks report `PATH`; session status reports `run_open`.
- `claude-code-plugin`: no wait nudge or wait advice during a run; the skill covers unattended requests.
- `cli`: `publish --request-unattended` is per version.
- `browser-api`: settings and Stop routes; the page view carries its unattended status.
- `browser-ui`: Settings view, unattended mark, run banner and Stop.
- `live-updates`: `RunChanged` and `SettingChanged` events (a new requirement).
- `service-lifecycle`: schema version 4; start-up ends orphaned runs; runner and notifier test hooks; the runner in Idle Footprint; install places the notifier app.

## Impact

- **New code:** `crates/ao-core/src/migrations/0004_unattended.sql`, `crates/ao-core/src/runs.rs`, `crates/ao-core/src/settings.rs`, `crates/agent-office/src/service/runner.rs`, `crates/agent-office/src/service/liveness.rs`, `crates/agent-office/src/service/dialog.rs`, `crates/agent-office/src/service/notify.rs`, `macos/notifier/`, `web/src/views/Settings.vue`, `web/src/pages/RunBanner.vue`, tests beside each.
- **Changed code:** `crates/ao-core/src/{answers.rs,pages.rs,sessions.rs,events.rs,model.rs,db.rs}`, `crates/agent-office/src/service/{mod.rs,store_thread.rs,agent_api.rs,browser_api.rs}`, `crates/agent-office/src/cli/hook.rs`, `crates/agent-office/src/launchd.rs`, `web/src/{types.ts,api.ts,live.ts,router.ts,App.vue}`, `web/src/pages/PageHeader.vue`, `web/src/views/PageView.vue`, `plugin/skills/agent-office/SKILL.md`, `README.md`, `docs/roadmap.md`.
- **Schema:** version 4, one-way like M3's upgrade (see `design.md`, Migration Plan).
- **Ordering:** implementation starts after `add-page-delete` merges; that change adds migration `0003`, a `PageDeleted` event and new routes in the same files, and modifies `Single Writer Store`, which this change also modifies (its text here is page delete's plus version 4).
- **Machine:** the hands-on check reinstalls the service and the notifier app, with the owner's yes first.
