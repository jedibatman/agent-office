# Agent Office

A personal, local tool where coding agents put decisions in front of you as pages in your browser, and your answers flow back to the session that asked, even hours later.

Status: M1 (core service), M2 (browser UI), M3 (Claude Code plugin) and page deletion done; their specs are in [openspec/specs/](openspec/specs/). See the [roadmap](docs/roadmap.md).

- Design: [docs/specs/2026-12-03-agent-office-design.md](docs/specs/2026-12-03-agent-office-design.md)
- Reference (how It works, in plain language): [docs/reference/](docs/reference/)
- Plans: OpenSpec changes in [openspec/changes/](openspec/changes/), mapped to milestones in [docs/roadmap.md](docs/roadmap.md)

## Build

Needs Rust, Node 24 and pnpm. The UI is built first, because the release binary embeds `web/dist`:

```sh
pnpm --dir web install --frozen-lockfile
pnpm --dir web build
cargo build --release
```

## Use

```sh
target/release/agent-office service install
agent-office open
```

`service install` copies the binary into Agent Office's home, links `agent-office` into `~/.local/bin`, and starts the service as a LaunchAgent; it is safe to repeat after a rebuild. `agent-office open` opens the page list in your default browser and pairs that browser with the service, which the first use needs; pass a page id to open that page instead. A paired browser stays paired for 30 days after its last use. If a browser shows Not Paired, run `agent-office open` again.

### Deleting Pages

An agent deletes a page its session owns with `agent-office delete <id>` (`--force` for a work page). It is refused with `answers_pending` while answers for the page are still waiting to be taken. In the browser, every page has a Delete button: its confirm step says how many answers haven't reached the session yet, and those are discarded with the page. A deleted page can't be restored; publishing the same id again starts a new page that continues the old page's version numbers.

### Removing a Paired Browser

There is no sign-out yet. A session is removed from the store by hand, which signs that browser out on its next request (it shows Not Paired). The store keeps only a hash of each session's token, with when it was made and last used, so sessions can't be told apart by browser: list them, then delete by last use, or delete them all and pair again with `agent-office open`.

```sh
db=~/"Library/Application Support/agent-office/agent-office.sqlite"   # or $AGENT_OFFICE_HOME/agent-office.sqlite
sqlite3 "$db" "SELECT rowid, datetime(created_ms/1000, 'unixepoch', 'localtime'), datetime(last_seen_ms/1000, 'unixepoch', 'localtime') FROM browser_sessions ORDER BY last_seen_ms DESC;"
sqlite3 "$db" "DELETE FROM browser_sessions WHERE rowid = <rowid>;"   # or: DELETE FROM browser_sessions;
```

The service can stay running while you do this. Clearing the browser's site data for `127.0.0.1` removes its cookie too, but leaves the session in the store until it has been idle for 30 days.

## Install the Claude Code Plugin (Test Folder)

Until M5, install the plugin only at project scope, in one test folder outside this repo. The plugin's hooks run `agent-office hook <event>`, so the `agent-office` CLI must be on your `PATH` (`agent-office service install` links it into `~/.local/bin`).

Run these in the test folder:

```bash
claude plugin marketplace add <path to this repo> --scope project
claude plugin install agent-office@agent-office --scope project
```

Install the service from an M3-or-later build first. The hooks need the `hook` command: an older `agent-office` on `PATH` exits 2, which Claude Code reads as "block", so every prompt and every stop in that folder is blocked.

Sessions that are already open need `/reload-plugins`. M5 installs the plugin user-wide.

Before going back to an older build, uninstall the plugin in the test folder and check it's gone:

```bash
claude plugin uninstall agent-office@agent-office --scope project
claude plugin list
```

An older build also refuses the M3 database (schema version 2); see the rollback steps in [its design](openspec/changes/archive/2026-12-04-add-claude-code-plugin/design.md). Page deletion moves the database to schema version 3; its rollback is in [that change's design](openspec/changes/archive/2026-12-04-add-page-delete/design.md).
