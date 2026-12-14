# Agent Office Operations

Install from a GitHub release (no login needed), run the release's `agent-office service install`, and register the Claude Code plugin once from `<home>/claude-plugin`; every later `service install` keeps it current. To upgrade, back up the database, then run the new release's `service install`; there is no downgrade, so fix forward. Files live in the home (`~/Library/Application Support/agent-office`) and the log in `~/Library/Logs/agent-office/service.log`. Troubleshooting and releasing are at the end.

## Install From a Release

`<home>` below is the service's folder: `$AGENT_OFFICE_HOME` when you set it (an absolute path), else `~/Library/Application Support/agent-office`.

Releases are public. Find a version on the [releases page](https://github.com/jedibatman/agent-office/releases). The commands below use `0.1.0-pre.3` as the example version: put the version you picked in the URLs and file names, and use a fresh folder for each download.

```bash
v=0.1.0-pre.3; mkdir -p <folder> && (cd <folder> && for f in agent-office-$v-aarch64-apple-darwin.tar.gz agent-office-$v-aarch64-apple-darwin.tar.gz.sha256; do curl -fLO https://github.com/jedibatman/agent-office/releases/download/v$v/$f; done)
```

With `gh` installed and logged in, `gh release download v0.1.0-pre.3 --repo jedibatman/agent-office --dir <folder>` does the same.

```bash
cd <folder> && shasum -a 256 -c agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz.sha256 && tar -xzf agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz
```

```bash
<folder>/agent-office-<version>/bin/agent-office service install
```

`service install` does these steps, and is safe to repeat (see `install` in [`launchd.rs`](../crates/agent-office/src/launchd.rs)):

1. Copies the binary to `<home>/bin/agent-office`.
2. Links `~/.local/bin/agent-office` to it, unless something else is already there, which it leaves alone with a warning. It warns too when `~/.local/bin` isn't on your `PATH`.
3. Copies the notifier helper from beside the binary (`agent-office-<version>/notifier/` in a release) to `<home>/AgentOfficeNotifier.app` and registers it with macOS. With no helper there it warns and keeps any helper installed earlier.
4. Writes the Claude Code plugin to `<home>/claude-plugin/`, at the binary's own version.
5. Writes the LaunchAgent `~/Library/LaunchAgents/local.agent-office.plist` and restarts the service.
6. Asks Claude Code to refresh the plugin (see [Upgrade](#upgrade)).

Warnings go to stderr as `{"warning": ...}` lines; install goes on past them. Check what is running with `agent-office --version` and `agent-office service status`, which reports the running service's `version`. Then pair your browser with `agent-office open` (see [guide.md](guide.md#getting-started)).

## Install the Claude Code Plugin

The binary carries the plugin. Every `service install` writes it, with a one-plugin marketplace named `agent-office`, into `<home>/claude-plugin/` (see [`host/claude_code/plugin.rs`](../crates/agent-office/src/host/claude_code/plugin.rs)). Register that folder as the marketplace once, for your user, and install the plugin from it:

```bash
claude plugin marketplace add ~/"Library/Application Support/agent-office/claude-plugin" --scope user
claude plugin install agent-office@agent-office --scope user
claude plugin list
```

Use `"$AGENT_OFFICE_HOME/claude-plugin"` instead if you set that variable. New sessions pick the plugin up; sessions that are already open need `/reload-plugins` or a restart. From then on the plugin Claude Code runs matches the binary on `PATH`.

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

## Upgrade

1. Download and check the new release as in [Install From a Release](#install-from-a-release).
2. [Back up](#back-up) the database. An upgrade may move the schema, and older builds refuse a newer one.
3. Run the new release's `agent-office service install`.
4. Reload any open Agent Office tabs.

Step 3 refreshes the plugin too. After the service starts, install runs:

```bash
claude plugin marketplace update agent-office
claude plugin update agent-office@agent-office --scope user
```

A missing `claude` or a failed step is only a warning. On a first install, before the marketplace is registered ([Install the Claude Code Plugin](#install-the-claude-code-plugin)), these warnings are expected. Otherwise, if install warned, run those two commands yourself. Then `/reload-plugins` or restart open sessions.

## Back Up

Keep a release folder: `service uninstall` removes the installed binary, and restarting needs that folder's `service install`.

Stop the service, then copy the database through SQLite:

```sh
agent-office service uninstall
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".backup agent-office.sqlite.backup-$(date +%Y-%m-%d)"
```

`service uninstall` keeps your pages and answers, but removes the installed binary and the `~/.local/bin/agent-office` link. Start the service again from a release folder with `<folder>/agent-office-<version>/bin/agent-office service install`; in an upgrade, that is the next step.

Never copy the database file by hand while a `-wal` file is beside it: the copy would miss recent writes. Use SQLite's `.backup`.

### The `.pre-vN` Copy

A migration that rebuilds a table first copies the database to `agent-office.sqlite.pre-vN` beside it, where `N` is the schema version the migration brings it to (see `backup_before_rebuilds` in [`db.rs`](../crates/ao-core/src/db.rs)). Today only the move to schema 6 (block pages) rebuilds a table, so you may have `agent-office.sqlite.pre-v6`. A copy already there is kept, never replaced. If you need the same migration to run again and want a fresh copy, rename the old one with today's date first:

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
mv agent-office.sqlite.pre-v6 "agent-office.sqlite.pre-v6-$(date +%Y-%m-%d)"
```

### No Downgrade

A build refuses a database whose schema is newer than its own. There is no supported downgrade: if a new build has a problem, fix forward with a newer one. Your backup and the `.pre-vN` copy are a record, not a way back. How migrations and the schema version work is in [architecture/storage.md](architecture/storage.md).

## Service Commands

Each command except `run` prints one JSON line on stdout and exits 0, or prints `{code, detail}` on stderr and exits 1 (see [`cli/service.rs`](../crates/agent-office/src/cli/service.rs)).

| Command | What It Does |
|---|---|
| `agent-office service install` | Installs the LaunchAgent and starts it; safe to repeat. |
| `agent-office service uninstall` | Stops the service and removes the LaunchAgent, the `~/.local/bin` link, the installed binary and the notifier helper. Pages, answers, the database and `<home>/claude-plugin/` are kept. |
| `agent-office service status` | Reports `state` (`running`, `running (slow)` or `not running`), `pid` and the running service's `version`. |
| `agent-office service check --home <absolute folder>` | Migrates and checks a home's database (integrity and foreign keys) without starting the service. The folder must be an absolute path and is created if missing. Refused while a service holds that home. |
| `agent-office service run` | Runs the service in the foreground, logging to stderr. The LaunchAgent runs this. |

`running (slow)` means the service holds its lock but didn't answer a ping within 10 seconds: it is starting, or stuck. Check the log.

The other commands (`publish`, `state`, `delete`, `answer`, `reply`, `thread`, `take`, `wait`, `answers`, `open`, `hook`) are for agents and hooks. They exit with these codes (see [`cli/mod.rs`](../crates/agent-office/src/cli/mod.rs)):

| Exit Code | Meaning |
|---|---|
| 0 | Success |
| 1 | The service failed (a 5xx reply), or output or the browser launch failed |
| 2 | Bad arguments or missing context |
| 3 | The service refused the request; `{code, detail}` on stderr |
| 4 | The service can't be reached |

`hook` always exits 0, so a hook never fails a Claude Code turn.

## Files and Logs

| Path | What It Is |
|---|---|
| `<home>/agent-office.sqlite` (with `-wal` and `-shm`) | The database |
| `<home>/agent-office.sqlite.pre-vN` | The copy made before a table rebuild |
| `<home>/bin/agent-office` | The installed binary |
| `<home>/AgentOfficeNotifier.app` | The notifier helper |
| `<home>/claude-plugin/` | The plugin marketplace Claude Code installs from |
| `<home>/agent-office.sock`, `<home>/socket-token` | The agents' socket and its token, new on every start |
| `<home>/service.json` | The port the service bound and its pid |
| `<home>/service.lock` | Held while the service runs |
| `~/.local/bin/agent-office` | A link to the installed binary |
| `~/Library/LaunchAgents/local.agent-office.plist` | The LaunchAgent |
| `~/Library/Logs/agent-office/service.log` | The service log |

The home is owner-only. The browser UI is at `http://127.0.0.1:4790`, or the port in `AGENT_OFFICE_PORT` when the service started with it. Which process writes each file, and the service's listeners, startup and timers, are in [architecture/runtime.md](architecture/runtime.md).

## Troubleshooting

### The Service Can't Be Reached (Exit Code 4)

An agent command printed `{"code": "unreachable", ...}` and exited 4. Run `agent-office service status`. If it says `not running`, run `agent-office service install`. If it stays down, read `~/Library/Logs/agent-office/service.log`: the service writes why it stopped there, and launchd restarts it at most every 10 seconds.

### Not Paired

The browser has no session, or its session was removed or expired after 30 days unused. Run `agent-office open`.

### Notifications Don't Show

Open System Settings › Notifications, find Agent Office and switch it on. macOS may never ask: in testing it listed the helper there switched off and refused every post until it was switched on by hand. While it is off, the service log shows the helper exiting with code 3. A rebuilt helper may need switching on again.

Since 12/7/2026 the helper's id is `local.agent-office.notify`. The first build with it shows up as a new Agent Office entry to switch on. The older entry (id `local.agent-office.notifier`, stuck with a blank icon) can be switched off. Clear its notifications too: clicking one may no longer open anything.

If `service install` warned that no helper was found, the release or build had none beside the binary. Notifications stay off until a helper is installed.

### Every Prompt and Stop Is Blocked

The plugin's hooks run the first `agent-office` on `PATH`. An older binary from before M3 has no `hook` command, so it exits 2, which Claude Code reads as "block": every prompt and every stop is blocked. Install the service from a current release, then check that `command -v agent-office` prints the `.local/bin/agent-office` in your home folder. If `service install` warned that something else was at `~/.local/bin/agent-office`, or that `~/.local/bin` isn't on `PATH`, fix that first.

### The Database Is Refused as Newer

The log says `database schema is newer than this build`. A newer build has already migrated the database, and you are running an older one. Install the newer build again (see [No Downgrade](#no-downgrade)).

### An Upgrade Stopped on Missing Rows

The log says the migration stopped because rows "refer to missing rows". The database is unchanged. Rename the `.pre-vN` copy with today's date (see [The `.pre-vN` Copy](#the-pre-vn-copy)) before trying again, so the next try writes a fresh one.

### The Plugin Looks Out of Date

Claude Code runs its own cached copy of the plugin. Its folder is the `installPath` for `agent-office@agent-office` in `~/.claude/plugins/installed_plugins.json`. Compare that copy's `skills/agent-office/` with `<home>/claude-plugin/plugin/skills/agent-office/`. If they differ after the update commands in [Upgrade](#upgrade), uninstall and install again:

```bash
claude plugin uninstall agent-office@agent-office --scope user
claude plugin install agent-office@agent-office --scope user
```

Then `/reload-plugins` or restart open sessions.

## Releasing

[`.github/workflows/release.yml`](../.github/workflows/release.yml) builds, signs and publishes releases. Its decisions live in `scripts/release/` ([`guard.sh`](../scripts/release/guard.sh), [`publish.sh`](../scripts/release/publish.sh), [`prune.sh`](../scripts/release/prune.sh), [`notices.sh`](../scripts/release/notices.sh)), which `sh scripts/release/test.sh` tests. The pipeline step by step is in [architecture/flows.md](architecture/flows.md#release-pipeline). To publish without a new push, for example after a run that failed before it started, run `gh workflow run release.yml --ref main`. It builds `main`'s newest commit, even a docs-only one. On another branch or a prerelease tag the guard refuses; on a `vX.Y.Z` tag it acts as that tag's push, which recovers a stable release whose run failed to start.

Releases are signed with a self-signed certificate. Its public half is committed in [`macos/signing/`](../macos/signing/), with the code requirements pinned to it. The private key (a `.p12`) and its password live in the owner's 1Password, nowhere else readable. The repo secrets `MACOS_CODESIGN_P12_BASE64` and `MACOS_CODESIGN_P12_PASSWORD` are set from there, and GitHub never shows them again. If the key is lost, make a new self-signed certificate with the same name ("Agent Office Code Signing", which the workflow signs by) and the code-signing key usages, and change all three files in `macos/signing/` together; `cargo test` checks that they match.

- **Prereleases.** A merge to `main` that changes more than docs publishes a GitHub prerelease, `vX.Y.Z-pre.N`. `THIRD-PARTY-NOTICES.md` counts as more than docs, so a merge that only refreshes the notices still publishes. In a burst of merges only the newest gets one: a run still waiting is replaced by a newer push.
- **Stable releases.** Pushing a `vX.Y.Z` tag on a commit of `main` publishes a stable release with exactly that number. The tag is the only way to make one.
- **Versions.** They come from git through GitVersion ([`GitVersion.yml`](../GitVersion.yml)). Prereleases count toward the next patch after the last stable tag. A build from source without a stamped version reports `0.0.0-dev+<commit>`.
- **Pruning.** The workflow keeps the newest 20 prereleases and never deletes a stable release.
- **A failed run.** If a release run fails while uploading, delete the draft release it left, then re-run the workflow.

To make a stable release:

```bash
git tag v0.1.0 origin/main
git push origin v0.1.0
```

Each release holds `agent-office-<version>-aarch64-apple-darwin.tar.gz` and its `.sha256`. The tarball holds the binary (with the web UI and the plugin inside) and the notifier app, both signed with the project's certificate in [`macos/signing/`](../macos/signing/), plus [`LICENSE`](../LICENSE) and [`THIRD-PARTY-NOTICES.md`](../THIRD-PARTY-NOTICES.md).

**Third-party notices.** The workflow refuses to publish when `THIRD-PARTY-NOTICES.md` is out of date. After any change to `Cargo.lock` or `web/pnpm-lock.yaml` (a Dependabot update included), run `sh scripts/release/notices.sh` and commit the result before merging; `sh scripts/release/notices.sh --check` says whether it is current.
