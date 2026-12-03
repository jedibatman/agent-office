# Proposal: Add Core Service (M1)

## Why

agent-office needs a core before any browser UI, plugin or unattended runner can exist: somewhere agents publish decision pages and your answers are held, safely, until the asking session takes them. M1 builds that core in full, including the schema, the answer state machine and the API that M2–M4 need, so later milestones add features without changing M1's core.

**Goal:** build agent-office, a local service where coding agents publish decision pages and your answers flow back, held until the asking Claude Code session takes them.

## What Changes

- A Rust workspace with two crates: `ao-core` (model, SQLite store, shapes, pages, answers, events) and `agent-office` (one binary that is both the CLI and a per-user launchd service).
- One in-process SQLite database, written only by the service: WAL mode, one dedicated store thread, the full schema M2 and M4 need with no later migration (M3 adds a sessions route and may add turn tracking).
- Pages with numbered versions (last 10 kept), live state with revisions, per-type shape validation adapted from the owner's it-pages skill, and hard size and depth limits.
- Answers with a fenced claim/lease/ack state machine, client-id dedupe, staleness checks, set-aside, retention, the unattended-run claim filter M4 relies on, and the Waiting on You query.
- Change events sent after each commit, with catch-up by `(boot, seq)` and `Resync` for subscribers that fall behind.
- An owner-only Unix socket API for agents and hooks (same-user check plus a per-start token), and loopback TCP with `/healthz` only.
- CLI commands: `publish`, `state`, `answer`, `take`, `wait`, `answers`, and `service install | uninstall | run | status`, with fixed exit codes.
- launchd install under the label `local.agent-office`, and a lock-based status that never says "not running" while the service holds its lock.

## Capabilities

### New Capabilities

- `page-store`: pages, versions, live state, per-type shapes, take-over and the size, depth and count limits.
- `answers`: answer kinds and payloads, the held → claimed → taken / set-aside lifecycle, claim leases and fencing tokens, dedupe, staleness, retention, the unattended claim filter and the Waiting on You list.
- `live-updates`: change events sent after commit, catch-up by `(boot, seq)` and `Resync`.
- `agent-socket-api`: the owner-only Unix socket API, its authentication, routes, error shape and the TCP health route.
- `cli`: the agent-office commands, how they find their context, their output and their exit codes.
- `service-lifecycle`: start-up order, the single-instance lock, paths and permissions, the port, launchd install and status.

### Modified Capabilities

None.

## Impact

- **New code:** `Cargo.toml`, `rust-toolchain.toml`, `crates/ao-core/`, `crates/agent-office/` (see `design.md`, File Structure).
- **Dependencies:** Rust (stable, edition 2024) with tokio, axum 0.8, rusqlite (bundled), serde/serde_json, clap 4, ulid, time, tracing, fs4 (file locks) and subtle (constant-time compare); `assert_cmd` for CLI tests.
- **System:** a per-user LaunchAgent `~/Library/LaunchAgents/local.agent-office.plist`, data under `~/Library/Application Support/agent-office/`, logs under `~/Library/Logs/agent-office/`, a symlink at `~/.local/bin/agent-office`.
- **Open owner decision:** the socket token lives in an owner-only 0600 file rather than the Keychain (the design doc says secrets go in the Keychain). This is awaiting owner sign-off; see `design.md`, Socket Authentication.
- **Unblocks:** M2 (browser UI), M3 (plugin, together with M0) and M4 (unattended reopen).
