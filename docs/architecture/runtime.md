# Runtime

This page covers how the Office Service runs on today's bindings: its Supervisor, Private Home, channels, startup order, Change Feed and timers. The roles and rules are in [concepts](concepts.md), and what a platform must provide is in its [component contract](bindings/platform/README.md).

## Processes

The Office Service is one long-running process per owner and home, kept alive by the Supervisor. Everything else is short-lived: the Agent Client runs once per command, the Host Integration runs it at each Lifecycle Signal, and the service starts helpers for an Owner Notification, a Consent Prompt and each Headless Resume ([roles](concepts.md#roles)).

### Today's Binding

| Process | Started By | Lives | Source |
|---|---|---|---|
| `agent-office service run` | launchd, at login and after any exit | Until stopped | [service/mod.rs](../../crates/agent-office/src/service/mod.rs) |
| `agent-office <command>` (`publish`, `take`, `state` and the rest) | The agent, from Bash | One request or a few | [cli/](../../crates/agent-office/src/cli/) |
| `agent-office wait` | The agent, in the background | Until its session has held answers | [cli/wait.rs](../../crates/agent-office/src/cli/wait.rs) |
| `agent-office hook <event>` | Claude Code, per hook | Under 10 s; always exits 0 | [host/claude_code/hook.rs](../../crates/agent-office/src/host/claude_code/hook.rs), [hooks.json](../../plugin/hooks/hooks.json) |
| `agent-office open` | The owner, or the notifier helper on a click | Seconds | [cli/open.rs](../../crates/agent-office/src/cli/open.rs) |
| `AgentOfficeNotifier.app` | The service, once per new waiting page; macOS, on a click | Up to 10 s (killed at 15 s) | [notify.rs](../../crates/agent-office/src/service/notify.rs), [main.swift](../../macos/notifier/main.swift) |
| `/usr/bin/osascript` | The service, for the turn-on dialog; `open`, to open the browser | One dialog or one launch | [dialog.rs](../../crates/agent-office/src/service/dialog.rs), [cli/open.rs](../../crates/agent-office/src/cli/open.rs) |
| `claude --resume <id> --print ...` | The reopen runner | Up to 15 minutes | [runner.rs](../../crates/agent-office/src/service/runner.rs), [resume.rs](../../crates/agent-office/src/host/claude_code/resume.rs) |
| `claude plugin ...` | `service install`, after the service starts | Up to 60 s each | [plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs) |

## The LaunchAgent

The Supervisor starts the service when the owner logs in, starts it again after any exit (no more often than every few seconds), and gives it its environment and a place for its log ([platform contract](bindings/platform/README.md#what-it-must-provide)). Whether the service is alive is read from its Single-Instance Lock, not from a reply, so a slow service still reads as running.

### Today's Binding

`service install` writes `~/Library/LaunchAgents/local.agent-office.plist` (`render_plist` in [launchd.rs](../../crates/agent-office/src/launchd.rs)). It runs `<home>/bin/agent-office service run` with `RunAtLoad` and `KeepAlive`, a 10 s `ThrottleInterval`, `AGENT_OFFICE_HOME` set to the home, and stdout and stderr both going to `~/Library/Logs/agent-office/service.log`. The service logs at info level to stderr only (`init_logs` in [cli/service.rs](../../crates/agent-office/src/cli/service.rs)).

Think of launchd as a babysitter: if the service exits for any reason, it is started again, at most once every 10 s.

`service status` reads liveness from the lock, not from a reply: if `service.lock` is held, the service is alive. It then gives `/ping` 10 s, and reports `running`, `running (slow)` or `not running` (`status` in [cli/service.rs](../../crates/agent-office/src/cli/service.rs), `is_held` in [lock.rs](../../crates/agent-office/src/service/lock.rs)). The pid in `service.json` is shown, never trusted.

## Files

The Office Service keeps everything in its Private Home: a folder only the owner can read, where every file it creates is owner-only and private files are replaced in one step, so a reader never sees half a file. It also reads, but never writes, the Agent Host's own session records for the Liveness Check ([agent-host contract](bindings/agent-host/README.md#what-it-must-provide)).

### Today's Binding

[operations.md](../operations.md#files-and-logs) owns the user-facing list of these files; this one adds the code that owns each and how it is written.

The home is `~/Library/Application Support/agent-office` unless `AGENT_OFFICE_HOME` names another. It is mode 0700, and the service sets its umask to 0077, so everything it creates is owner-only ([paths.rs](../../crates/agent-office/src/paths.rs), `run` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs)).

**In the home:**

| Path | What It Is | Source |
|---|---|---|
| `agent-office.sqlite` (with `-wal` and `-shm` beside it) | The database | `db_path` in [paths.rs](../../crates/agent-office/src/paths.rs) |
| `agent-office.sqlite.pre-v<N>` | A copy written before a migration rebuilds a table | `backup_before_rebuilds` in [db.rs](../../crates/ao-core/src/db.rs) |
| `service.lock` | The single-instance lock, held for the service's life | [lock.rs](../../crates/agent-office/src/service/lock.rs) |
| `agent-office.sock` | The agent socket, mode 0600; its path must fit in 103 bytes | `socket_path` in [paths.rs](../../crates/agent-office/src/paths.rs) |
| `socket-token` | The socket token, mode 0600, new on every start | `token_path`, `write_private` in [paths.rs](../../crates/agent-office/src/paths.rs) |
| `service.json` | The bound port and pid, mode 0600 | `ServiceInfo` in [paths.rs](../../crates/agent-office/src/paths.rs) |
| `bin/agent-office` | The binary launchd runs, copied in by install | `Targets::binary` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| `AgentOfficeNotifier.app` | The notifier helper, copied in by install | `Targets::notifier_bundle` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| `claude-plugin/` | A local plugin marketplace holding the embedded plugin | [plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs) |

Private files are written to a temp file and renamed into place, so a reader never sees half a file (`write_atomic` in [paths.rs](../../crates/agent-office/src/paths.rs)).

**Outside the home:** the plist in `~/Library/LaunchAgents/`, the log in `~/Library/Logs/agent-office/`, and a symlink `~/.local/bin/agent-office` pointing at `<home>/bin/agent-office`. Install leaves anything else already at that symlink's path alone, with a warning (`install` in [launchd.rs](../../crates/agent-office/src/launchd.rs)). `service uninstall` removes the plist, the symlink (only if it is ours), the installed binary and the notifier helper; it keeps the database and `claude-plugin/` (`uninstall` in [launchd.rs](../../crates/agent-office/src/launchd.rs)).

**Read but not owned:** Claude Code's `<records folder>/sessions/*.json` and `<records folder>/projects/*/<session>.jsonl`, where the records folder is the session's `records_dir` (Claude Code's config dir). The Claude Code binding reads them when the runner asks whether a session is closed and quiet; a missing `sessions` folder holds the run back ([liveness.rs](../../crates/agent-office/src/host/claude_code/liveness.rs)).

## Listeners

The service listens on two channels and nothing else ([contracts](concepts.md#contracts)). The Agent Channel is owner-only and serves the Agent Client: every request must come from the service's own user and carry the current secret. The Owner Channel is a local-only HTTP listener that serves the Owner UI, behind the guards in [security.md](security.md).

### Today's Binding

**Unix socket** (`<home>/agent-office.sock`). Agents, hooks and the CLI use it. Every request must come from the same user (checked with `getpeereid`) and carry the current `X-Agent-Office-Token` ([auth.rs](../../crates/agent-office/src/service/auth.rs)). Routes are in `socket_router` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs); the contract is in the [agent-socket-api spec](../../openspec/specs/agent-socket-api/spec.md).

**Loopback TCP** (`127.0.0.1:4790`). The browser uses it for the UI (embedded in the binary), `/api` and `/healthz`. `AGENT_OFFICE_PORT` overrides the port, and `0` takes any free one; the port actually bound goes in `service.json`, which `publish` and `open` read to build links (`Config::from_env` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs)). It binds `127.0.0.1` only. The checks on each request are in [security.md](security.md).

**Refused ports 4700–4741.** `RESERVED_PORTS` makes the service refuse to start on them. It uses ports in that range. The rule itself is in the [service-lifecycle spec](../../openspec/specs/service-lifecycle/spec.md). Staying out of that range let both tools run side by side during the switch-over.

## Startup Order

From `run` and `serve` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs) and `start` in [store_thread.rs](../../crates/agent-office/src/service/store_thread.rs):

1. Read the port and timing settings from the environment; refuse a reserved port.
2. Set the umask to 0077, create the home and set it to 0700.
3. Take `service.lock`, or fail with `already_running`.
4. Remove a stale socket (only if it is a socket).
5. Write a new socket token.
6. Bind the socket (mode 0600), then bind TCP and write `service.json`.
7. Build the agent host (`host::default_host` in [host/mod.rs](../../crates/agent-office/src/host/mod.rs), today Claude Code), then start the store thread with it. The thread opens the database (running any migrations), gives the store the host's session label rule, ends the process groups of runs an earlier start left behind (only those the host calls a resume of their session), then closes those runs as `service-restarted`. Nothing is served before this finishes.
8. Start the lease sweep and the hourly prune, then the reopen runner (with the same host) and the notifier task.
9. Serve the socket and TCP.

On SIGTERM or SIGINT the service stops serving, sends SIGTERM to every running run's process group, sends SIGKILL to any still alive after the 5 s grace, and exits 0 (`RunnerHandle::shutdown` in [runner.rs](../../crates/agent-office/src/service/runner.rs)).

## Live Updates

**The bus.** Every store write queues its events and sends them only if the transaction commits (`WriteTx` in [store.rs](../../crates/ao-core/src/store.rs)). Each event gets the store's `boot` (new each open) and the next `seq` ([events.rs](../../crates/ao-core/src/events.rs)). The bus holds 1,024 envelopes per subscriber; one that falls further behind gets a single `resync` envelope and must read afresh. Event types: `page_changed`, `answer_changed`, `page_deleted`, `run_changed`, `setting_changed`, `session_changed`, `page_pinned`, `reply_added` and `resync`.

**SSE.** `GET /events` on the socket and `GET /api/events` on TCP share `event_stream` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs). A stream carries every envelope committed after it opens, with `seq` as the SSE id, and a keep-alive comment every 15 s. There is no replay: a subscriber that reconnects reads current state instead. The rule is "subscribe, then read": open the stream first, then read a snapshot that carries its own position, and act only on events with a higher `seq` or another `boot`.

**One leader tab.** Chrome allows six HTTP/1.1 connections per host, so a stream per tab would stall the seventh tab; each browser keeps one stream instead. Every tab asks for the Web Lock `ao-events`; the tab that holds it opens the stream and repeats each envelope to the others on a `BroadcastChannel` of the same name. When it closes, the lock passes on ([share.ts](../../web/src/share.ts)). The stream itself retries from 250 ms, doubling to 5 s, and stops on a 401 or 403 as unpaired ([events.ts](../../web/src/events.ts)).

**Resync in the UI.** A view re-reads when an event names it with a newer position, with at most one read in flight. When the stream opens or reopens, or a `resync` arrives, every view re-reads ([live.ts](../../web/src/live.ts), [pageStore.ts](../../web/src/data/pageStore.ts)). Only the open page view acts on `reply_added` for its page, reading the page again to show the agent's reply; the page list, Waiting on You, notifications, toasts, `wait`, the hooks and the reopen runner ignore it. Unsent answers in the outbox are retried at once on reopen ([main.ts](../../web/src/main.ts), [outbox.ts](../../web/src/answer/outbox.ts)).

**Agents.** `agent-office wait` opens `/events?session=<id>`, which counts it as a connected wait for that session in memory ([waiters.rs](../../crates/agent-office/src/service/waiters.rs)). It re-reads the held count only when one of its session's answers becomes held, or on `resync`. If the stream drops it reconnects for up to 30 s, reading the token afresh ([cli/wait.rs](../../crates/agent-office/src/cli/wait.rs)). The reopen runner and the notifier listen to the bus in-process.

## Timers and Sweeps

Only the lease sweep and the prune always run; the others run only while there is work (a run, a burst of events, an open stream).

| What | When | What It Does | Source |
|---|---|---|---|
| Lease sweep | Every 5 s | Returns claimed answers whose lease ended to held, unless an open run lists them; takes no write lock when nothing is due | `expire_leases` in [answers.rs](../../crates/ao-core/src/answers.rs) |
| Prune | Hourly, starting at startup | Deletes finished answers, idle browser sessions, spent pairing codes and closed runs past their retention | `serve` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs); see [storage.md](storage.md) |
| Runner rechecks | 5 s after a timing guard held an answer back, 30 s after a guard that waits on the outside world | Looks at run candidates again; no timer while nothing is held back | `HoldBack::recheck` in [runner.rs](../../crates/agent-office/src/service/runner.rs) |
| Run claim renewal | Every 10 s while a run lives | Keeps the run's 30 s leases alive | `RENEW_MS` in [runner.rs](../../crates/agent-office/src/service/runner.rs) |
| Notifier coalescing | 500 ms after a page, answer or delete event | Reads Waiting on You once for a burst of changes | `COALESCE` in [notify.rs](../../crates/agent-office/src/service/notify.rs) |
| SSE keep-alive | Every 15 s per stream | Lets a dead subscriber show up, so its wait is uncounted | `EVENTS_KEEP_ALIVE` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs) |

`AGENT_OFFICE_SWEEP_MS` and `AGENT_OFFICE_PRUNE_MS` shorten the sweep and prune for tests. The test routes (holding the store thread, opening bare runs and the like) exist only in debug builds, and only with `AGENT_OFFICE_TEST_HOOKS=1` (`hooks_requested` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs)).
