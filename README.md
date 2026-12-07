# Agent Office

A personal, local tool where coding agents put decisions in front of you as pages in your browser, and your answers flow back to the session that asked, even hours later.

Status: M1 (core service), M2 (browser UI), M3 (Claude Code plugin), page deletion, M4 (unattended reopen, Stop and notifications) and the UX polish ([`add-ux-polish`](openspec/changes/archive/2026-12-05-add-ux-polish/)) done; their specs are in [openspec/specs/](openspec/specs/). See the [roadmap](docs/roadmap.md).

- Design: [docs/specs/2026-12-03-agent-office-design.md](docs/specs/2026-12-03-agent-office-design.md)
- Reference (how It works, in plain language): [docs/reference/](docs/reference/)
- Plans: OpenSpec changes in [openspec/changes/](openspec/changes/), mapped to milestones in [docs/roadmap.md](docs/roadmap.md)

## Releases

A merge to `main` that changes more than docs publishes a GitHub prerelease, `vX.Y.Z-pre.N`, for the newest merge of a burst (a run still waiting is replaced by a newer push), built and signed by [`.github/workflows/release.yml`](.github/workflows/release.yml). Pushing a `vX.Y.Z` tag on a commit of `main` publishes a stable release with exactly that number; the tag is the only way to make one. Versions come from git through GitVersion ([`GitVersion.yml`](GitVersion.yml)): prereleases count toward the next patch after the last stable tag. The workflow keeps the newest 20 prereleases and never deletes a stable release. If a release run fails while uploading, delete the draft release it left, then re-run the workflow.

```bash
git tag v0.1.0 origin/main
git push origin v0.1.0
```

Each release holds `agent-office-<version>-aarch64-apple-darwin.tar.gz` (the binary, with the web UI and the plugin inside, and the notifier app, both signed with the project's certificate in [`macos/signing/`](macos/signing/)) and its `.sha256`. A build from source without a stamped version reports `0.0.0-dev+<commit>`.

### Install From a Release

The repo is private, so downloads go through your `gh` login. Find a version with `gh release list --repo jedibatman/agent-office`. The commands below use `0.1.0-pre.3` as the example version: put the version you downloaded in the file names, and use a fresh folder for each download.

```bash
gh release download v0.1.0-pre.3 --repo jedibatman/agent-office --pattern 'agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz*' --dir <folder>
```

```bash
cd <folder> && shasum -a 256 -c agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz.sha256 && tar -xzf agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz
```

```bash
<folder>/agent-office-<version>/bin/agent-office service install
```

`service install` works the same as from a source build: it installs the binary, the notifier and the plugin (below). Check what is running with `agent-office --version` and `agent-office service status`, which reports the running service's `version`. Back up the database first if the release may move its schema (see the Going Back sections: there is no going back, but the backup is a record).

## Build

Needs Rust, Node 24, pnpm and the Xcode command line tools (for `swiftc` and `codesign`). The UI is built first, because the release binary embeds `web/dist`:

```sh
pnpm --dir web install --frozen-lockfile
pnpm --dir web build
cargo build --release
macos/notifier/build.sh
```

The last step builds the notifier helper into `${CARGO_TARGET_DIR:-target}/notifier/AgentOfficeNotifier.app`, signed ad hoc. Build it before `service install`, which copies it from there.

### Design and the App Icon

The visual design system is [`DESIGN.md`](DESIGN.md), in the Google Labs DESIGN.md format: design tokens (colours for light and dark, type, spacing, radii, components) in its YAML front matter, and how to use them in its prose. `web/src/theme.css` mirrors the tokens; the web tests fail if the two drift apart or a text colour pair falls below WCAG AA. Change both together, then check `DESIGN.md` against the format:

```sh
pnpm --dir web design:lint
```

The notifier's icon, `macos/notifier/AppIcon.icns`, is committed, so a build doesn't need to make it. Re-run `macos/notifier/make-icon.sh` whenever an icon master in `web/src/assets/` changes, and commit the new file. It needs macOS's `iconutil` and the web dependencies installed with their Playwright Chromium (`pnpm --dir web exec playwright install chromium`).

## Use

```sh
target/release/agent-office service install
agent-office open
```

`service install` copies the binary into Agent Office's home (`~/Library/Application Support/agent-office`), links `agent-office` into `~/.local/bin`, copies the notifier helper into the home and registers it with macOS (so notifications show its icon), and starts the service as a LaunchAgent; it is safe to repeat after a rebuild. Without a built helper it warns and goes on, keeping any helper installed earlier. `agent-office open` opens the page list in your default browser and pairs that browser with the service, which the first use needs; pass a page id to open that page instead. A paired browser stays paired for 30 days after its last use. If a browser shows Not Paired, run `agent-office open` again.

Upgrading from an earlier build? Back up first (see [Going Back Before Block Pages](#going-back-before-block-pages)).

### The Page List

The list has two layouts, List and Cards. The Layout switch at the end of the toolbar, in the page list and in Waiting on You, flips between them, and the browser remembers the choice (List until you pick).

In List, the list is a table with column headings, one line per page, every field in its own column: the page type as an icon, the title, the repo of the session that made it, its state (a Waiting or Closed pill, or nothing while it's open), the agent as a dot (working, running unattended or idle; the word is in its tooltip and its name), how long ago the page last changed, a Pin toggle (pressed while pinned) and Delete. Icons show their name in a tooltip when you rest on them or tab to them. Waiting rows have a bar in the waiting colour on their left edge, and every second row is striped. Waiting on You sits above All Pages. Search matches every word you type against a page's title, id and session name; the filter shows All, Waiting, Open or Closed pages; the sort is Recently Changed, Newest, Oldest or A to Z. All three live in the address, so Back undoes them.

In Cards, each page is a card in a grid, as many across as fit: a small live drawing of the page, its title, how many answers haven't been delivered yet, the repo and age, then the type, state, agent, Pin and Delete in the same place on every card. A click on the drawing or the title opens the page; hovering or focusing a card doesn't open the page card. Only cards near the screen draw their page.

The table holds still while the pointer or keyboard focus is on it, and the grid while keyboard focus is in it or its delete confirm step is open: changes are counted on the line above instead of moving anything, and apply when you leave or press Show Now. A page deleted meanwhile is greyed in place. Otherwise the grid's cards slide to their new places (they jump when the system asks for reduced motion), and a click on a card that just moved does nothing.

- **Page cards.** Rest the pointer on a row for half a second, or keep keyboard focus on its title as long, and a card beside or below the row shows the page's type, title, state, owner, what its agent is doing, when it changed, answers not yet delivered, whether it's pinned, and a small live drawing of the page. It closes when the pointer or focus leaves, on Escape, on a click elsewhere or when the list scrolls. A click on the type, state or agent cell opens it at once and keeps it open until you close it. Only you open a card: a row that moves under a still pointer opens nothing.
- **Finder.** Command-K (or Control-K) opens it from any screen. Type to narrow, Up and Down to move, Enter to open, Escape to close; focus goes back where it was. On a wide enough window a Preview pane beside the results shows the highlighted page's card.
- **Pins.** A pinned page stays at the top of All Pages and Waiting on You until you press its Pin toggle again, in every open tab.
- **Delete from a row.** Opens the same confirm step as the page's own Delete, as a dialog over the list, naming the page.
- **Clear Closed Pages.** Lists the closed, unpinned pages it will delete, and apart from them the ones it keeps because an answer hasn't reached their session yet. The lists don't change while it's open. Confirming deletes only the pages listed; one an agent reopened, republished or you pinned since is kept, and one that gained an answer since is refused; both are named, and nothing is retried.
- **Toasts.** When a page starts waiting on you, a short note shows at the bottom right for 10 seconds, with Open and Dismiss. It never takes focus or changes the page you're on; the pointer or focus on it keeps it showing. Pages already waiting when the tab loads, and the page you're looking at, get none.
- **Agent indicator.** Working while the session's turn is going, Running Unattended while an unattended run is open, else Idle (a turn with no hook for 30 minutes reads Idle). It shows as a dot in rows and as a dot and a word in each page's made-by line, which also names the session and when the page last changed.
- **Message.** The button in a page's header brings the message box into view and puts focus in it.
- **Try Again.** If a page can't be read, its error line has Try Again, which reads it again.

### Page Types

Agents publish eight types of page: options (pick per question), decisions (approve, reject or defer per change), plan (approve a plan with choices inside it), draft (approve text before it is posted), checks (steps filling in as they run), work (the shared Work Status board), report (a write-up you can comment on) and blocks.

A block page mixes text, callouts, tables and folded groups with typed inputs: one or several picks, text fields, numbers (a box or a slider), dates, yes or no switches, and a pick per table row. A field can show only when an earlier answer calls for it; hidden fields are never sent. Inputs with a default start at it, and Submit names the first input that still needs an answer. The plugin's skill gives agents the block catalogue.

### Reports and Charts

A report page shows an agent's write-up, in Markdown or HTML, and you can comment on any passage. A Markdown report can hold line, bar and scatter charts, which agents write as `chart` code blocks (the plugin's skill gives the format). An agent can keep a chart current during a run by patching its points into the page's live state: the chart redraws in place without a new version, and without moving your scroll, focus, selection or comment highlights. Each chart has a legend when it has two or more series, a hover read-out and Show Table, which lists every point. HTML reports don't draw charts.

### Answering a Page

- **After Submit.** Your picks, Other text, notes and draft edits stay on the form, each pick tagged Submitted, and the answer's row in Answers and Messages lists what it sent. They stay after a reload, and on a closed page they show greyed.
- **Read only while the agent works.** Until the agent replies (a result, a close or a new version) or sets the answer aside, the form is read only and says whether the agent has taken it. Change Answer unlocks it; Submit stays off until you change something.
- **A new version.** It starts from your last answer: picks on items the agent kept unchanged are filled in, with a line saying which version they came from, and everything else starts empty and marked New or Changed. Work you hadn't sent yet wins over this.
- **Item ids.** Agents keep an item's id in the next round only while it asks the same thing, so a pick carries only where it still answers.

### Deleting Pages

An agent deletes a page its session owns with `agent-office delete <id>` (`--force` for a work page). It is refused with `answers_pending` while answers for the page are still waiting to be taken. In the browser, every page has a Delete button: its confirm step says how many answers haven't reached the session yet, and those are discarded with the page. A deleted page can't be restored; publishing the same id again starts a new page that continues the old page's version numbers.

### Notifications

When a page starts waiting on you, the service posts a macOS notification titled "Waiting on you", with the page's title as its body. Clicking it opens the page. Pages already waiting when the service starts don't notify, and a page notifies again only after it stops waiting and starts again. There is no switch in Agent Office; mute or style them in macOS's own settings.

After the first install, open System Settings › Notifications, find Agent Office (the helper's name there) and switch it on. macOS may never ask: in testing it listed the helper there switched off and refused every post until it was switched on by hand. While it is off, the service log (`~/Library/Logs/agent-office/service.log`) shows the helper exiting with code 3. A rebuilt helper may need switching on again. Since 12/7/2026 the helper's id is `local.agent-office.notify`: the first build with it shows up as a new Agent Office entry to switch on, and the older entry (id `local.agent-office.notifier`, stuck with a blank icon) can be switched off. Clear the old entry's notifications too: clicking one may no longer open anything.

### Unattended Reopen

Off by default. When it's on, the service can reopen a Claude Code session that has closed and hand it your answers, so the work goes on without you watching.

**Turning it on.** Open Settings from the header and press Turn On. A macOS dialog asks you to confirm; only its Turn On button switches the setting on, and it gives up after 60 seconds. Keep the Settings tab open until you answer the dialog; if it closes first, the dialog's Turn On does nothing: dismiss the dialog (or wait out its 60 seconds), then press Turn On again. Turning it off needs no confirm. Off stops new runs but doesn't end one already going.

**What starts a run.** An answer, message or comment you make in the browser after turning the setting on, on a page the agent published with `--request-unattended`. Only answers sent on a version that asked for unattended reopen count; a publish without the request withdraws them all. Agents are told to ask for that only where no answer leads to an outside write. Answers made by agents, answers on pages that didn't ask, and answers made before the setting went on never start a run. The session must have run the plugin's hooks before, must have ended its process (a session still open, in a terminal or the app, gets answers through its hooks and `wait` instead), and its transcript must have been quiet for 20 seconds.

**What a run may do.** The run is `claude --resume <session> --print --permission-mode dontAsk --allowedTools "Bash(agent-office:*)"`, started in the session's project folder with the `PATH` its hooks reported. It can use the `agent-office` CLI and whatever your Claude Code allow rules already permit; anything that would need your approval is refused, never asked. Its first message tells it to do what the answers ask, show the result on the page, leave outside writes (pushes, pull requests, work items, chat, cloud changes) for you, and end its turn. That is an instruction, not a lock: your allow rules are the real limit.

**Limits.** At most 8 answers per run, 2 runs at once, and one start per session every 5 minutes. A run is stopped after 15 minutes. An answer whose runs failed or ran out of time 3 times is set aside. Don't open a session in the app while its run is going: both would write to one transcript.

**Stop.** While a run is going, its page shows a banner with a Stop button. Stop ends the run's processes and sets aside the answers it started with and any still waiting for the session that were made before the Stop, including ones the run had picked up but not yet finished. Answers the run already finished stay finished. The stopped run takes nothing more, and answers made after the Stop can start a new run once it has ended.

### Removing a Paired Browser

There is no sign-out yet. A session is removed from the store by hand, which signs that browser out on its next request (it shows Not Paired). The store keeps only a hash of each session's token, with when it was made and last used, so sessions can't be told apart by browser: list them, then delete by last use, or delete them all and pair again with `agent-office open`.

```sh
db=~/"Library/Application Support/agent-office/agent-office.sqlite"   # or $AGENT_OFFICE_HOME/agent-office.sqlite
sqlite3 "$db" "SELECT rowid, datetime(created_ms/1000, 'unixepoch', 'localtime'), datetime(last_seen_ms/1000, 'unixepoch', 'localtime') FROM browser_sessions ORDER BY last_seen_ms DESC;"
sqlite3 "$db" "DELETE FROM browser_sessions WHERE rowid = <rowid>;"   # or: DELETE FROM browser_sessions;
```

The service can stay running while you do this. Clearing the browser's site data for `127.0.0.1` removes its cookie too, but leaves the session in the store until it has been idle for 30 days.

## Install the Claude Code Plugin

The binary carries the plugin. Every `service install` writes it, with a one-plugin marketplace named `agent-office`, into `<home>/claude-plugin/` at the binary's own version, and then runs `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user` (a missing `claude` or a failure is only a warning). Once the marketplace is registered from that folder (Moving the Plugin Marketplace, below), the plugin Claude Code runs always matches the binary on `PATH`.

From M5 to M6 the plugin was installed for your user from the main checkout of this repo, so it runs in every Claude Code session. Keep the main checkout on `main`: Claude Code installs from whatever it has checked out. The plugin's hooks run `agent-office hook <event>`, so the `agent-office` CLI must be on your `PATH` (`agent-office service install` links it into `~/.local/bin`).

Install the service from an M3-or-later build first. The hooks need the `hook` command: an older `agent-office` on `PATH` exits 2, which Claude Code reads as "block", so every prompt and every stop is blocked.

If an earlier test left a project-scope copy, remove it and its marketplace first. Run these in that test folder:

```bash
claude plugin uninstall agent-office@agent-office --scope project
claude plugin marketplace remove agent-office --scope project
```

Then install it for your user:

```bash
claude plugin marketplace add <path to the main checkout> --scope user
claude plugin install agent-office@agent-office --scope user
claude plugin list
```

New sessions pick it up; sessions that are already open need `/reload-plugins` or a restart.

### Moving the Plugin Marketplace

Once, after installing a build that carries the plugin, register the marketplace from the service home (`~/Library/Application Support/agent-office`, or `$AGENT_OFFICE_HOME` when you set it) instead of the checkout:

```bash
claude plugin marketplace remove agent-office --scope user
```

```bash
claude plugin marketplace add ~/"Library/Application Support/agent-office/claude-plugin" --scope user
```

```bash
claude plugin install agent-office@agent-office --scope user
```

Then check `claude plugin list` and `/reload-plugins` in open sessions. From then on each `service install` keeps it current; the Refresh After a Merge steps below are only for a marketplace still on the checkout.

### Refresh After a Merge

Claude Code runs its own cached copy of the plugin, so a merge that changes `plugin/` reaches sessions only after a refresh. Update the main checkout first (`git -C <path to the main checkout> pull --ff-only` on `main`), then:

```bash
claude plugin marketplace update agent-office
claude plugin update agent-office@agent-office --scope user
```

Check that the installed copy matches `main`: Claude Code records the copy's folder as `installPath` for `agent-office@agent-office` in `~/.claude/plugins/installed_plugins.json`; compare its `skills/agent-office/` folder with `plugin/skills/agent-office/` on `origin/main`. The plugin's version stays 0.1.0, so the update can leave the old copy in place; if the installed skill didn't change, uninstall and install again:

```bash
claude plugin uninstall agent-office@agent-office --scope user
claude plugin install agent-office@agent-office --scope user
```

Then `/reload-plugins` or restart open sessions.

## Going Back Before Block Pages

Block pages move the database to schema version 6, which older builds refuse. The upgrade rebuilds the `pages` table, so just before it, the service copies the database as it was to `agent-office.sqlite.pre-v6` beside it (a copy already there is kept). Still back the database up through SQLite before installing it:

```sh
agent-office service uninstall
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".backup agent-office.sqlite.pre-blocks-backup"
```

If the upgrade stops with an error saying rows "refer to missing rows", the database is unchanged: rename `agent-office.sqlite.pre-v6` with today's date, as below, before trying again, so a later upgrade writes a fresh backup.

To go back, run `agent-office service uninstall`, then either restore the copy the upgrade made (or your own backup), which loses everything since:

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".restore agent-office.sqlite.pre-v6"
```

or undo the schema change and keep your other pages (block pages are deleted, with their versions, state and answers, and their ids keep counting versions if published again):

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite <<'SQL'
PRAGMA foreign_keys = OFF; BEGIN;
INSERT OR REPLACE INTO deleted_pages (id, last_version, deleted_ms) SELECT id, current_version, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM pages WHERE type = 'blocks';
DELETE FROM answers WHERE page_id IN (SELECT id FROM pages WHERE type = 'blocks');
DELETE FROM page_state WHERE page_id IN (SELECT id FROM pages WHERE type = 'blocks');
DELETE FROM page_versions WHERE page_id IN (SELECT id FROM pages WHERE type = 'blocks');
DELETE FROM pages WHERE type = 'blocks';
CREATE TABLE pages_v5 (
    id                           TEXT    PRIMARY KEY NOT NULL
                                         CHECK (length(id) BETWEEN 1 AND 64 AND id NOT GLOB '*[^a-z0-9-]*'),
    type                         TEXT    NOT NULL
                                         CHECK (type IN ('options', 'decisions', 'plan', 'draft', 'checks', 'work', 'report')),
    title                        TEXT    NOT NULL,
    session_id                   TEXT    NOT NULL,
    current_version              INTEGER NOT NULL CHECK (current_version >= 1),
    created_ms                   INTEGER NOT NULL,
    unattended_requested_version INTEGER,
    last_stop_ms                 INTEGER,
    pinned_ms                    INTEGER,
    updated_ms                   INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO pages_v5 (id, type, title, session_id, current_version, created_ms, unattended_requested_version, last_stop_ms, pinned_ms, updated_ms)
SELECT id, type, title, session_id, current_version, created_ms, unattended_requested_version, last_stop_ms, pinned_ms, updated_ms FROM pages;
DROP TABLE pages;
ALTER TABLE pages_v5 RENAME TO pages;
CREATE INDEX pages_by_session ON pages (session_id);
PRAGMA user_version = 5; COMMIT;
SQL
```

Either way, then rename the copy with today's date, so that a later upgrade writes a fresh one:

```sh
mv agent-office.sqlite.pre-v6 "agent-office.sqlite.pre-v6-$(date +%Y-%m-%d)"
```

Then install the older build with its own `service install`, and reload any open Agent Office tabs. Never copy the database file by hand while a `-wal` file is beside it.

## Going Back Before the UX Polish

The UX polish adds when each page was pinned and when it last changed, moving the database to schema version 5, which older builds refuse. From a version-6 database, first go back before block pages (above). Before installing the UX polish build, stop the service and back the database up through SQLite:

```sh
agent-office service uninstall
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".backup agent-office.sqlite.pre-ux-backup"
```

To go back, run `agent-office service uninstall`, then either restore the backup, which loses everything since:

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".restore agent-office.sqlite.pre-ux-backup"
```

or undo the schema change and keep your pages (pins are lost, and when you upgrade again each page's last change falls back to its last publish):

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite "ALTER TABLE pages DROP COLUMN pinned_ms; ALTER TABLE pages DROP COLUMN updated_ms; PRAGMA user_version = 4;"
```

Then install the M4 build with its own `service install`, and reload any open Agent Office tabs. Never copy the database file by hand while a `-wal` file is beside it.

## Going Back Before M4

M4 (unattended reopen and notifications) moves the database to schema version 4, which older builds refuse. From a version-5 database, first go back before the UX polish (above). The upgrade also clears any unattended request a page carried from before M4, since you were never shown it; agents ask again on their next publish. Before installing M4, stop the service and back the database up through SQLite:

```sh
agent-office service uninstall
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".backup agent-office.sqlite.pre-m4-backup"
```

To go back, run `agent-office service uninstall` from the M4 build (it also removes the notifier helper from the home), then either restore the backup, which loses everything since:

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite ".restore agent-office.sqlite.pre-m4-backup"
```

or undo the schema change and keep your pages:

```sh
cd ~/"Library/Application Support/agent-office"   # or $AGENT_OFFICE_HOME
sqlite3 -bail agent-office.sqlite "BEGIN; DROP TABLE unattended_setting; ALTER TABLE pages ADD COLUMN confirmed_version INTEGER; ALTER TABLE pages ADD COLUMN confirmed_ms INTEGER; ALTER TABLE sessions DROP COLUMN path_env; DROP INDEX runs_by_session_started; ALTER TABLE runs DROP COLUMN pid; ALTER TABLE runs DROP COLUMN stopped_ms; ALTER TABLE answers DROP COLUMN on_requested; PRAGMA user_version = 3; COMMIT;"
```

Then install the older build with its own `service install`. If the helper is still there, remove `~/Library/Application Support/agent-office/AgentOfficeNotifier.app`. Never copy the database file by hand while a `-wal` file is beside it.
