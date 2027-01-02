# Serve Several Agent Hosts at Once

## Why

The owner's Claude subscription ends on 1/13/2027, and sessions will run in Codex too, side by side with Claude Code for a while. Today the service picks one agent host when it starts and uses it for every session (`host::default_host`). It would treat a Codex session as a Claude Code one: look for its records in the wrong place, give it the wrong link, and tell it to start a background wait that can't wake it.

This change makes the service choose the host session by session. It adds no second host and changes nothing the owner or an agent can see. [`add-codex-answers-and-waking`](../2027-01-02-add-codex-answers-and-waking/) builds on it and ships next.

## What Changes

- Every session records which agent host runs it. Sessions already in the database are marked Claude Code, the only host there has been.
- A lifecycle signal and a publish can name their host. Without one they mean Claude Code, so an older client keeps working.
- The service keeps a list of built-in hosts and asks the right one for a session's label, link, unattended reopen, leftover runs and reconnect address.
- A session whose host this build doesn't know keeps its pages and answers. It gets the default label, no link and no reopen.
- The installer and the start-up refresh go host by host, so one host's failure doesn't stop another's.
- The test that keeps host names out of shared code learns Codex's name.
- The page that says what any agent host must provide is rewritten without Claude Code in mind: one need for waking with two ways to meet it, and four things it never asked.

After this update a build from before it refuses the database, as after any migration. See Upgrade and Way Back in [design.md](design.md).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-tracking`: the session's host, and rules chosen by it.
- `agent-socket-api`: the optional `host` on signals and publishes.
- `page-store`: a publish carries its host.
- `cli`: reconnect addresses come from each session's own host.
- `unattended-reopen`: each run uses its session's host; `no_host`.
- `browser-api`: the open control uses the session's own host.
- `service-lifecycle`: migration 12.
- `self-update`: integrations are brought to version host by host.
- `claude-code-plugin`: the installed version is read through `HostTools`.
- `live-updates`: a changed host sends `SessionChanged` too.

## Impact

- `crates/ao-core`: migration 0012, `sessions.rs`, `pages.rs`, `runs.rs`, `model.rs`, `store.rs`, `db.rs`.
- `crates/agent-office`: `host/`, `service/` (`mod.rs`, `agent_api.rs`, `browser_api.rs`, `store_thread.rs`, `runner.rs`), `cli/quiet.rs`, `cli/update.rs`, `launchd.rs`, `update/start.rs`, and the tests in `update/` that build a host.
- Docs: `docs/architecture/` (`storage.md`, `README.md`, `runtime.md`, `concepts.md`, the contract page and `claude-code.md`), `docs/operations.md`.
- No change to `plugin/`, `web/`, `macos/`, the release workflow or any dependency.
