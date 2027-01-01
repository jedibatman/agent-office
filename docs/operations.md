# Agent Office Operations

Install from a GitHub release (no login needed): run the `agent-office service install` inside the release's `Agent Office.app`, which puts the app in `~/Applications`, and register the plugin once in each agent app you use: Claude Code's from `<home>/claude-plugin`, Codex's two from `<home>/codex-plugins`. Claude Code's is then kept current; Codex's takes one command after each update. After that the service updates itself: it checks a signed update feed every 6 hours the Mac is awake, tells you when a newer release is out, and `agent-office update` installs it, or the service installs it on its own once you turn that on. There is no downgrade, so fix forward. The app is `~/Applications/Agent Office.app`; your data lives in the home (`~/Library/Application Support/agent-office`) and the log in `~/Library/Logs/agent-office/service.log`. Troubleshooting and releasing are at the end.

## Install From a Release

`<home>` below is the service's folder: `$AGENT_OFFICE_HOME` when you set it (an absolute path), else `~/Library/Application Support/agent-office`.

Releases are public. Find a version on the [releases page](https://github.com/jedibatman/agent-office/releases). The commands below use `0.1.0` as the example version: put the version you picked in the URLs and file names, and use a fresh folder for each download.

```bash
v=0.1.0; mkdir -p <folder> && (cd <folder> && for f in agent-office-$v-aarch64-apple-darwin.tar.gz agent-office-$v-aarch64-apple-darwin.tar.gz.sha256; do curl -fLO https://github.com/jedibatman/agent-office/releases/download/v$v/$f; done)
```

With `gh` installed and logged in, `gh release download v0.1.0 --repo jedibatman/agent-office --dir <folder>` does the same. Download with one of these, not a browser: a browser marks the download with `com.apple.quarantine`, and macOS may then refuse to open the app. `service install` warns when the app carries that mark and prints the `xattr -dr com.apple.quarantine` command that clears it.

```bash
cd <folder> && shasum -a 256 -c agent-office-0.1.0-aarch64-apple-darwin.tar.gz.sha256 && tar -xzf agent-office-0.1.0-aarch64-apple-darwin.tar.gz
```

```bash
"<folder>/agent-office-<version>/Agent Office.app/Contents/MacOS/agent-office" service install
```

The release holds one app, `Agent Office.app`: its `agent-office` is the service and the command line, and its main program posts the notifications. `service install` runs only from the `agent-office` inside an app; a bare binary is refused (exit 1) before anything is written. It does these steps, and is safe to repeat (see `install` in [`launchd.rs`](../crates/agent-office/src/launchd.rs)):

1. Copies the app to `~/Applications/Agent Office.app`, replacing an earlier copy in one step, so a running service keeps going until it restarts. Run from the installed app (for example as `agent-office service install` through the link), it copies nothing. It registers the app with macOS.
2. Links `~/.local/bin/agent-office` to the app's `agent-office`, unless something else is already there, which it leaves alone with a warning. It warns too when `~/.local/bin` isn't on your `PATH`.
3. Moves an older layout: it removes `<home>/bin/agent-office` and `<home>/AgentOfficeNotifier.app`, and points a link that ran the old binary at the app.
4. Writes the Claude Code plugin to `<home>/claude-plugin/` and Codex's two plugins to `<home>/codex-plugins/`, at the binary's own version.
5. Writes the LaunchAgent `~/Library/LaunchAgents/local.agent-office.plist` and restarts the service.
6. Writes the menu bar app's LaunchAgent `~/Library/LaunchAgents/local.agent-office.menu.plist` and restarts the menu. A failure here only warns: the service runs without the menu, and loads it again at its next start.
7. Asks Claude Code to refresh the plugin (see [Upgrading by Hand](#upgrading-by-hand)). It runs nothing of Codex's ([Update Codex's Skill](#update-codexs-skill)).

**Moving from an older layout.** Releases before the one app installed `<home>/bin/agent-office` and `<home>/AgentOfficeNotifier.app`. An updater from those releases can't install an app release: it stops with `signature_mismatch`. Move by hand once, as soon as the first app release is out: download it and run its `service install` as above. Until then, `agent-office update --mode off` stops the older updater from trying; once the app is installed, set the mode back with `agent-office update --mode notify` (or `--mode auto`).

Warnings go to stderr as `{"warning": ...}` lines; install goes on past them. Check what is running with `agent-office --version` and `agent-office service status`, which reports the running service's `version`. Then pair your browser with `agent-office open` (see [guide.md](guide.md#getting-started)).

## Install the Claude Code Plugin

The binary carries the plugin. Every `service install` writes it, with a one-plugin marketplace named `agent-office`, into `<home>/claude-plugin/` (see [`host/claude_code/plugin.rs`](../crates/agent-office/src/host/claude_code/plugin.rs)). Register that folder as the marketplace once, for your user, and install the plugin from it:

```bash
claude plugin marketplace add ~/"Library/Application Support/agent-office/claude-plugin" --scope user
claude plugin install agent-office@agent-office --scope user
claude plugin list
```

Use `"$AGENT_OFFICE_HOME/claude-plugin"` instead if you set that variable. New sessions pick the plugin up; sessions that are already open need `/reload-plugins` or a restart. From then on the plugin Claude Code runs matches the binary on `PATH`. After an update, an open session gets changed skill text when it loads the skill again, which the hooks tell it to do.

The plugin's hooks run `agent-office hook <event>`, so the `agent-office` command must be on your `PATH`. `service install` links it into `~/.local/bin`.

### One-Time Steps for Older Setups

Two older setups need cleaning up once, before the install above.

**A project-scope copy from an early test.** Remove it and its marketplace. Run these in that test folder:

```bash
claude plugin uninstall agent-office@agent-office --scope project
claude plugin marketplace remove agent-office --scope project
```

**A marketplace registered from a checkout of this repo** (how the plugin was installed before releases carried it). Remove that marketplace, then run the install above:

```bash
claude plugin marketplace remove agent-office --scope user
```

## Install the Codex Plugins

Do this once if you use Codex. You add two plugins: `agent-office-hooks` brings your answers into a Codex session, and `agent-office` is the skill that teaches the agent to make pages. Agent Office must be installed first ([Install From a Release](#install-from-a-release)).

Open the Terminal app. Paste each command below, press Return, and wait for it to finish before the next one.

**1. Check that the two commands are there.**

```bash
command -v agent-office
ls ~/.local/bin/codex /opt/homebrew/bin/codex /usr/local/bin/codex
```

The first should print a line that ends in `agent-office`. If it prints nothing, `~/.local/bin` isn't on your `PATH`: add it, then open a new window.

The second looks for `codex` in the three folders Agent Office looks in. One hit is enough, and "No such file or directory" for the others is fine. You need the `codex` command even if you only use Codex in the desktop app, because Agent Office wakes your sessions with it. If there is no hit, install [Codex's CLI](https://learn.chatgpt.com/docs/codex/cli) with Homebrew. Do that too if you have it somewhere else, as with a Node version manager such as nvm: without it, everything works except waking.

**2. Only if you once added Claude Code's agent-office plugin to Codex,** remove it. Its hooks would report your Codex sessions as Claude Code's. If you aren't sure, run `codex plugin list` and look for `agent-office@agent-office`.

```bash
codex plugin remove agent-office@agent-office
```

**3. Tell Codex where the plugins are.** Agent Office has already written them there.

```bash
codex plugin marketplace add ~/"Library/Application Support/agent-office/codex-plugins"
```

If you set `AGENT_OFFICE_HOME`, use `"$AGENT_OFFICE_HOME/codex-plugins"` instead.

**4. Add both plugins.**

```bash
codex plugin add agent-office-hooks@agent-office-codex
codex plugin add agent-office@agent-office-codex
```

**5. Trust the hooks.** Codex runs no hook until you have approved it, and may not say so. Do one of these:

- **In the desktop app:** quit and reopen it, then open Settings > Hooks. Find the hooks of `agent-office-hooks` and trust them, all six.
- **In the CLI:** run `codex`, type `/hooks` and press Return. Find the same six and trust them.

The six are SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, Stop and Interrupt. Each runs a command that holds `agent-office hook --host codex`. You approve them once: this plugin stays the same when Agent Office updates. (Before the first stable release that has it, it may still change, and Codex then asks you again.)

**6. Let sandboxed sessions reach Agent Office.** Skip this if your sessions have full access. Otherwise Codex runs commands in a sandbox with no network, which also keeps `agent-office` from its service: the agent can't publish a page and gets exit code 4. Open Codex's settings file:

```bash
touch ~/.codex/config.toml && open -e ~/.codex/config.toml
```

Add these two lines at the end, and save. If the first line is already there, put only the second one under it.

```toml
[sandbox_workspace_write]
network_access = true
```

We recommend this over full access because commands still can't write files outside the session's workspace. What you give up: every command in those sessions can then reach the internet and other programs' services on this Mac, so it could also send out what it can read. Agent Office is one of those services. A command that reaches it can act on other sessions' pages, and can answer a page as if it were you, so the workspace isn't the whole boundary. If you don't trust your Codex agents that far, leave these lines out: [publishing then stays blocked](#codexs-sandbox). The lines do nothing for a read-only session.

**7. Check it.** Quit and reopen Codex. Start a new session and ask the agent: "Publish a small agent-office test page." Open the page with the link it gives you, or with `agent-office open`. The line under the page's title should say Working or Idle. If it says "Idle, not listening", see [A Codex Session Doesn't Get Its Answers](#a-codex-session-doesnt-get-its-answers).

**Each answer to an idle session uses a little of your Codex plan.** Agent Office wakes the session with one short message, which starts a turn ([what it costs](guide.md#codex-sessions)).

### Codex's Sandbox

Codex's sandbox decides what the agent's commands may do. Whether `agent-office` works in a session depends on it:

| The Session's Setting | Does `agent-office` Work? |
|---|---|
| Read-only | No, exit code 4, whatever `network_access` says |
| Workspace-write, as Codex sets it up | No, exit code 4 |
| Workspace-write with `network_access = true` | Yes. Recommended, and set in step 6 above |
| Full access | Yes, with nothing to change. The agent can then also write anywhere your account can |

In the two settings where it works, a command can also do in Agent Office what your other agents can, and answer as you ([step 6](#install-the-codex-plugins) says what that means).

What is blocked is what the agent runs itself, such as `publish`, `take` and `state`. The hooks run outside the sandbox, so your answers still arrive. You would see an agent that gets your answers but can't put up a page or update one.

A Codex rule that allows `agent-office` isn't enough. It covers only plain commands, and the agent publishes with the page's data in the same command, which a rule doesn't match ([Codex's rules](https://learn.chatgpt.com/docs/agent-configuration/rules)).

### Update Codex's Skill

After each Agent Office update, run this once. Codex keeps its own copy of the skill, and Agent Office doesn't change anything in Codex for you.

```bash
codex plugin add agent-office@agent-office-codex
```

Then start new sessions; an open one goes on with the text it has read. Leave the hooks plugin alone: it doesn't change, and it stays trusted. If you forget this command, answers still arrive, but the agent doesn't know what is new.

### Remove the Codex Plugins

```bash
codex plugin remove agent-office-hooks@agent-office-codex
codex plugin remove agent-office@agent-office-codex
codex plugin marketplace remove agent-office-codex
```

To stop the wakes for one chat, archive it or quit Codex: a closed chat is never woken. If you open it again, a waiting answer wakes it. Interrupting a running turn also holds wakes until your next message. Removing the plugins doesn't stop the wakes of a chat that has already run the hooks, so close it too. New chats are never woken without them. Answers you already gave stay held. `service uninstall` changes nothing in Codex, so run these too if you remove Agent Office.

## Upgrade

The service finds and installs new releases itself, with nothing extra installed: no `gh`, no GitHub account, no token. Builds from `0.1.0-pre.710` and older have no updater: upgrade those by hand once ([Upgrading by Hand](#upgrading-by-hand)), and the service updates itself from then on. The Agent Office menu in the menu bar shows what's available and the last install, and has Check Now, Install and the mode and channel ([guide](guide.md#the-menu-bar)); `agent-office update` does the same from a terminal.

### Modes and Channels

| Mode | What Happens |
|---|---|
| `notify` (the default) | The service checks 2 minutes after it starts and every 6 hours after that, counting only time the Mac is awake (a Mac that sleeps a lot checks less often), and posts one "Update available" notification per new version. You install with `agent-office update`. |
| `auto` (Install Automatically) | Checks the same way and installs a new release on its own at a quiet moment: no unattended run open and no answer from you in the last 10 minutes. Until then it looks again every 5 minutes. If an install fails once the download has started, or the quiet-moment check just before the swap stops it, that version waits for the next timed check. One whose preflight fails, that couldn't be put in place, or that didn't start and was put back, is set aside: only `--to` installs it. A build from source (`0.0.0-dev+<commit>`) never installs on its own; it gets the notification instead. |
| `off` | No timed checks and no notifications. `agent-office update --check` and `agent-office update` still work. |

The `stable` channel follows `vX.Y.Z` releases. The `prerelease` channel follows the newest release of either kind, so it never trails stable. Until you pick one, the channel follows the build you run: a prerelease build follows `prerelease`, a stable build `stable`.

### The `update` Command

| Command | What It Does |
|---|---|
| `agent-office update --check` | Checks now and prints `{version, latest, available, mode, channel, last_error, last_install, plist_outdated}`. Installs nothing. |
| `agent-office update` | Installs the release the channel offers when it is newer than the installed one, and prints `{"installed": "<version>"}`: with the service running, once the new version answers; with it stopped, once the release's `service install` has finished. |
| `agent-office update --to <version>` | Installs that version, even one set aside after a failed preflight. `<version>` must be a version, such as `0.2.0` or `0.2.0-pre.5`; anything else is a usage error. It must be the version the channel offers, and newer than the installed one. |
| `agent-office update --mode off\|notify\|auto` | Sets the mode through the running service and prints `{mode}`. It never checks or installs, so it can't be combined with `--check` or `--to`. |

`--channel stable|prerelease` combines with any of these and stores the channel before anything else runs.

With the service running, the command asks the service, which runs the install; the command waits up to 60 seconds for the service to come back as the new version. With the service stopped, the command does the install itself, but only on a home with an installed service, and ends by running the new release's own `service install`; the new service records how it went when it starts. On that path only the installed `agent-office`, or a build of the same version, may act: any other build is refused with `nothing_to_install` ("run the installed agent-office") before it opens the database, `--check` included, so a newer build run from elsewhere can't migrate the database under the installed one. `--mode` always needs the running service, since the service shows the dialog.

A refusal that installs nothing (`update_running`, `nothing_to_install`) leaves `last_install` as it was.

**Turning on Install Automatically.** `agent-office update --mode auto` shows a dialog on the Mac: "Let Agent Office install signed updates on its own when you're not busy? It restarts itself to finish each one." Only its Turn On button switches automatic installs on. Cancel, no answer in 60 seconds, or another confirm dialog already open leaves the mode as it was, and the command exits 3 with `not_confirmed`. An agent can run the command, and so ask, but only your click turns it on. `off` and `notify` apply at once, with no dialog.

Errors go to stderr as `{code, detail}`, with these exit codes:

| Exit Code | Meaning |
|---|---|
| 0 | Done |
| 1 | The install failed: `fetch_failed`, `download_failed` or `swap_failed` |
| 2 | Bad arguments, such as `--check` with `--to`, `--mode` with either, or a `--to` that isn't a version |
| 3 | Refused: `update_running`, `run_open`, `nothing_to_install`, `bad_signature`, `bad_response`, a failed guard (`checksum_mismatch`, `bad_archive`, `signature_mismatch`, `wrong_version`, `preflight_failed`), or `not_confirmed` |
| 4 | The service can't be reached (`unreachable`, which `--mode` also gives with the service stopped), or it didn't come back as the new version in time (`restart_timeout`) |

### What an Install Checks

Every install runs a fresh check first, then these guards, in order. Nothing is replaced until all of them pass.

1. **The manifest.** Its signature must verify against a public key built into the binary, before the manifest is read at all. Then it must name the channel asked for, a `v<version>` tag, the standard asset name and its GitHub release URL, a SHA-256 and a size of at most 256 MiB.
2. **The download.** HTTPS only, redirects included, within 120 seconds, and stopped at the first byte past the manifest's size.
3. **The archive.** Its SHA-256 must match the manifest. It must hold only plain files and folders under one `agent-office-<version>/` folder: no links, no hard links, no absolute or `..` paths.
4. **The code signatures.** The app's `agent-office`, then the whole app, must meet the code requirements pinned to the project's certificate, and that `agent-office` must report the expected version.
5. **The preflight.** The new binary's `service check` migrates and checks a copy of your database in `<home>/updates/<version>/check/`; the copy is removed once the check ends. A failure sets that version aside: automatic installs never try it again, and only `--to` can.
6. **A record backup** of the database goes in `<home>/backups/` (see [Record Backups](#record-backups)).
7. **No unattended run open** (`run_open` otherwise). From here no new run can start until the restart.

Then the service swaps the new app into `~/Applications` in one rename, keeps the old one in `<home>/updates/previous/`, and exits with code 75, and launchd starts the new app's `agent-office`. If `~/Applications` can't be written, the install stops with `swap_failed` before anything changes. The new service records how the install went (`last_install` in `--check`), removes the kept app, brings the plugin up to its own version and asks Claude Code to refresh it. Open agent sessions reconnect on their own, and the next time answers reach them, their hooks tell them to load a changed skill again; anything else that changed in the plugin needs `/reload-plugins` or a restart. Open Agent Office tabs notice by themselves ([Open Tabs After an Update](guide.md#open-tabs-after-an-update)); only a tab opened before the version that brought this needs one reload by hand.

The database is never rolled back. If the new build can't start at all, the old app may be put back ([When an Update Doesn't Start](#when-an-update-doesnt-start)); any other problem is fixed forward with a newer release ([A New Build Keeps Crashing](#a-new-build-keeps-crashing)).

### When an Update Doesn't Start

Until a new build first serves, the build that installed it keeps the old app in `<home>/updates/previous/Agent Office.app`. If the new build fails before serving (an error or a crash as it opens or migrates the database, or a third start in a row that dies before serving), it checks the database's schema version, read-only:

- **The schema is unchanged** (the usual case: a failed migration changes nothing). The new build puts the old app back in `~/Applications` and exits with code 75, and launchd starts the old build. The old build records `not_applied`, sets the version aside so nothing installs it again on its own, and posts one "Update didn't take": "Update to {version} didn't start, so {old version} is back." This happens for an install you asked for too. `agent-office update --to <version>` tries it again.
- **The schema moved** (a migration got part of the way). Putting the old app back would leave it refusing a newer schema, so the new build stays, posts one "Update couldn't start", and launchd keeps restarting it every 10 seconds. Recover with a manual install of a working release ([Upgrading by Hand](#upgrading-by-hand)) that accepts the database's schema; it starts cleanly and clears the failure. Until then, `agent-office service uninstall` stops the restarts.
- **The old app couldn't be put back** (for example `~/Applications` isn't writable): the same "Update couldn't start" notice, and the same recovery.

A build that dies without an error (an abort or a kill) after moving the schema gets the same one notice on its third start in a row.

If `agent-office update`, run with the service stopped, is interrupted after it moved the installed app aside, `~/Applications` may have no `Agent Office.app`. Move `<home>/updates/previous/Agent Office.app` back into `~/Applications`, then run `agent-office service install` to start it again.

If the database is busy and its schema can't be read, nothing is decided until the next start. A lock clash with another service, a taken port, or a stop by you (Quit, `service stop`, logging out) never counts as a failed start. The database itself is never restored: the [record backups](#record-backups) stay a record. This protects only updates installed by a build that has it, and a build killed before its own code runs (a code-signing kill) is caught by the install's checks instead.

### Upgrading by Hand

The manual steps still work, for example on a Mac whose service won't start:

1. Download and check the new release as in [Install From a Release](#install-from-a-release).
2. [Back up](#back-up) the database. An upgrade may move the schema, and older builds refuse a newer one.
3. Run the `agent-office service install` inside the new release's `Agent Office.app`.

Open Agent Office tabs notice by themselves ([Open Tabs After an Update](guide.md#open-tabs-after-an-update)); only a tab opened before the version that brought this needs one reload by hand.

Step 3 refreshes the plugin too. After the service starts, install runs:

```bash
claude plugin marketplace update agent-office
claude plugin update agent-office@agent-office --scope user
```

A missing `claude` or a failed step is only a warning. On a first install, before the marketplace is registered ([Install the Claude Code Plugin](#install-the-claude-code-plugin)), these warnings are expected. Otherwise, if install warned, run those two commands yourself. Then `/reload-plugins` or restart open sessions.

If you use Codex, run its one command too ([Update Codex's Skill](#update-codexs-skill)).

## Back Up

Keep a release folder: `service uninstall` removes the app, and restarting needs that folder's `service install`.

Stop the service, then copy the database through SQLite:

```sh
agent-office service uninstall
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".backup agent-office.sqlite.backup-$(date +%Y-%m-%d)"
```

`service uninstall` keeps your pages and answers, but removes the app and the `~/.local/bin/agent-office` link. Start the service again from a release folder with `"<folder>/agent-office-<version>/Agent Office.app/Contents/MacOS/agent-office" service install`; in an upgrade, that is the next step.

The images on your pages are stored in the database file too, so this one copy holds them.

Never copy the database file by hand while a `-wal` file is beside it: the copy would miss recent writes. Use SQLite's `.backup`.

### Record Backups

Every update writes a consistent copy of the database to `<home>/backups/agent-office-pre-<version>.sqlite` before it replaces anything, named for the version it installs. The newest 3 are kept. They are a record, like the `.pre-vN` copy: nothing restores them, and a build older than the copy's schema refuses it.

### The `.pre-vN` Copy

A migration that rebuilds a table first copies the database to `agent-office.sqlite.pre-vN` beside it, where `N` is the schema version the migration brings it to (see `backup_before_rebuilds` in [`db.rs`](../crates/ao-core/src/db.rs)). Today only the move to schema 6 (block pages) rebuilds a table, so you may have `agent-office.sqlite.pre-v6`. A copy already there is kept, never replaced. If you need the same migration to run again and want a fresh copy, rename the old one with today's date first:

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
mv agent-office.sqlite.pre-v6 "agent-office.sqlite.pre-v6-$(date +%Y-%m-%d)"
```

### No Downgrade

A build refuses a database whose schema is newer than its own. There is no supported downgrade: if a new build has a problem, fix forward with a newer one. Your backup, the record backups and the `.pre-vN` copy are a record, not a way back. How migrations and the schema version work is in [architecture/storage.md](architecture/storage.md).

**Schema versions 12 to 14** are such changes. The first start of a build that has them adds four columns to the sessions table, one each to the page versions and the answers, and a small settings table, which takes milliseconds. If that build fails to start after that, the start guard can't put the old app back, because the old build would refuse the database. You get one "Update couldn't start" notice, and the fix is a newer release ([When an Update Doesn't Start](#when-an-update-doesnt-start)). Self-update copies the database before it installs. A by-hand `service install` doesn't, so [back up](#back-up) first.

## Service Commands

Each command except `run` prints one JSON line on stdout and exits 0, or prints `{code, detail}` on stderr and exits 1; `service start` also exits 4 (see [`cli/service.rs`](../crates/agent-office/src/cli/service.rs)).

| Command | What It Does |
|---|---|
| `agent-office service install` | Installs the app in `~/Applications` and the LaunchAgent, and starts the service; safe to repeat. Runs only from the `agent-office` inside an app, and refuses if another app sits at that path. |
| `agent-office service uninstall` | Stops the menu bar app and removes its LaunchAgent, then stops the service and removes its LaunchAgent, the `~/.local/bin` link and the app (and an older layout's binary and helper). Pages, answers, the database and `<home>/claude-plugin/` are kept. It refuses when the service's plist names another home, and leaves an app at that path that isn't Agent Office. |
| `agent-office service start` | Starts the installed service (loading its LaunchAgent if needed) and the menu bar app, leaving a running one alone, then waits up to 15 seconds for the service to answer. Prints `{"state": "running", "version"}`. Exits 1 when no service is installed for this home (run `service install`) or `launchctl` fails for the service, and 4 when it doesn't answer in time. A menu that can't be started is a `{"warning": <code>}` on stderr. |
| `agent-office service stop` | Stops the service until the next `service start` or login. Prints `{"stopped": true}`, or `{"stopped": false}` when its job wasn't loaded. Leaves the menu bar app alone. Exits 1 when no service is installed for this home, or `launchctl` fails. |
| `agent-office menu` | Starts the menu bar app, leaving a running one alone. Prints `{"menu": "started"}`. Exits 1 when no service is installed for this home, the app has no main executable, or `launchctl` fails. |
| `agent-office service status` | Reports `state` (`running`, `running (slow)` or `not running`), `pid` and the running service's `version`. |
| `agent-office service check --home <absolute folder>` | Migrates and checks a home's database (integrity and foreign keys) without starting the service. The folder must be an absolute path and is created if missing. Refused while a service holds that home. |
| `agent-office service run` | Runs the service in the foreground, logging to stderr. The LaunchAgent runs this. |

`running (slow)` means the service holds its lock but didn't answer a ping within 10 seconds: it is starting, or stuck. Check the log.

Every start of the installed service writes the menu's plist again when it is missing or out of date, and loads the menu's job when it isn't loaded; a loaded menu, one you quit included, is left alone. A job that is already loaded keeps the definition it was loaded with until the next login or `service install`.

`agent-office open --waiting` opens the browser at the Waiting on You view instead of the page list; it can't be given with a page id (exit 2).

To remove Agent Office, run `agent-office service uninstall`, not the Trash: dragging the app to the Trash leaves both LaunchAgents starting programs that are gone, and the link pointing at nothing. Then delete the home yourself if you want your pages gone too.

The other commands (`publish`, `state`, `delete`, `asset`, `answer`, `reply`, `thread`, `take`, `wait`, `answers`, `quiet-sessions`, `open`, `hook`) are for agents and hooks. They exit with these codes (see [`cli/mod.rs`](../crates/agent-office/src/cli/mod.rs)):

| Exit Code | Meaning |
|---|---|
| 0 | Success |
| 1 | The service failed (a 5xx reply), or output or the browser launch failed |
| 2 | Bad arguments or missing context, such as no session id, or two agent hosts' ids and no way to tell which is this session's (add `--host`) |
| 3 | The service refused the request, or the command did, as `wait` does where it can't help; `{code, detail}` on stderr |
| 4 | The service can't be reached |

`hook` always exits 0, so a hook never fails an agent's turn. `agent-office update` is covered in [The `update` Command](#the-update-command).

## Files and Logs

| Path | What It Is |
|---|---|
| `<home>/agent-office.sqlite` (with `-wal` and `-shm`) | The database |
| `<home>/agent-office.sqlite.pre-vN` | The copy made before a table rebuild |
| `<home>/claude-plugin/` | The plugin marketplace Claude Code installs from |
| `<home>/codex-plugins/` | The plugin marketplace Codex installs from, with both of its plugins |
| `<home>/agent-office.sock`, `<home>/socket-token` | The agents' socket and its token, new on every start |
| `<home>/service.json` | The port the service bound and its pid |
| `<home>/service.lock` | Held while the service runs |
| `<home>/update.lock` | Held while an update installs |
| `<home>/updates/<version>/` | A downloaded release, unpacked and checked there; the newest 2 are kept. The database copy the preflight uses is removed once it ends |
| `<home>/backups/` | The [record backups](#record-backups), one per update; the newest 3 are kept |
| `<home>/update-state.json` | Written just before an update swaps the app; the next start that serves records how the update ended and deletes it. Until then the new build counts its failed starts in it ([When an Update Doesn't Start](#when-an-update-doesnt-start)) |
| `<home>/updates/previous/` | The app an update replaced, kept until the new build serves so it can be put back. `service install` and `service uninstall` remove it |
| `~/Applications/Agent Office.app` | The app: `Contents/MacOS/agent-office` is the installed binary (service and command line), `Contents/MacOS/Agent Office` posts notifications |
| `~/.local/bin/agent-office` | A link to the installed binary |
| `~/Library/LaunchAgents/local.agent-office.plist` | The service's LaunchAgent |
| `~/Library/LaunchAgents/local.agent-office.menu.plist` | The menu bar app's LaunchAgent |
| `~/Library/Logs/agent-office/service.log` | The service log |
| `~/Library/Logs/agent-office/menu.log` | The menu bar app's log |

The home holds data, never the installed app (only downloads and the kept previous app under `updates/`), and is owner-only. The browser UI is at `http://127.0.0.1:4790`, or the port in `AGENT_OFFICE_PORT` when the service started with it. Which process writes each file, and the service's listeners, startup and timers, are in [architecture/runtime.md](architecture/runtime.md).

## Troubleshooting

### The Service Can't Be Reached (Exit Code 4)

An agent command printed `{"code": "unreachable", ...}` and exited 4. Run `agent-office service status`. If it says `not running`, run `agent-office service install`. If it says `running` and the agent is in Codex, the session is probably sandboxed ([Codex's Sandbox](#codexs-sandbox)). If it stays down, read `~/Library/Logs/agent-office/service.log`: the service writes why it stopped there, and launchd restarts it at most every 10 seconds.

### Not Paired

The browser has no session, or its session was removed or expired after 30 days unused. Run `agent-office open`.

### Notifications Don't Show

Open System Settings › Notifications, find Agent Office and switch it on. macOS may never ask: in testing it listed the app there switched off and refused every post until it was switched on by hand. While it is off, the service log shows the notifier exiting with code 3. A rebuilt app may need switching on again.

Since 12/7/2026 the helper's id is `local.agent-office.notify`. The first build with it shows up as a new Agent Office entry to switch on. The older entry (id `local.agent-office.notifier`, stuck with a blank icon) can be switched off. Clear its notifications too: clicking one may no longer open anything.

### A Codex Session Doesn't Get Its Answers

The page says "Idle, not listening", or your answer stays undelivered. Your answers are kept. To hand them over now, open that session in Codex and send it any message. If nothing arrives even then, its hooks aren't running (the first case below): tell it to run `agent-office take --host codex`. Then look for the cause:

- **The hooks aren't trusted.** The agent may have told you `hooks_not_heard` when it published. Open Settings > Hooks in the app, or type `/hooks` in the CLI, and trust all six hooks of `agent-office-hooks`. Then send the session a message. If they aren't listed, add the plugins again ([steps](#install-the-codex-plugins)). If they are trusted already, this version of Codex may not run them.
- **The session is closed.** Codex closes a session when you quit, and may close one about a minute after you click to another chat. Open it again: a waiting answer arrives within about 45 seconds, or at once if you send a message. With no answer waiting, reload the page to see that it is open.
- **You interrupted its last turn.** Codex holds back anything sent to it after that, so Agent Office sends nothing. Your answers go with your next message.
- **Agent Office can't find `codex`.** It looks in `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`, and nowhere else: not in your `PATH`, not in a Node version manager's folders, and not inside the desktop app. Check with `ls ~/.local/bin/codex /opt/homebrew/bin/codex /usr/local/bin/codex`: one hit is enough, and "No such file or directory" for the others is fine. If there is none, install it with Homebrew, even if you have it elsewhere.
- **You set `CODEX_HOME` to a folder other than `~/.codex`.** Agent Office doesn't wake those sessions. Codex's settings in that folder can start programs, and any agent that can reach Agent Office could name a folder of its own. Your answers go with your next message. The same holds for another name of the same folder, such as a link to it. `~/.codex` may itself be a link.
- **The session was woken and left the answer.** It isn't woken again for the same answer, so that no answer can use up turns in a loop. Send it a message.
- **One command has been running for over 30 minutes.** The page can then say "not listening" although the turn is still going. The answer arrives when the command ends.

The service's log says why it held a wake back: look for `wake held back` in `~/Library/Logs/agent-office/service.log`. `wake failed` there means that `codex` couldn't be started or gave an error, which is tried three times. `wake cut off` means that it took over 20 seconds, or that the service stopped meanwhile.

| Reason in the Log | What It Means |
|---|---|
| `closed` | The session isn't open |
| `no_session_records`, `liveness_unknown` | Agent Office can't tell whether it is open. If every session shows this, a Codex update may have moved the files it reads; please report it |
| `no_program` | No `codex` command was found in the three folders it looks in |
| `other_codex_home` | The session's `CODEX_HOME` isn't `~/.codex` |
| `settle`, `wake_out` | Nothing is wrong: the last turn has only just ended, or a wake is on its way |
| `update_hold` | An update is being installed; it is tried again afterwards |
| `bad_session_id` | The id isn't one of Codex's |

### Every Prompt and Stop Is Blocked

The plugin's hooks run the first `agent-office` on `PATH`. An older binary from before M3 has no `hook` command, so it exits 2, which Claude Code reads as "block": every prompt and every stop is blocked. Install the service from a current release, then check that `command -v agent-office` prints the `.local/bin/agent-office` in your home folder. If `service install` warned that something else was at `~/.local/bin/agent-office`, or that `~/.local/bin` isn't on `PATH`, fix that first.

### The Database Is Refused as Newer

The log says `database schema is newer than this build`. A newer build has already migrated the database, and you are running an older one. Install the newer build again (see [No Downgrade](#no-downgrade)).

### An Upgrade Stopped on Missing Rows

The log says the migration stopped because rows "refer to missing rows". The database is unchanged. Rename the `.pre-vN` copy with today's date (see [The `.pre-vN` Copy](#the-pre-vn-copy)) before trying again, so the next try writes a fresh one.

### An Update Check Fails

`agent-office update --check` shows the last check's error as `last_error`, `{code, detail}`; the detail names the HTTP status or the kind of error. A failed check posts no notification, keeps what the last good check found, and the next check runs as usual.

- **`fetch_failed`.** The manifest or its signature couldn't be fetched within 30 seconds, or GitHub answered with an unexpected status. Check the network. The service runs under launchd, whose plist sets no proxy variables, so it uses macOS's manual proxy settings (System Settings › Network › Details › Proxies). The command's own path, with the service stopped, also uses `HTTPS_PROXY` and `NO_PROXY` from your shell. Proxy auto-configuration (PAC), auto-discovery, the bypass list and proxies that need a sign-in aren't supported.
- **`bad_signature`.** No key built into this build verifies the manifest's signature, or the signature file is missing. Once, it can be a check that landed while a release was replacing the feed; the next check corrects it. If it stays, the feed is signed with a key this build doesn't carry: install a newer release by hand ([Upgrading by Hand](#upgrading-by-hand)).
- **`bad_response`.** The manifest is signed but isn't a valid manifest. Nothing installs from it; report it.

### The Plist Is Out of Date

`agent-office update --check` shows `plist_outdated: true`. The LaunchAgent plist on disk differs from what this build writes, for example it lacks `PATH`. An update can't rewrite the plist of the job it runs under. Run `agent-office service install`; run through the link, it uses the installed app and copies nothing.

### A New Build Keeps Crashing

The log shows the service starting and stopping every 10 seconds since an update. A build that fails before serving is put back on its own when the schema is unchanged ([When an Update Doesn't Start](#when-an-update-doesnt-start)); one that serves and crashes later, or that moved the schema, is not. Install a newer release by hand ([Upgrading by Hand](#upgrading-by-hand)). An older release works only if its schema is the same as the database's, since older builds refuse a newer schema. A release from before the app (`<home>/bin` layout) also needs `agent-office service uninstall` with the current CLI first, or the app, the menu job and the link stay behind. Until a fixed release is out, `agent-office service uninstall` stops the loop; if that command itself fails, `launchctl bootout gui/$(id -u)/local.agent-office` does.

### The Plugin Looks Out of Date

Claude Code runs its own cached copy of the plugin. Its folder is the `installPath` for `agent-office@agent-office` in `~/.claude/plugins/installed_plugins.json`. Compare that copy's `skills/agent-office/` with `<home>/claude-plugin/plugin/skills/agent-office/`. If they differ after the update commands in [Upgrading by Hand](#upgrading-by-hand), uninstall and install again:

```bash
claude plugin uninstall agent-office@agent-office --scope user
claude plugin install agent-office@agent-office --scope user
```

Then `/reload-plugins` or restart open sessions.

A conversation that loaded the skill before an update keeps the old text. The next time it is handed answers, or starts again with pages of its own, the hook tells it to load the skill again. To check by hand, compare the `Skill version` line near the top of the two copies.

## Releasing

[`.github/workflows/release.yml`](../.github/workflows/release.yml) builds, signs and publishes releases. Its decisions live in `scripts/release/` ([`guard.sh`](../scripts/release/guard.sh), [`publish.sh`](../scripts/release/publish.sh), [`prune.sh`](../scripts/release/prune.sh), [`notices.sh`](../scripts/release/notices.sh), [`feed.sh`](../scripts/release/feed.sh)), which `sh scripts/release/test.sh` tests. The pipeline step by step is in [architecture/flows.md](architecture/flows.md#release-pipeline). To publish without a new push, for example after a run that failed before it started, run `gh workflow run release.yml --ref main`. It builds `main`'s newest commit, even a docs-only one. On another branch the `release` environment, which admits only `main` and `v*` tags, refuses the run before any step (the guard would refuse too); on a prerelease tag the guard refuses; on a `vX.Y.Z` tag it acts as that tag's push, which recovers a stable release whose run failed to start.

Releases are signed with a self-signed certificate. Its public half is committed in [`macos/signing/`](../macos/signing/), with the code requirements pinned to it. The private key (a `.p12`) and its password live in the owner's 1Password, nowhere else readable. The secrets `MACOS_CODESIGN_P12_BASE64` and `MACOS_CODESIGN_P12_PASSWORD` of the GitHub `release` environment are set from there, and GitHub never shows them again. If the key is lost, make a new self-signed certificate with the same name ("Agent Office Code Signing", which the workflow signs by) and the code-signing key usages, and change the certificate and the two `.req` files in `macos/signing/` together; `cargo test` checks that they match. Every installed build checks a new release against the requirements built into it, so after a certificate change each one refuses updates (`signature_mismatch`) until a release with the new certificate is installed on it by hand ([Upgrading by Hand](#upgrading-by-hand)).

- **Prereleases.** A merge to `main` that changes more than docs publishes a GitHub prerelease, `vX.Y.Z-pre.N`. `THIRD-PARTY-NOTICES.md` counts as more than docs, so a merge that only refreshes the notices still publishes. In a burst of merges only the newest gets one: a run still waiting is replaced by a newer push.
- **Stable releases.** Pushing a `vX.Y.Z` tag on a commit of `main` runs every test suite on that commit ([`test.yml`](../.github/workflows/test.yml)) and, when all pass, publishes a stable release with exactly that number. The tag is the only way to make one. The version stays right if `main` moves on while the run waits, but hold merges all the same (step 6 below).
- **Versions.** They come from git through GitVersion ([`GitVersion.yml`](../GitVersion.yml)). Prereleases count toward the next patch after the last stable tag. A build from source without a stamped version reports `0.0.0-dev+<commit>`, or plain `0.0.0-dev` when git gives no commit.
- **Pruning.** The workflow keeps the newest 20 prereleases, deleting older ones with their tags, and never deletes a stable release or the `update-feed` release.
- **A failed run.** If a release run fails while uploading, delete the draft release it left, then re-run the workflow.
- **Pulling a bad release.** Delete it with `gh release delete v<version> --repo jedibatman/agent-office`. The feed still names it, so installs of it stop at `download_failed` until the next release's `feed` job rebuilds the feed without it. Don't re-run the deleted release's workflow run: its guard would publish it again. A Mac that already installed it needs a newer release (fix forward).

Before the first stable release that carries the Codex hooks plugin, the hands-on test with the owner must have passed (task 8.3 of [Codex answers and waking](roadmap.md#in-progress-and-planned)). That release freezes the plugin: a later change would stop its hooks in every Codex until they are approved again.

To make a stable release:

1. Write its notes in `docs/releases/<version>.md` and merge them. Use full `https://` links, since GitHub shows the text away from the repo. When that file is missing or blank on the tagged commit, the release gets GitHub's generated list of pull requests, which you can edit there afterwards.
2. Compare the notes with what has merged since the last stable tag, and add what is missing. The file takes the place of GitHub's list, so what it leaves out is told nowhere. Look at each pull request's changes, not only its title, above all for input that is now refused:

   ```bash
   git fetch origin --tags && git log --first-parent --format='%h %s: %b' v<last stable>..origin/main
   ```

3. Pick the commit, and check that it carries the notes. Fetch first, or you may tag an older `main`:

   ```bash
   git fetch origin && git rev-parse origin/main && git show origin/main:docs/releases/<version>.md
   ```

4. Run the tests on GitHub, and fix what fails. A tag can't be moved, so find problems before it exists. The run's page names the commit it tested:

   ```bash
   gh workflow run test.yml --ref main
   ```

5. Fetch again, and check that only docs have merged since the commit you tested. If code has, go back to step 2: a prerelease of it may be out, and the guard refuses to publish an older commit over that. Then tag the tested commit by its full SHA, and push the tag:

   ```bash
   git fetch origin && git diff --name-only <sha> origin/main
   git tag v<version> <sha>
   git push origin v<version>
   ```

6. Hold merges until the release is out. For `v0.1.0`, a merge publishes `0.1.1-pre.<n>`, and a Mac that gets it first never sees `0.1.0`.

**When a tag's run fails,** nothing is published, unless only its `feed` job failed: then the release is out, but installed copies aren't offered it yet. Re-run that job. If its code was at fault, fix it on `main`: the merge's own `feed` job rebuilds the feed. Leave the tag alone. For any other failure, nothing is out: if a runner was at fault, such as a job that never got a Mac (GitHub gives up after 15 minutes and marks it cancelled), re-run the failed jobs with `gh run rerun <run-id> --failed`. If the code was, fix it on `main` and tag the next patch number, with the notes file renamed to that number and the version inside it changed. To reuse the number instead, delete the tag (an admin can) before the fix merges. While a failed `v0.1.0` stands, a merge publishes `0.1.1-pre.<n>`, which sorts above `0.1.0`, so Macs on it would never be offered a later `0.1.0`.

**Rehearsing a tag run.** `gh workflow run release.yml --ref v<version>-pre.<n>`, on a prerelease's tag, runs the tests and works out the version as a stable tag's run does. Then the guard refuses it as a prerelease, so the run ends red and publishes nothing. Use it after changing `release.yml` or `test.yml`.

**Update channels.** A Mac on a prerelease installs a stable release like any other, unless a newer prerelease is out by then. If no channel was picked there, it follows stable releases once it is on one ([Modes and Channels](#modes-and-channels)).

Each release holds `agent-office-<version>-aarch64-apple-darwin.tar.gz` and its `.sha256`. The tarball holds `agent-office-<version>/Agent Office.app`, whose `agent-office` (with the web UI and the plugin inside) and the app itself are signed with the project's certificate in [`macos/signing/`](../macos/signing/), plus [`LICENSE`](../LICENSE) and [`THIRD-PARTY-NOTICES.md`](../THIRD-PARTY-NOTICES.md).

**Third-party notices.** The workflow refuses to publish when `THIRD-PARTY-NOTICES.md` is out of date. After any change to `Cargo.lock` or `web/pnpm-lock.yaml` (a Dependabot update included), run `sh scripts/release/notices.sh` and commit the result before merging; `sh scripts/release/notices.sh --check` says whether it is current. A component built into a package's files that the package's own licence doesn't cover (such as the C libraries in Shiki's WebAssembly) goes in [`scripts/release/embedded/`](../scripts/release/embedded/), one file each, naming the package that carries it at the version checked; `notices.sh` fails when that version moves, so recheck the entry then.

### The Update Feed

Installed builds learn of new releases from one GitHub release tagged `update-feed`. It holds `stable.json` (the newest stable release), `prerelease.json` (the newest release of either kind) and a `.minisig` signature beside each. A check is two plain HTTPS downloads of a manifest and its signature; it calls no GitHub API and needs no sign-in.

After the `release` job, the workflow's `feed` job runs [`feed.sh`](../scripts/release/feed.sh). It rebuilds both manifests from the published releases, signs any that changed, verifies each new signature against [`update-keys.pub`](../macos/signing/update-keys.pub), and only then uploads them. It runs whenever the `release` job published, or found the release already out from the same commit, so a re-run repairs a feed whose upload failed; a run with nothing new signs and uploads nothing. Re-run only the failed job, with `gh run rerun <run-id> --failed`: it needs no Mac, while re-running the whole workflow waits for one again. Until the re-run, a manifest or signature can be missing, because an upload deletes the old file first. Feed jobs share one queue, and a newer one replaces one still waiting, so in a burst of releases a cancelled `feed` job is expected and harmless: the job that runs rebuilds the feed from every published release.

**Never delete `update-feed`.** Every installed build reads it. Pruning only looks at releases tagged `v` and a version, so it never touches it. If it is deleted by hand, checks find nothing until the next `feed` job creates it again.

**The update signing key.** The manifests are signed with an Ed25519 minisign key. Its public half is in [`macos/signing/update-keys.pub`](../macos/signing/update-keys.pub) and is built into every binary. The secret key was made with `minisign -G -E`: minisign 2.x makes an SLH-DSA key by default, which the updater refuses. It lives in two places only: a password-protected key file kept off the repo, stored with its password as one item in the owner's 1Password, and the GitHub `release` environment's secrets `UPDATE_SIGNING_KEY` (the key file's contents) and `UPDATE_SIGNING_KEY_PASSWORD`. Only the `feed` job's signing step gets them; the key file it writes in the runner's temp folder is removed when the job ends. The `release` environment admits only runs on `main` or a `v*` tag, so a pull request (one from a fork included) or a run on another branch can't read this key or the code-signing secrets; but a `v*` tag pushed on any commit runs that commit's own workflow with them in reach, before the guard refuses a tag off `main`. Two tag rulesets guard the release tags: `Release tags: no move` stops any `v*` tag from being moved, and `Release tags: keep stable` stops a stable `v*` tag from being deleted (prerelease tags, `v*-pre.*`, are left out, so pruning can delete them); admins can bypass both. Creating tags isn't restricted, since the workflow creates each prerelease's tag, so anyone who can write to the repo can push to `main` or a tag and reach these secrets. Write access is the trust line; today only the owner has it.

To rotate the key, make a new pair the same way and add its public key as a second line in `update-keys.pub`. Ship a release carrying both keys, and once installed builds have it, switch the two secrets to the new key. Drop the old line in a later release. A build accepts a manifest that any of its keys verifies, and `feed.sh` accepts a signature any listed key verifies. If the secret key is lost with no backup, installed builds can't verify new manifests (`bad_signature`), and each Mac must install a release carrying a new key by hand.

**The pinned minisign.** The `feed` job doesn't install minisign from a package manager. Its `Install minisign` step downloads minisign 2.0.1's Linux build from the publisher's GitHub release ([`jedisct1/minisign`](https://github.com/jedisct1/minisign/releases)) and checks the archive against a SHA-256 pinned in [`release.yml`](../.github/workflows/release.yml) before it is unpacked or run, in a step that holds no secret; a mismatch fails the job. To bump it:

1. Download the new `minisign-<version>-linux.tar.gz` and its `.minisig` into an empty folder.
2. Verify them with a minisign you already trust against the publisher's release key, from minisign's README: `minisign -Vm minisign-<version>-linux.tar.gz -P RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3`.
3. Unpack it, check that it still holds `minisign-linux/x86_64/minisign`, the file the step takes, and run that file on x86-64 Linux (on a Mac, `docker run --platform linux/amd64 --network none`). With a throwaway `minisign -G -E` key check that `minisign -S` still signs an Ed25519 key's file prehashed: the second line of the `.minisig`, base64-decoded, starts with `ED`. `feed.sh` refuses any other signature anyway, so a bad bump fails the job before anything is uploaded.
4. Set `MINISIGN_VERSION` and `MINISIGN_SHA256` (`shasum -a 256` of the archive) in that step together, and run `sh scripts/release/test.sh`, which checks the pin's shape and that the checksum is checked before minisign runs.
