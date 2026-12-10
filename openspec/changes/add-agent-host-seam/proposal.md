# Proposal: An Explicit Agent Host Seam in Code

## Why

The architecture docs describe the agent host as a component with a neutral contract ([bindings/agent-host/README.md](../../../docs/architecture/bindings/agent-host/README.md)). The code doesn't match that yet. Claude Code's terms and assumptions sit in the core crate, the wire format, the database and shared service code, and its binding page marks most capabilities as Tangled or None ([claude-code.md](../../../docs/architecture/bindings/agent-host/claude-code.md#capabilities)). The owner wants the design to carry forward to other agent hosts, so the binding needs a real boundary in code, the way owner notification already has the `Notifier` trait. One Known Gap also belongs to this binding: the Liveness Check reads a missing `sessions` folder as closed, which breaks the rule that anything the check can't read counts as open.

No second host is added or named, as the archived `add-conceptual-architecture` change decided (its D3).

## What Changes

- **A new `host` module** in `crates/agent-office/src/host/`, with one `AgentHost` trait for the host work the service does: finding the resume program, the liveness check, the quiet check, building the resume command, spotting a leftover resume process, the delivery text and the session label rule. The service builds one host at start and passes it to the store thread and the runner, the way it builds the notifier.
- **All Claude Code code moves to `host/claude_code/`:**
  - the liveness and transcript checks (from `service/liveness.rs`);
  - the resume command, its flags and the `claude` search (from `service/runner.rs`);
  - the delivery text and its budget, and the hook command (from `cli/hook.rs`);
  - the environment reads (from `cli/mod.rs`);
  - the plugin install and refresh (from `plugin_install.rs`).

  The CLI and the installer reach it through plain functions in `host`, with no trait.
- **Core becomes neutral.**
  - `ao-core` loses every Claude Code term. Hook events become neutral lifecycle signals: `start`, `prompt`, `step`, `stop_delivered`, `stop_idle`.
  - Compaction becomes a general `keep_turn` flag that the binding sets.
  - The worktree label rule moves to the binding, which hands it to the store.
  - `SessionId`'s documentation states the neutral rule.
- **A full rename on the wire and in storage, with a hard cut.**
  - `config_dir` becomes `records_dir`: through migration 0007 in the `sessions` table, and in `POST /pages`.
  - `POST /sessions/hook` with `event` and `source` becomes `POST /signals` with `signal` and `keep_turn`.
  - The old names are refused from now on, and the special `GET /sessions/hook` route goes away.
  - The test-hook variable `AGENT_OFFICE_CLAUDE` becomes `AGENT_OFFICE_RESUME_PROGRAM`, and the held-back reason `no_claude` becomes `no_program`.
  - **BREAKING** for any older `agent-office` binary still on `PATH`. The owner accepted that on 12/10/2026, since this runs only on one machine.
- **The liveness fail-open is fixed.** A missing `<records_dir>/sessions` folder now holds a run back, with its own reason `no_session_records`, and rechecks every 30 s.
- **Docs.**
  - The binding page's Boundary in Code column and "Where the Binding Reaches Into Core" are updated.
  - The Known Gap is removed.
  - The storage, runtime and flows pages are updated.
  - `add-self-update`'s migration note now points at migration 8.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-tracking`: hook events become lifecycle signals on `POST /signals`, with `keep_turn`; `records_dir` replaces `config_dir`; the worktree label rule comes from the agent-host binding.
- `agent-socket-api`: the session route becomes `POST /signals`; `POST /pages` takes `records_dir`.
- `page-store`: publish carries `records_dir`.
- `unattended-reopen`: a missing sessions folder holds the run back (`no_session_records`); the checks read `records_dir`.
- `live-updates`, `browser-ui`: scenarios name the new signals.
- `claude-code-plugin`: the hooks send `start` (with `keep_turn` for compaction), `prompt` and `step` to `POST /signals`, with the records folder.
- `service-lifecycle`: the test hook `AGENT_OFFICE_RESUME_PROGRAM` replaces `AGENT_OFFICE_CLAUDE`.
- `browser-api`: the owner-status and previews requirements say "records folder" where they said "config dir".

## Impact

- **Code:**
  - `crates/ao-core/src/{sessions,pages,runs,model,store,db}.rs`, plus the new migration `crates/ao-core/src/migrations/0007_records_dir.sql`.
  - `crates/agent-office/src/{host/**,cli/{mod,hook,publish,wait,take}.rs,service/{mod,runner,liveness,agent_api,store_thread}.rs,launchd.rs,plugin_install.rs,lib.rs}`.
  - The Rust tests and `web/e2e` (harness and specs that post hooks).
- **Specs.** `openspec/specs/cli/spec.md` keeps "config dir": it is Claude Code's own term for the folder the CLI reads, sent as `records_dir`.
- **Schema version 7.** Older builds refuse the migrated database, and the owner accepted fail-forward.
- **Plugin.** `plugin/hooks/hooks.json` and the `agent-office hook <event>` command are unchanged. The skill text stays as it is, since it is the binding's Agent Instructions.
- **Overlap.** `add-self-update` (planned, not started) touches `runner.rs`, `launchd.rs`, `cli/mod.rs` and `plugin_install.rs`, so it will rebase onto the new module layout and take migration 8 (its plan still says 0006, which block pages took).
