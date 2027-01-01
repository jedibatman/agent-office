# Runtime

This page covers how the Office Service and the status menu run on today's bindings: the Supervisor, the Private Home, channels, startup order with the start guard, Change Feed, timers and the restart after a self-update. The roles and rules are in [concepts](concepts.md), and what a platform must provide is in its [component contract](bindings/platform/README.md).

## Processes

The Office Service is one long-running process per owner and home, kept alive by the Supervisor. Where the Platform has a Status Menu, the Owner UI's status menu is a second long-running process, supervised as its own job. Everything else is short-lived: the Agent Client runs once per command, the Host Integration runs it at each Lifecycle Signal, and the service starts helpers for an Owner Notification, a Consent Prompt, each Headless Resume and the checks of a self-update ([roles](concepts.md#roles)). After a self-update the service exits on purpose, and the Supervisor starts the new binary; a new build that can't start puts the old one back and exits the same way.

### Today's Binding

| Process | Started By | Lives | Source |
|---|---|---|---|
| `agent-office service run` (the app's `Contents/MacOS/agent-office`) | launchd, at login and after any exit | Until stopped | [service/mod.rs](../../crates/agent-office/src/service/mod.rs) |
| `Agent Office menu` (the app's main program, the status menu) | launchd, at login, after a crash or a non-zero exit, and on a kickstart by `service start` or `menu`; never after a clean exit | Until Quit (exit 0), a version change (exit 75) or a fatal error (exit 1) | [MenuController.swift](../../macos/notifier/Sources/agent-office-notifier/MenuController.swift), [AgentOfficeKit/](../../macos/notifier/Sources/AgentOfficeKit/) |
| `agent-office <command>` (`publish`, `take`, `state` and the rest) | The agent, from Bash | One request or a few | [cli/](../../crates/agent-office/src/cli/) |
| `agent-office wait` | The agent, in the background (Claude Code only) | Until its session has held answers | [cli/wait.rs](../../crates/agent-office/src/cli/wait.rs) |
| `agent-office quiet-sessions` | An agent, when the owner asks for a reconnect | One read, or two 5 s apart when the first finds any | [cli/quiet.rs](../../crates/agent-office/src/cli/quiet.rs) |
| `agent-office hook [--host <id>] <event>` | Claude Code or Codex, per hook | Under 10 s; always exits 0 | [host/hooks.rs](../../crates/agent-office/src/host/hooks.rs), hooks.json ([Claude Code's](../../plugin/hooks/hooks.json), [Codex's](../../codex/hooks-plugin/hooks/hooks.json)) |
| `agent-office open [--waiting \| -- <page-id>]` | The owner, the status menu, or the app on a notification click | Seconds (the menu gives it 30 s) | [cli/open.rs](../../crates/agent-office/src/cli/open.rs), [launcher.rs](../../crates/agent-office/src/launcher.rs) |
| `agent-office service start` | The owner; the status menu's Start Service; the app opened with no arguments | Up to 15 s waiting for `/ping` (the app gives it 30 s) | `start` in [launchd.rs](../../crates/agent-office/src/launchd.rs), [cli/service.rs](../../crates/agent-office/src/cli/service.rs) |
| `agent-office service stop` | The owner; the status menu's Quit | Up to 5 s waiting for the job to unload (the menu gives it 10 s) | `stop` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| `agent-office service status` | The owner; the status menu, every 5 s while its event stream is down | Up to 10 s | [cli/service.rs](../../crates/agent-office/src/cli/service.rs) |
| `agent-office menu` | The owner | One `launchctl` round | `start_menu` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| `agent-office update` | The owner or an agent | Up to 640 s for the service's answer, then up to 60 s for the new version; with the service stopped, the install itself and the release's `service install` | [cli/update.rs](../../crates/agent-office/src/cli/update.rs) |
| `Agent Office post` and `post-update` (the app's main program) | The service, once per new waiting page and for each update notice | Up to 10 s (killed at 15 s) | [notify.rs](../../crates/agent-office/src/service/notify.rs), [main.swift](../../macos/notifier/Sources/agent-office-notifier/main.swift) |
| `Agent Office` with no arguments | macOS, when the owner opens the app (Spotlight, Finder, the Dock) or clicks a notification while no menu runs | Up to 2 s waiting for a click (none for a plain open), then the `service start` (30 s), then up to 5 s for the menu to be ready; exits 0, or 1 after an alert when the start fails | [main.swift](../../macos/notifier/Sources/agent-office-notifier/main.swift), [LaunchRouter.swift](../../macos/notifier/Sources/AgentOfficeKit/LaunchRouter.swift) |
| `/usr/bin/osascript` | The service, for the confirm dialog (turning on unattended reopen or Install Automatically) and to open a page's session; `open`, to open the browser | One dialog, or one launch of up to 30 s | [dialog.rs](../../crates/agent-office/src/service/dialog.rs), [launcher.rs](../../crates/agent-office/src/launcher.rs) |
| `claude --resume <id> --print ...` | The reopen runner | Up to 15 minutes | [runner.rs](../../crates/agent-office/src/service/runner.rs), [resume.rs](../../crates/agent-office/src/host/claude_code/resume.rs) |
| `claude plugin ...` | `service install`, after the service starts; the service at start, after a self-update | Up to 60 s each | [plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs), [update/start.rs](../../crates/agent-office/src/update/start.rs) |
| `/usr/bin/tar`, `/usr/bin/codesign` | An install, to list and unpack the release and check the signatures of its app and the binary inside | Up to 60 s per `tar` run, 30 s per `codesign` check | [update/install.rs](../../crates/agent-office/src/update/install.rs) |
| `launchctl`, `lsregister` | Install, uninstall, `service start`, `service stop`, `menu`, the service at start (the menu's job), the update swap and the start guard (registering the app) | Up to 30 s for `lsregister` | `SystemLaunchctl` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| The new release's `agent-office` (`--version`, `service check`) | An install, once the release's code signature has passed; it runs in `<home>/updates/<version>/check/` on a copy of the database, which is removed once the preflight ends | Up to 10 s and 60 s | [update/install.rs](../../crates/agent-office/src/update/install.rs) |

## The LaunchAgents

The Supervisor starts the service when the owner logs in, starts it again after any exit (no more often than every few seconds), and gives it its environment and a place for its log ([platform contract](bindings/platform/README.md#what-it-must-provide)). It runs the status menu as a second job, restarted after a crash but not after the owner quits it. Whether the service is alive is read from its Single-Instance Lock, not from a reply, so a slow service still reads as running.

### Today's Binding

`service install` writes two plists in `~/Library/LaunchAgents/` and loads both, the service's first (`install` in [launchd.rs](../../crates/agent-office/src/launchd.rs)):

- **The service**, `local.agent-office.plist` (`render_plist`). It runs `~/Applications/Agent Office.app/Contents/MacOS/agent-office service run` with `RunAtLoad` and `KeepAlive`, a 10 s `ThrottleInterval`, `AGENT_OFFICE_HOME` set to the home, `PATH` set to the one `service install` ran with (or `/usr/bin:/bin:/usr/sbin:/sbin` without one), `AssociatedBundleIdentifiers` naming the app, and stdout and stderr both going to `~/Library/Logs/agent-office/service.log`. The service logs at info level to stderr only (`init_logs` in [cli/service.rs](../../crates/agent-office/src/cli/service.rs)).
- **The menu**, `local.agent-office.menu.plist` (`render_menu_plist`). It runs `~/Applications/Agent Office.app/Contents/MacOS/Agent Office menu` with `RunAtLoad`, `KeepAlive` `{SuccessfulExit: false}`, a 10 s `ThrottleInterval`, `LimitLoadToSessionType` `Aqua`, `ProcessType` `Interactive`, `AGENT_OFFICE_HOME` set to the home, `AssociatedBundleIdentifiers` naming the app, and stdout and stderr going to `~/Library/Logs/agent-office/menu.log`. A failure to write or load it only warns, since the service is what agents need.

Think of launchd as a babysitter: if the service exits for any reason, it is started again, at most once every 10 s. A self-update relies on this. Once the new app is in place, the service shuts down as it does on a signal and exits with code 75, and `KeepAlive` starts the new binary from the same path. The start guard relies on it too: a new build that fails before serving puts the previous app back and exits 75, and launchd starts the old build from that path ([self-update](flows.md#self-update)). A running service can't rewrite the plist of its own job, so a plist that differs from what the running build would write (`plist_outdated` in `launchd.rs`) is only reported, by `agent-office update --check`, until the owner runs `service install`.

The menu's babysitter is gentler: it restarts the menu after a crash or a non-zero exit (75 after a version change), but not after Quit, which exits 0. The menu's plist holds no per-install value, so the installed service rewrites it at every start when it is missing or differs, and bootstraps the job when it isn't loaded; a loaded job, one the owner quit included, is left alone (`ensure_menu_job`, run by `spawn_menu_job` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs), only when the service runs as the installed binary and its plist names this home). It writes and loads nothing when the app's main program is missing, so launchd never retries a missing program. Failures are logged as codes only (`menu_app_missing`, `menu_plist_write_failed`, `menu_bootstrap_failed`).

`service stop` boots the service's job out and waits up to 5 s for it to go, leaving the menu's alone. `service start` bootstraps the service's job, or kickstarts it when it is loaded (a running one is left alone), loads the menu's job as the service does at start and kickstarts it without killing it, so a menu that quit comes back, then waits up to 15 s for `/ping`. `agent-office menu` does only the menu's part. All three refuse, before any `launchctl` call, unless the service's plist names this home, so a run for another home never touches the owner's jobs. `service uninstall` boots the menu's job out first, then the service's.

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
| `claude-plugin/` | A local plugin marketplace holding the embedded plugin | [plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs) |
| `codex-plugins/` | A local plugin marketplace holding Codex's two plugins | [plugin.rs](../../crates/agent-office/src/host/codex/plugin.rs) |
| `update.lock` | Held for a whole install, taken without waiting; a second installer is refused with `update_running` | `lock_path` in [update/install.rs](../../crates/agent-office/src/update/install.rs) |
| `updates/<version>/` | The downloaded archive, the unpacked release (`release/`) and the preflight's database copy (`check/`, removed once the preflight ends, pass or fail); the newest 2 are kept at each start | `version_dir` in [update/install.rs](../../crates/agent-office/src/update/install.rs), `before_serving` in [update/start.rs](../../crates/agent-office/src/update/start.rs) |
| `backups/agent-office-pre-<version>.sqlite` | A record copy of the database, written with `VACUUM INTO` before each install; the newest 3 are kept | `backup_path` in [update/install.rs](../../crates/agent-office/src/update/install.rs) |
| `updates/previous/Agent Office.app` | The app an update replaced, kept until the new build first serves, so the start guard can put it back; removed once a start serves, and by `service install` (except on the CLI's own update path) and `service uninstall` | `previous_app` in [update/guard.rs](../../crates/agent-office/src/update/guard.rs) |
| `update-state.json` | `{from, to, started_ms, auto}`, plus the start guard's `from_schema`, `starts`, `reverted` and `start_failed`, written just before the app is swapped; the new build counts its unserved starts in it, and the next start that serves records the outcome from it and deletes it | `StateFile` in [update/start.rs](../../crates/agent-office/src/update/start.rs) |

Private files are written to a temp file and renamed into place, so a reader never sees half a file (`write_atomic` in [paths.rs](../../crates/agent-office/src/paths.rs)).

The home holds no installed binary or app; the only app copies in it are downloads in `<home>/updates/<v>/` and the kept previous app in `<home>/updates/previous/`. Install removes the older layout's `<home>/bin/agent-office` and `<home>/AgentOfficeNotifier.app` when it finds them (`remove_legacy` in [launchd.rs](../../crates/agent-office/src/launchd.rs)).

**Outside the home:**

| Path | What It Is | Source |
|---|---|---|
| `~/Applications/Agent Office.app` | The one app: `Contents/MacOS/agent-office` is the installed binary (service and CLI), `Contents/MacOS/Agent Office` the notifier and status menu. Install and the update swap put it in place in one rename, through a temp copy `.Agent Office.app.<pid>.tmp` in the same folder | `Targets::app`, `Targets::installed_binary`, `place_app` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| `~/.local/bin/agent-office` | A symlink to the installed binary, so hooks and agents find the bare name; anything else already there is left alone, with a warning | `link_binary` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| `~/Library/LaunchAgents/local.agent-office.plist`, `local.agent-office.menu.plist` | The two LaunchAgents | `Targets::plist`, `Targets::menu_plist` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |
| `~/Library/Logs/agent-office/service.log`, `menu.log` | The service's log and the menu's | `Targets::menu_log` in [launchd.rs](../../crates/agent-office/src/launchd.rs) |

`service uninstall` boots out and removes both plists, the symlink (only if it points at the installed binary or the older layout's), the app and any temp copies of it, the older layout and `updates/previous/`; it keeps the database, `claude-plugin/` and `codex-plugins/` (`uninstall` in [launchd.rs](../../crates/agent-office/src/launchd.rs)).

**Read but not owned:** Claude Code's `<records folder>/sessions/*.json` and `<records folder>/projects/*/<session>.jsonl`, where the records folder is the session's `records_dir` (Claude Code's config dir). The Claude Code binding reads them when the runner asks whether a session is closed and quiet; a missing `sessions` folder holds the run back ([liveness.rs](../../crates/agent-office/src/host/claude_code/liveness.rs)).

## Listeners

The service listens on two channels and nothing else ([contracts](concepts.md#contracts)). The Agent Channel is owner-only and serves the Agent Client: every request must come from the service's own user and carry the current secret. The Owner Channel is a local-only HTTP listener that serves both faces of the Owner UI, behind the guards in [security.md](security.md).

### Today's Binding

**Unix socket** (`<home>/agent-office.sock`). Agents, hooks and the CLI use it, and the status menu, to get its pairing code and to ping the service before it trusts the port. Every request must come from the same user (checked with `getpeereid`) and carry the current `X-Agent-Office-Token` ([auth.rs](../../crates/agent-office/src/service/auth.rs)). Routes are in `socket_router` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs); the contract is in the [agent-socket-api spec](../../openspec/specs/agent-socket-api/spec.md).

**Loopback TCP** (`127.0.0.1:4790`). The browser uses it for the UI (embedded in the binary), `/api` and `/healthz`, and the status menu for `/api`. `AGENT_OFFICE_PORT` overrides the port, and `0` takes any free one; the port actually bound goes in `service.json`, which `publish` and `open` read to build links (`Config::from_env` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs)). It binds `127.0.0.1` only. The checks on each request are in [security.md](security.md).

**Refused ports 4700–4741.** `RESERVED_PORTS` makes the service refuse to start on them. It uses ports in that range. The rule itself is in the [service-lifecycle spec](../../openspec/specs/service-lifecycle/spec.md). Staying out of that range let both tools run side by side during the switch-over.

## Startup Order

From `run`, `serve` and `start_store` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs), `start` in [store_thread.rs](../../crates/agent-office/src/service/store_thread.rs) and [update/guard.rs](../../crates/agent-office/src/update/guard.rs):

1. Read the port and timing settings from the environment; refuse a reserved port.
2. Set the umask to 0077, create the home and set it to 0700.
3. Take `service.lock`, or fail with `already_running`.
4. Remove a stale socket (only if it is a socket).
5. Write a new socket token.
6. Bind the socket (mode 0600), then bind TCP and write `service.json`.
7. Arm the start guard (`arm`): only when `update-state.json` names this build as `to` with `from_schema` set, `updates/previous/Agent Office.app` exists, and the file can be written with `starts` one higher. Nothing before this point (the config, the lock, the socket, the port) ever counts as a failed start or reverts. On the 3rd unserved start, try the revert before opening the store (`after_unserved_starts`); if it is refused (the schema moved or can't be read, or `start_failed` is set), open the store as usual, first recording a moved schema once with its notice.
8. Build the agent hosts (`Hosts::built_in` in [host/mod.rs](../../crates/agent-office/src/host/mod.rs), today Claude Code and Codex), then start the store thread with them. The thread opens the database (running any migrations), gives the store each host's rules for a session's label and its open control's, ends the process groups of runs an earlier start left behind (only those the session's own host calls a resume of it), then closes those runs as `service-restarted`. Nothing is served before this finishes.
9. Clear any `installing` mark a self-update left, and if `update-state.json` is there, record the install as `installed` when this build is its `to`, else `not_applied` (setting the version aside for an automatic install, or one the guard put back), then delete the file; prune `updates/` to the newest 2 version folders (`before_serving` in [update/start.rs](../../crates/agent-office/src/update/start.rs)). From here the start counts as served: the guard lets go and removes `updates/previous/` (`served`).
10. Start the lease sweep and the hourly prune, then the reopen runner and the wake loop (with the same hosts) and the notifier task.
11. Start the update tasks (`after_notifier` in [update/start.rs](../../crates/agent-office/src/update/start.rs)): post the after-install notice, or "Update didn't take" after a revert, when this start follows one; then, only when the service runs as the installed binary (`running_installed`), compare the plist and, in the background, bring each agent host's installed integration up to this build's version when it differs (`refresh_integrations`, through `HostTools`); one that fails stops no other; then start the update checker and the automatic-install loop.
12. Load the menu's job in the background (`spawn_menu_job`; see [The LaunchAgents](#the-launchagents)).
13. Serve the socket and TCP.

From step 7 until step 9, while armed: an error or a panic goes to the guard with `service.lock` still held (`after_failure`). It reads the database's `user_version` read-only, with a 5 s busy timeout. If it equals `from_schema`, it writes `reverted`, puts the previous app back and exits 75. If the schema moved, it records `start_failed`, posts "Update couldn't start" once and exits 1. If it can't be read, it exits 1 and decides again next start. A SIGTERM or SIGINT in that window stops the start and takes its count back.

On SIGTERM or SIGINT the service stops serving, sends SIGTERM to every running run's process group, sends SIGKILL to any still alive after the 5 s grace, and exits 0 (`RunnerHandle::shutdown` in [runner.rs](../../crates/agent-office/src/service/runner.rs)). At the same time the wake loop ends (`Waker::shutdown` in [waker.rs](../../crates/agent-office/src/service/waker.rs)): it begins no wake, takes back one whose command hasn't started, so the next start sends it, and gives a running command 2 s before it kills its process group and counts it as sent. After a self-update has swapped in the new app, it keeps serving 300 ms so the install's answer reaches its caller, then takes the same path and exits 75 (`Stopped::UpdateRestart`). A start the guard put back exits 75 too (`Stopped::Reverted` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs), `run_foreground` in [cli/service.rs](../../crates/agent-office/src/cli/service.rs)).

## A Session's Host

One service serves every agent host built into it, and each session is handled by its own.

1. **It is reported.** `POST /signals` and `POST /pages` may carry `host`, an id. A missing one means `claude-code` (`default_id` in [host/mod.rs](../../crates/agent-office/src/host/mod.rs)), since Claude Code's integration sends none.
2. **It is stored** in `sessions.host`. A signal always replaces it. A publish sets it only while the session has had no signal ([sessions.rs](../../crates/ao-core/src/sessions.rs), [pages.rs](../../crates/ao-core/src/pages.rs)). A signal that changes it also drops the old host's reference.
3. **It is looked up** in `Hosts` for the session's link and labels each time they are read, and for a run once, at its guards. The run keeps that host for its command, its delivery text and its end, whatever the session's row says later. A run doesn't store its host, so only the clean-up after a restart looks at the session's row again.

A session whose host isn't built into this build is never run (`no_host`, looked at again every 30 s) or opened, and its leftover process is left alone. Its label is its folder's last part.

The CLI and the installer have no session to look up. The installer goes through all the hosts in `tools`. `quiet-sessions` lists other sessions, and asks each one's own host for its address and message.

Every other command that needs a session finds its own one, and with it the host whose records folder, refusals and output limit apply (`pick_host` in [cli/mod.rs](../../crates/agent-office/src/cli/mod.rs)):

1. `--host` names the host.
2. Else the host whose session variable equals `--session`.
3. Else the only host whose variable is set.
4. Else, with a `--session`, `claude-code`.
5. Else both variables are set, because one app was started from the other. The command asks `GET /inner-session`, and the service answers from the hooks: each signal carries the other app's session id, if its hook found one, as `outer_session`. The session that names the other, and isn't named back, is the one inside. If the hooks don't say, the command exits 2 and asks for `--host`.

## Live Updates

**The bus.** Every store write queues its events and sends them only if the transaction commits (`WriteTx` in [store.rs](../../crates/ao-core/src/store.rs)). Each event gets the store's `boot` (new each open) and the next `seq` ([events.rs](../../crates/ao-core/src/events.rs)). The bus holds 1,024 envelopes per subscriber; one that falls further behind gets a single `resync` envelope and must read afresh. Event types: `page_changed`, `answer_changed`, `page_deleted`, `run_changed`, `setting_changed` (unattended reopen), `ask_on_pages_changed` (Keep Questions on Pages), `session_changed`, `page_pinned`, `reply_added`, `update_changed` (no fields; a client reads `GET /api/updates` again), `listening_changed` and `resync`.

`listening_changed` carries only a session id, and it alone follows no commit: it says that whether an answer would reach the session may have changed, which isn't stored. `EventBus::listening_changed` sends it when a session's first wait connects and when its last one ends, after the count has changed. The wake loop sends it when it holds back a session with a held answer for a reason that doesn't pass by itself, and when an answer there gets stuck, once each time ([waker.rs](../../crates/agent-office/src/service/waker.rs)). It takes the next `seq` like any other event. A read counts the waits after taking its position, so a client that acts on every higher `seq` misses no change in them. A Codex session that closes with no answer held sends nothing, and the next read shows it.

`ask_on_pages_changed` carries `on`. In the browser only Settings reads again on it; it starts no unattended run and wakes no session.

**SSE.** `GET /events` on the socket and `GET /api/events` on TCP share `event_stream` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs). A stream carries every envelope sent after it opens, with `seq` as the SSE id, and a keep-alive comment every 15 s. There is no replay: a subscriber that reconnects reads current state instead. The rule is "subscribe, then read": open the stream first, then read a snapshot that carries its own position, and act only on events with a higher `seq` or another `boot`.

**One leader tab.** Chrome allows six HTTP/1.1 connections per host, so a stream per tab would stall the seventh tab; each browser keeps one stream instead. Every tab asks for the Web Lock `ao-events`; the tab that holds it opens the stream and repeats each envelope to the others on a `BroadcastChannel` of the same name. When it closes, the lock passes on ([share.ts](../../web/src/share.ts)). The stream itself retries from 250 ms, doubling to 5 s, and stops on a 401 or 403 as unpaired ([events.ts](../../web/src/events.ts)).

**Resync in the UI.** A view re-reads when an event names it with a newer position, with at most one read in flight. When the stream opens or reopens, or a `resync` arrives, every view re-reads ([live.ts](../../web/src/live.ts), [pageStore.ts](../../web/src/data/pageStore.ts)). Only the open page view acts on `reply_added` for its page, reading the page again to show the agent's reply; the page list, Waiting on You, notifications, toasts, `wait`, the hooks and the reopen runner ignore it. On `listening_changed`, the open page view, the page list, Waiting on You and previews read again if they show that session; notifications, toasts, `wait`, the hooks and the reopen runner ignore it. Unsent answers in the outbox are retried at once on reopen ([main.ts](../../web/src/main.ts), [outbox.ts](../../web/src/answer/outbox.ts)).

**A tab whose web app was replaced.** Each time the stream opens, every tab also fetches `/` past the cache and compares the `/assets/` scripts and style sheets it names with those the tab was loaded with; Vite names them by content, so a difference means another web app ([build.ts](../../web/src/update/build.ts)). A failed read is tried again after 1 s, doubling to 5 s. An out-of-date tab shows the update bar, and reloads by itself on a screen change, or in the background, only when nothing can be lost ([reload.ts](../../web/src/update/reload.ts)). State that no input, change or click shows registers with `holdReload`: `unsent` holds every such reload, `here` only those in the background. It reloads only while the stream is up, and once for the same web app, remembered in `sessionStorage` as `ao-reloaded-for` until a check finds the tab running what is served. Once it has asked for the reload, the old web app draws no screen. A page being left for another site isn't one in the background, though the browser calls both hidden.

**A deleted page.** Once a tab's read of its page answers `not_found`, it drops what it had read, and only an event about that page, or the stream opening again, makes it ask again.

**The status menu.** It opens `GET /api/events` first, then reads `GET /api/pages`, `GET /api/settings` and `GET /api/updates`, and reads all three again on every event and on `resync`, at most once every 500 ms. When the stream ends it waits 1 s, backing off to 5 s, then reopens and reads everything; an idle stream is dropped after 45 s with no keep-alive ([EventStream.swift](../../macos/notifier/Sources/AgentOfficeKit/EventStream.swift), [OwnerClient.swift](../../macos/notifier/Sources/AgentOfficeKit/OwnerClient.swift)). It takes one HTTP/1.1 connection, beside the browser's one stream.

**Agents.** `agent-office wait` opens `/events?session=<id>`, which counts it as a connected wait for that session in memory ([waiters.rs](../../crates/agent-office/src/service/waiters.rs)). Beside the count the service keeps since when the session has had no wait: when its last one ended, or the service's start if it has had none since. The page list, page and preview replies carry in each owner status `not_listening_since_ms`: since when nothing would bring the session an answer, or null while something would. `Reach::fill` ([reach.rs](../../crates/agent-office/src/service/reach.rs)) works it out at each read by asking the session's agent host. For Claude Code it is the time without a wait. For Codex, whose sessions the service wakes, it comes from the session's lock, its hooks and any stuck answer ([flows.md](flows.md#the-wake-by-the-service)), and waits don't count. The service applies no delay to it: the browser shows an idle session as not listening once 10 s have passed since that time and since its last hook, whichever is later (`LISTENING_GRACE_MS` in [indicator.ts](../../web/src/agent/indicator.ts)). `wait` re-reads the held count only when one of its session's answers becomes held, or on `resync`. If the stream drops it reconnects for up to 30 s, reading the token afresh ([cli/wait.rs](../../crates/agent-office/src/cli/wait.rs)). The reopen runner, the wake loop and the notifier listen to the bus in-process.

## Timers and Sweeps

Only the lease sweep and the prune always run; the others run only while there is work (a run, a burst of events, an open stream).

| What | When | What It Does | Source |
|---|---|---|---|
| Lease sweep | Every 5 s | Returns claimed answers whose lease ended to held, unless an open run lists them; takes no write lock when nothing is due | `expire_leases` in [answers.rs](../../crates/ao-core/src/answers.rs) |
| Prune | Hourly, starting at startup | Deletes finished answers, idle browser sessions, spent pairing codes, closed runs and unused images past their retention | `serve` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs); see [storage.md](storage.md) |
| Runner rechecks | 5 s after a timing guard held an answer back, 30 s after a guard that waits on the outside world | Looks at run candidates again; no timer while nothing is held back | `HoldBack::recheck` in [runner.rs](../../crates/agent-office/src/service/runner.rs) |
| Wake rechecks | Every 30 s while a session the service wakes has a held answer; sooner when one is about to settle (3 s after its last signal) | Looks again at who is due a wake, and tries a failed one again; reads the store and a lock file, and runs nothing unless a wake is due | `RECHECK_MS`, `SETTLE_MS` in [waker.rs](../../crates/agent-office/src/service/waker.rs) |
| Run claim renewal | Every 10 s while a run lives | Keeps the run's 30 s leases alive | `RENEW_MS` in [runner.rs](../../crates/agent-office/src/service/runner.rs) |
| Notifier coalescing | 500 ms after a page, answer or delete event | Reads Waiting on You once for a burst of changes | `COALESCE` in [notify.rs](../../crates/agent-office/src/service/notify.rs) |
| Update checker | 2 minutes after start, then every 6 h, and on demand; the timer counts only time the Mac is awake, so sleep pushes a check back; not while the mode is `off` (an asked check still runs) | Fetches the channel's manifest and signature, verifies, records what it found or the error, and posts "Update available" when due | `run_timer` in [update/check.rs](../../crates/agent-office/src/update/check.rs), `FIRST_CHECK`, `CHECK_EVERY` in [update/config.rs](../../crates/agent-office/src/update/config.rs) |
| Automatic installs | Every 5 min | Reads nothing unless the mode is `auto`; then checks the quiet-moment gate from stored state and installs when it passes. A wait records nothing. A version whose install failed after its download started, or stopped at the gate under the hold, is held back until the next timed check | `run_loop` in [update/auto.rs](../../crates/agent-office/src/update/auto.rs), `RELOOK` in [update/config.rs](../../crates/agent-office/src/update/config.rs) |
| SSE keep-alive | Every 15 s per stream | Lets a dead subscriber show up, so its wait is uncounted | `EVENTS_KEEP_ALIVE` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs) |

`AGENT_OFFICE_SWEEP_MS` and `AGENT_OFFICE_PRUNE_MS` shorten the sweep and prune for tests, `AGENT_OFFICE_RECHECK_MS` the pause between `quiet-sessions`' two reads, `AGENT_OFFICE_WAKE_*_MS` the wake loop's timings, and `AGENT_OFFICE_UPDATE_*_MS` the update timers and limits ([development.md](../development.md#tests)). The test routes (holding the store thread, opening bare runs and the like) exist only in debug builds, and only with `AGENT_OFFICE_TEST_HOOKS=1` (`hooks_requested` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs)).
