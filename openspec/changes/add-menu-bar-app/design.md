# Design: Add Menu Bar App

## Context

See `proposal.md` for why. Sources: the owner's request of 12/11/2026 and answers on `add-menu-bar-app-decisions` (v1, D1); [`add-self-update`](../archive/2026-12-14-add-self-update/) as replanned on 12/11/2026 (its D1 replan, D4 swap, D6 browser routes and Last Install wording, D7 `plist_outdated`, D8 notifications, D9 `--mode`); `docs/architecture/` (`concepts.md`, `security.md`, `runtime.md`, `bindings/platform/`); the main specs `browser-access`, `browser-api`, `browser-ui`, `notifications`, `unattended-reopen`, `service-lifecycle` and `cli`; `macos/notifier/`; `crates/agent-office/src/launchd.rs`. An independent subagent worked the design questions from the code and specs before the decisions page went out; it agreed on every recommendation except one (D1, question 5). After the owner's plan answer (D1, Plan Page), a second independent read compared ways for Agent Office to be an app the owner opens (D14). On 12/16/2026 the owner added the self-update start guard (`add-update-start-guard-decisions` v1, D15). Nothing here comes from It.

**Shape of the change.** A self-update whose new build can't start is put back (D15). Agent Office becomes one Mac app, `~/Applications/Agent Office.app`, holding the service and CLI binary and the notifier, which grows into a menu bar app run by a second LaunchAgent (D14). Opening the app starts Agent Office and shows the menu; a self-update replaces the whole app in one rename. The notifier becomes a Swift package. The app is a paired client of the Owner Channel. Three small CLI commands (`service start`, `service stop`, `menu`) and `open --waiting`, the menu's plist in install and uninstall, the browser's Unattended switch made read-only, and the docs.

## Goals / Non-Goals

**Goals:**
- The owner sees what waits and the update state at a glance in the menu bar, and acts on updates and Unattended Reopen without a browser screen.
- Owner-only turn-ons stay behind the service's own Confirm on your Mac dialog.
- Agent Office is one app the owner can open from Spotlight, Finder or the Dock: opening it starts it if stopped and shows the menu (D14).
- Quitting from the menu stops Agent Office; opening the app starts it again.
- A self-update replaces the whole app in one step, so nothing is ever half swapped (D14).

**Non-Goals:**
- Answering pages in the menu (the browser stays the place to answer).
- Restart Service, open unattended runs with Stop, Open Log, or a warning when notifications are off (later changes; D1 question 1).
- Other platforms' status menus (the platform contract makes room; D6).
- First install for other people (a disk image, notarisation; `add-self-update` D1 keeps it a follow-up): the owner installs from the release tarball.
- Dragging the app to the Trash as a way to uninstall (`agent-office service uninstall` stays the way; Risks).

## Decisions

### D1. Owner Choices (12/11/2026)

On the page `add-menu-bar-app-decisions` (v1) the owner answered eleven questions, all with the recommended option except question 2:

| # | Question | Answer |
|---|---|---|
| 1 | What the first menu holds | Update status and actions; update mode and channel; Waiting on You; Open Agent Office; Unattended Reopen; service status and Start. Not Restart Service. |
| 2 | What Quit means | **Quit stops Agent Office** (the service too), not the recommended Quit Menu Only (D9) |
| 3 | How it starts and lives | Grow the notifier, run by its own LaunchAgent (D2) |
| 4 | How it talks to the service | The Owner Channel, paired (D3) |
| 5 | Turning on automatic installs or Unattended Reopen | Keep the service's dialog (D5). The independent reviewer, reading the pre-replan `add-self-update`, would have left automatic installs without one; the replan's "Turning On Automatic Installs Needs the Owner" already shows it, so the menu inherits it. |
| 6 | Where it sits in the architecture | A second face of the Owner UI, plus an optional Status Menu platform capability (D6) |
| 7 | The browser's Unattended switch | Shown read-only, changed from the menu (D10) |
| 8 | Update notifications | Kept, one per version; a click opens the menu (D11) |
| 9 | Icon | Count when waiting (D7) |
| 10 | Menu shape | One native menu with sections (D7) |
| 11 | Waiting pages | List up to 5 (D7) |

**Plan Page (`add-menu-bar-app-plan` v1, 12/11/2026).** The owner approved the plan, chose **Ask First** before Quit (Q1, D9), and on Q2 (how to open Agent Office again after Quit) answered in their own words that the plan should aim at the ideal end state rather than at how to split changes, taking the chance to do it now. Following the approval rules, that answer is a redirect: D14 is the redraft, asked again as Q3 on plan v2.

**Plan Page (`add-menu-bar-app-plan` v3, 12/11/2026).** The owner approved the redrafted plan: Q3 **One App Holding Everything** (D14) and Q1 **Ask First** (D9).

**Start Guard (`add-update-start-guard-decisions` v1, 12/16/2026).** The owner decided to fold a self-update start guard into this change (D15), partly relaxing fail-forward; the plan goes back for approval with it.

**Plan Page (`add-menu-bar-app-plan` v4, 12/16/2026).** The owner approved the revised plan with the start guard (D15) and the deltas against the specs in force.

### D2. One App, Two LaunchAgents

The app's main executable (`Agent Office.app/Contents/MacOS/Agent Office`, today's notifier, D14) gains a third verb, `menu`; `post` and `post-update` stay as they are, and a launch with no arguments is an open (D14).

**The menu's LaunchAgent.** `service install` writes `~/Library/LaunchAgents/local.agent-office.menu.plist` (`launchd::render_menu_plist(t)`, a pure function of the `Targets`): `Label` `local.agent-office.menu`; `ProgramArguments` `[~/Applications/Agent Office.app/Contents/MacOS/Agent Office, menu]` (expanded); `RunAtLoad` true; `AssociatedBundleIdentifiers` `[local.agent-office.notify]`; `KeepAlive` `{SuccessfulExit: false}` (restarted after a crash or a non-zero exit, never after a clean exit); `ThrottleInterval` 10; `LimitLoadToSessionType` `Aqua`; `ProcessType` `Interactive`; `EnvironmentVariables` `{AGENT_OFFICE_HOME: <home>}`; stdout and stderr to `~/Library/Logs/agent-office/menu.log`. Install writes it after the service's plist and bootstraps it (booting out a loaded one first, as for the service); a failure to bootstrap it only warns, since the service is what agents need. `service uninstall` boots it out and removes the plist before the service job and the app (D14).

**The installed service loads it at start.** A self-update restart never rewrites plists (`add-self-update` D4 step 7). The crossing to this version is a manual install (D14), which writes the menu plist, but a later version may change the menu plist's contents. So at every start, only for the installed binary (the canonical-path test of `add-self-update` D4 step 8 (a)) whose service plist names this home (as D9's commands check), after the notifier starts, the service runs `launchd::ensure_menu_job`: if the menu plist is missing or differs from `render_menu_plist`, write it (the menu has no `PATH` or other per-install value, so a rewrite is safe); if the job isn't loaded, bootstrap it (a bootstrap that fails while the job is then loaded, because another caller loaded it meanwhile, counts as loaded). A loaded job is left alone (it may have exited cleanly after a Quit, D9). Errors are logged as warnings with codes only. `ensure_menu_job` writes and bootstraps nothing when the installed app's main executable isn't an executable file, and warns once instead, so launchd never retries a missing program. Under test hooks the start-up step uses the update code's `Launchctl` stand-in, which fails closed when unset (`add-self-update` D3).

**Why not the alternatives** (D1 question 3): a login item (`SMAppService`) ties the job to the app's signature, which a self-signed app swapped by rename may lose; a child of the service vanishes on every restart; the Rust service drawing it would put AppKit on a tokio process and still need the helper for notifications.

### D3. The Owner Channel, Paired in One Process

The app is a client of the Owner Channel like the browser, so everything it sends goes through the same guards and counts as the owner's.

- **Where.** `AGENT_OFFICE_HOME` from its environment (the LaunchAgent sets it), else the default home. A notification click delivered to a freshly launched app has no such environment, so it opens the page in the default home; one installed app serves one home, the default one in normal use, and a non-default home gets its clicks right only while its menu runs. Port from `<home>/service.json` (`port`), base `http://127.0.0.1:<port>`.
- **Pairing.** At launch, and whenever a request gets 401: read `<home>/socket-token` afresh; `POST /pair-codes` on `<home>/agent-office.sock` with `X-Agent-Office-Token` (one HTTP/1.1 request over an `AF_UNIX` socket, written by hand in `AgentOfficeKit.SocketClient`, since Foundation can't speak HTTP over a Unix socket); then at once `POST /api/pair {code}` and take the `ao_session` token from `Set-Cookie`. The code lives only in memory between the two calls: never in argv, a URL, output or a log (rule 10). The token lives only in memory; nothing is written to disk, the Keychain or a cookie store. A 401 on the socket retries once with a fresh token file, as the CLI does.
- **Page ids after `--`** (planner's call after the group 6 review, 12/16/2026). A page id may start with `-`, so every `open` the menu or a click runs passes it after `--` (`open -- <id>`), never where the CLI could read it as a flag.
- **Checked before the token goes out** (planner's call after the group 5 review, 12/16/2026). The port on loopback isn't owned, so while the service is down another local user could listen on it. After an unreachable service, a timeout or a closed stream (pairing counts as checked: the code came over the socket and the port is read after it), the client asks `GET /ping` over `<home>/agent-office.sock` (in the owner-only home, so only the owner's service can answer) and reads `service.json`'s port again; only then does it send the session token to that port. A 401 that still fails after one re-pair drops the token, and only the stream's reconnect pairs again.
- **Requests.** `URLSession` built from `URLSessionConfiguration.ephemeral` with `httpCookieStorage = nil`, `httpCookieAcceptPolicy = .never`, `httpShouldSetCookies = false` and `urlCache = nil`, so no cookie or reply is stored anywhere; the token is read from the `Set-Cookie` response header by hand; every request carries `Cookie: ao_session=<token>`, `X-Agent-Office: 1`, and on non-GET `Origin: http://127.0.0.1:<port>`; the `Host` header comes from the URL. A `Set-Cookie` with a new token replaces the one held.
- **Staying current (rule 5).** Open `GET /api/events` first; once it answers, read `GET /api/pages`, `GET /api/settings` and `GET /api/updates`, then read again (all three, coalesced to at most one read every 500 ms) on every event and on `resync`. When the stream ends, wait 1 s, then reopen and read everything (backing off to 5 s; 60 s after a stream refused as unauthorized even after a fresh pairing).
- **Reads used.** `GET /api/pages` (`waiting` ids and their summaries' `title` and `updated_ms`), `GET /api/settings` (`unattended.on`), `GET /api/updates` (the fields in `add-self-update` D6).
- **Limits.** `POST /api/updates/check` and `/install` 70 s (the CLI's `--check` limit; install answers 202 only after its own check); the two turn-on routes 75 s (D5); other requests 30 s; `GET /api/events` has no overall limit, only an idle limit of 45 s (keep-alives come every 15 s).
- **Writes used.** `POST /api/updates/check`, `POST /api/updates/install`, `POST /api/updates/settings {mode}` or `{channel}`, `POST /api/settings/unattended {on}`. No new route.
- **Opening the browser** stays with the CLI: the app runs `agent-office open [<page-id>]` as the helper does today (same program and home rules), so the Browser Opener and the pairing code for the browser never pass through the app.

### D4. Service State

The app shows one of five states (`ServiceStateMachine`): **Running** (the event stream is open), **Restarting** (the stream dropped while `installing` was set, for up to 60 s), **Starting** (after Start Service, for up to 15 s), or **Not Running**. While the stream is down it runs `agent-office service status` every 5 s (10 s limit) and maps `running` and `running (slow)` to **Reconnecting** (the header reads "Running · reconnecting…"; the sections keep their last state) and `not running` to Not Running; it never reads `service.lock` itself.

### D5. Owner-Only Turn-Ons

Install Automatically posts `{mode: "auto"}` and Unattended Reopen posts `{on: true}`; the service shows its Confirm on your Mac dialog for both (`add-self-update` "Turning On Automatic Installs Needs the Owner"; `unattended-reopen` "Turning On Needs the Native Dialog"). While the request is out, the item reads "Confirm on your Mac…" and is disabled; the request's own limit is 75 s (above the dialog's 70 s outer limit). A decline is the unattended route's `confirmed: false`, or the updates route answering (with the `GET /api/updates` shape) with a `mode` other than `auto`; then the item shows its old state and the app posts nothing else. Turning either off needs no dialog. The app adds no confirm of its own, and no session kind that skips the dialog: anything the app can send, an agent running as the owner can send too (rule 13).

### D6. Architecture: A Second Face of the Owner UI

- `concepts.md`: the Owner UI role has two faces, the browser app and the status menu, on the same Owner Channel and under the same rules; the Pairing flow gains the native path (D3); rule 10 says the code rides in the part of the address the browser never sends **or, for a native client, stays in the one process that asked for it**; the context diagram shows the status menu as part of the Owner UI. The same diagram in `docs/architecture/README.md` changes with it (AGENTS.md).
- `bindings/platform/README.md`: a new **Status Menu (Optional)** capability: a persistent native surface the owner can open at any time, started at login, restarted after a crash but not after the owner quits it, able to show a count beside its icon and a menu. Without it: the owner uses the browser and the CLI. The Supervisor item says it may supervise more than one job.
- `bindings/platform/macos.md`: a Status Menu row (the grown helper, `NSStatusItem` and `NSMenu`, its LaunchAgent; boundary **None**, as for the helper), the Supervisor row covering the second job, the Install Layout and Release Packaging rows describing one app in `~/Applications` (D14) with the second plist and `menu.log`, and the Owner Notification row naming the running menu as the click target.
- The docs avoid the word "tray"; "menu bar" and "status menu" are the terms.

### D7. The Menu

Drawn by `NSStatusItem` and `NSMenu`, so macOS draws it in its own look, light or dark, with keyboard and VoiceOver support. `AgentOfficeKit.MenuModel` builds the items from the state (pure, unit-tested); the app turns the model into `NSMenuItem`s on every change.

**Icon** (D1 question 9). A one-colour template image of the Lucide `lamp-desk` mark (18 pt, 1x and 2x PNGs), with the Waiting on You count as the item's title when it is above 0 ("99+" above 99) and no title at 0. Not Running greys the icon (`appearsDisabled`). Its accessibility label is "Agent Office, N waiting" or "Agent Office, not running".

**Items, in order** (D1 questions 1, 10 and 11). Disabled header lines are drawn as section headers.

1. Header: "Agent Office <version> · Running" (or Restarting…, Starting…, Not Running; the version from `GET /api/updates`, else the bundle's `AgentOfficeVersion`).
2. When Not Running: **Start Service** (D9). Every other section is hidden; only Quit stays.
3. Section "Waiting on You (N)": the waiting pages, newest `updated_ms` first, at most 5, each its cleaned title (D8) with its age ("4m", "1h", "2d") as a second column; a click runs `agent-office open -- <id>`. Then **Open Waiting on You…** (`agent-office open --waiting`, the browser's `/waiting` view) and **Open All Pages…** (`agent-office open`). With nothing waiting, the section shows "Nothing waiting" and Open All Pages….
4. Section "Updates":
   - Status line: "Installing <to>…" while `installing`; else "<version> is available" (in the caution colour) when `available`; else "Couldn't check: <detail>" when `last_error` is set (the detail cleaned as D8 cleans titles, cut at 80 characters); else "Up to date".
   - **Install Now** when `available` and not installing; it posts the install and, while an update is available, shows a refusal's code in the status line in plain words ("An unattended run is open; try again when it ends." for `run_open`, "Another install is running." for `update_running`, else "Install of <version> stopped (<code>)."). 
   - **Check Now**, with "checked <relative time>" from `last_check_ms`.
   - The Last Install line, a disabled two-line item, in the words of `add-self-update` D6 ("Last install: none yet", or "Last install, <relative time>: " and the outcome text), from `AgentOfficeKit.LastInstallText`.
   - When `plist_outdated`: "Run agent-office service install to finish updating".
   - **Updates ▸** submenu with radio items Off, Notify, Install Automatically (D5), and **Channel ▸** with Stable, Prerelease; the current one checked. Choosing the checked one again sends nothing, so it never raises a dialog (implementer's call, group 7).
5. **Unattended Reopen**, checked when on (D5).
6. **Quit Agent Office** (⌘Q) (D9).

While installing, Install Now, Check Now and the Updates and Channel submenus are disabled.

### D8. Page Titles in the Menu

Titles are agent-written text. `AgentOfficeKit.cleanTitle` turns any run of whitespace (newlines and tabs included) into one space, drops control characters and Unicode bidi controls (U+200E, U+200F, U+202A–U+202E, U+2066–U+2069), trims, and cuts at 50 characters with "…"; a title that cleans to nothing shows the page id. They are set as plain `NSMenuItem` titles, never attributed or parsed. The app logs no title, page data or token (rule 12): its log lines hold event names, route names, status codes and outcomes only.

### D9. Quit Stops Agent Office; Start Service Brings It Back

**Quit** (D1 question 2). Quit Agent Office asks first in an app-drawn alert, "Quit Agent Office? Agents can't publish pages or get your answers until you open Agent Office again.", with Quit and Cancel (Q1, the owner's pick). On Quit it runs `agent-office service stop` (10 s limit) and then exits 0, so its LaunchAgent leaves it stopped. If the stop fails, it shows the error in an alert and stays running. Stopping the service ends any open unattended run as a shutdown does today.

**Coming back.** Opening Agent Office (Spotlight, Finder, the Dock) runs `agent-office service start` (D14). At the next login launchd loads both plists and starts both; `agent-office service start` does the same from a terminal.

**Start Service** (when Not Running for any reason) runs `agent-office service start` and shows Starting…. If the command fails, Starting ends at once (`ServiceStateMachine.startFailed`) and an app-drawn alert shows the CLI's error, as the no-argument launch does (implementer's call, group 7).

**The commands** (`cli/service.rs`, through `launchd.rs` and the `Launchctl` trait, so they are tested with its fake):
- `agent-office service stop`: boots the service job out and waits up to 5 s for it to unload (as install does); prints `{"stopped": true}`, or `{"stopped": false}` when it wasn't loaded. Exit 1 when the bootout fails while loaded, or, before any launchctl call, when no service plist names this home. It leaves the menu job alone.
- `agent-office service start`: bootstraps the service plist when the job isn't loaded, else `kickstart`s it; then loads the menu job if needed (as `ensure_menu_job`) and `kickstart`s it, so a menu that quit comes back; then waits up to 15 s for `/ping`. Prints `{"state": "running", "version"}`. Exit 1 when the service plist is missing ("run agent-office service install") or a launchctl call for the service fails (one for the menu job is a `{"warning": <code>}` on stderr, as in D2); it also refuses when the service plist names another home; exit 4 when `/ping` doesn't answer in time.
- `agent-office open --waiting` opens `http://127.0.0.1:<port>/waiting#pair=<code>` the way `open` opens the page list; with a page id it is a usage error (exit 2).
- `agent-office menu`: loads the menu job if needed and `kickstart`s it (no `-k`: a running menu is left alone). Prints `{"menu": "started"}`. Like `service start` and `service stop`, it first checks that the service plist names this home, and exits 1 (run `agent-office service install`) writing and running nothing otherwise, so a run with another `AGENT_OFFICE_HOME` never rewrites the owner's menu plist.

`Launchctl` gains `bootout_label(label)`, `is_label_loaded(label)` and `kickstart(label, kill: bool)`; the existing `bootout`, `bootstrap` and `is_loaded` keep their meaning for the service's label, so `add-self-update`'s callers don't change. `SystemLaunchctl` runs `launchctl bootout gui/<uid>/<label>`, `launchctl print gui/<uid>/<label>` and `launchctl kickstart [-k] gui/<uid>/<label>`.

### D10. The Browser's Unattended Switch Becomes Read-Only

`web/src/views/Settings.vue`'s Unattended card keeps its heading and help, drops the switch and its "Confirm in the dialog on your Mac" state, and shows "On since <date>" or "Off", then "Change it from the Agent Office menu in the menu bar." The `/api/settings` routes stay (the menu uses them); `unattended-reopen`'s "Turning On Needs the Native Dialog" calls it "the browser route", which names that route on the Owner Channel whoever calls it, so the requirement stays as it is (a MODIFIED copy would only reword it); the architecture docs say Owner Channel. The browser-ui requirement "Settings View" is replaced by "Settings View Shows Unattended Read-Only", and "Turn On Waiting Modal" is removed with the switch that opened it. The page header's "(off in Settings)" link and the per-page Stop stay.

### D11. Notification Clicks

While the menu runs, macOS hands a click on the app's notification to it, as the running instance of the bundle. The menu's `UNUserNotificationCenterDelegate` does what the short-lived helper does for a page (runs `agent-office open -- <page-id>`), and for an update notification (no `page` entry, `add-self-update` D8) opens its own menu (`statusItem.button?.performClick`). With no menu running, a click launches the app with no arguments (D14): it starts Agent Office, then opens the page or, for an update notification, the menu. Task 1.1 is a spike that confirms the click routing on the owner's Mac before the rest is built, with a throwaway bundle id (`local.agent-office.spike`) for both the scratch poster and the scratch menu, so the live helper's Notification Center entry is never touched; if a click can reach a short-lived `post` process instead, that process still opens a page itself, as today, and forwards only a page-less (update) click by running `agent-office menu` and exiting (the fallback is recorded in this design and the spec if needed).

**A click's echo** (planner's call after the task 1.1 spike, 12/17/2026). macOS follows a click on the running menu's notification with a reopen about 20 ms later. The click already did its work (opened the page, or the menu for an update notice), and a second open would pop the menu over the page or toggle it shut, so the menu ignores one reopen within 1.5 s of a click (`ReopenFilter`). The spike's click didn't open a menu; when a click does (an update notice), AppKit may hold the echo until the menu closes, so closing the menu restarts the 1.5 s while the echo is still due (branch confirmation pass, 12/17/2026). Hands-On Check 10.1 holds an update notice's menu open for over 2 s and checks it stays shut after closing.

### D12. Following a Self-Update

A self-update swaps a new app over the one the menu runs from (D14), and the service restarts a moment later, so for a while the app on disk is newer than the running service. So after every read of `GET /api/updates` that names the service's `version` (read on its own, so a newer service's reply that the rest of the model can't decode still counts; an update view kept from another version is then dropped), the app reads its bundle's `Info.plist` afresh from disk and calls `shouldRelaunch(running:onDisk:service:)` with three versions: its `AgentOfficeVersion` at launch, the one on disk now, and the service's `version`. It exits 75 only when all three are set, the one on disk equals the service's, and the running one doesn't; its LaunchAgent then starts the new bundle, which matches and stays. An app on disk that doesn't match the service (before the restart, or after one that ran the old binary) never triggers a relaunch, so the menu can't restart itself in a loop. A source build with no `AgentOfficeVersion` never exits for this. `build.sh` already stamps `AgentOfficeVersion` when `AGENT_OFFICE_VERSION` is set (`stamp-version.sh`); the release workflow sets it.

### D13. Build and Tests

`macos/notifier/` becomes a Swift package: `Package.swift` (swift-tools-version 6.0, macOS 13), library target `AgentOfficeKit` (`Sources/AgentOfficeKit/`: `Verb.swift`, `Home.swift`, `SocketClient.swift`, `OwnerClient.swift`, `EventStream.swift`, `Log.swift`, `State.swift`, `MenuModel.swift`, `Titles.swift`, `LastInstallText.swift`, `Relaunch.swift`, `ClickRouter.swift`, `LaunchRouter.swift`, `CliRunner.swift`, which runs the CLI with its limit and kills it past it), executable target `agent-office-notifier` (`Sources/agent-office-notifier/`: `main.swift`, moved from `macos/notifier/main.swift`, and `MenuController.swift`), and test target `AgentOfficeKitTests` (XCTest). `macos/notifier/` keeps its name (an internal folder; renaming it would only churn the icon specs and tests). `build.sh` assembles `target/app/Agent Office.app` (D14): it runs `swift build -c release --package-path <here> --scratch-path <target>/notifier/swiftpm` (no `--arch`, which would switch SwiftPM to another build system and move the product; the host is Apple silicon, as the release runner is), finds the product with the same command plus `--show-bin-path`, and copies it into the bundle as `Contents/MacOS/Agent Office`, copies the Rust binary (`AGENT_OFFICE_BIN`, default `target/release/agent-office`, which must exist) to `Contents/MacOS/agent-office`, and signs the inner binary (identifier `local.agent-office`) before the bundle; `macos/notifier/.build/` (where `swift test` builds) is git-ignored; then copies `MenuIcon.png` and `MenuIcon@2x.png` into `Contents/Resources/` before signing. `make-icon.sh` also renders the menu icon from `web/src/assets/menu-icon.svg` (the Lucide `lamp-desk` paths, ISC licence, one colour). Logic lives in `AgentOfficeKit` and is unit-tested; AppKit glue (`MenuController`) is checked by hand (Hands-On Check). `swift test --package-path macos/notifier` joins the acceptance commands and `docs/development.md`. The release workflow runs no tests today (a Known Gap), so nothing changes there.

### D14. One App: `Agent Office.app` (Plan v2, 12/11/2026)

The owner asked for the ideal end state (D1, Plan Page). A second independent read compared three shapes: (A) move today's helper bundle to `~/Applications` and keep the binary in the home; (B) a separate launcher app with its own id; (C) one app holding everything. It recommended C; this design takes C, and Q3 on plan v2 asks the owner to confirm it over A. B is out: two apps named Agent Office with two ids, a third signing pin, and a launcher that can start the service but not open the menu.

**Layout.** `~/Applications/Agent Office.app`, id `local.agent-office.notify`, `CFBundleName` "Agent Office", `LSUIElement` true (no Dock icon while running; Spotlight, Finder and the Dock still open it), the app icon as today. `Contents/MacOS/Agent Office` is the Swift executable (menu, notifier, open); `Contents/MacOS/agent-office` is the Rust service and CLI. Code signing expects nested programs in a few set folders, and `Contents/MacOS` is one. The home (`~/Library/Application Support/agent-office/`) keeps only data: the database, socket, tokens, `service.json`, `updates/`, `backups/`, `claude-plugin/`. `<home>/bin` and `<home>/AgentOfficeNotifier.app` go away. `~/.local/bin/agent-office` links to the app's `agent-office` (hooks run the bare name, so the space in the path never reaches a shell).

**Why `~/Applications`.** It belongs to the user, so install and self-update need no admin rights, and Spotlight finds it. `/Applications` needs admin rights, and recent macOS may stop an app that isn't from an identified developer from replacing itself there (the spike checks `~/Applications`).

**Why keep the id.** A new id would mean a new notification permission, a new Notification Center entry (a stale one is what blanked the icon before, `fix-notifier-app-id`) and a new signing pin that an installed updater would refuse. The id's `.notify` suffix is internal; the owner sees "Agent Office".

**Signing.** `build.sh` signs the inner `agent-office` first (identifier `local.agent-office`, the identity and keychain from `CODESIGN_IDENTITY` and `CODESIGN_KEYCHAIN`, else ad hoc), then the bundle. Both pins in `macos/signing/` stay: the bundle satisfies `notifier.req`, its `agent-office` satisfies `agent-office.req`. The release workflow stops signing the bare binary itself and verifies both inside the app.

**Install** (`launchd::install`). The source is the app holding the running binary, found from `current_exe` canonicalised (macOS reports the path that was run, so `agent-office service install` through the `~/.local/bin` link would otherwise look like a bare binary); a binary outside an app is refused (exit 1, naming `build.sh`; nothing written). When the source isn't the installed app, install copies it to `~/Applications/.Agent Office.app.<pid>.tmp`, swaps it into place with one `renamex_np(RENAME_SWAP)` (as `plugin.rs` already does; a plain rename when nothing is there yet), and removes the old copy and any leftover `.Agent Office.app.*.tmp` copies. Then: register with LaunchServices (`lsregister -f`, a failure warns), the link, the older layout's removal (below), both plists, and bootout (errors ignored) and bootstrap of both jobs. The service plist keeps the environment `add-self-update` gives it (`AGENT_OFFICE_HOME`, `PATH`). Running install from the installed app copies nothing. An app carrying `com.apple.quarantine` (a tarball downloaded in a browser) would be stopped by Gatekeeper when opened, since it isn't notarised; install warns and names the fix rather than removing the attribute itself, and the docs download with `gh release download`, which sets no quarantine. A running service or menu keeps running from its open files while the folder is renamed under it.

**The older layout.** When `<home>/bin/agent-office` or `<home>/AgentOfficeNotifier.app` exists, install (after the app is in place, before loading the jobs) unregisters the old bundle (`lsregister -u`), removes both and their temp copies, and replaces the link when it points at the old binary. A link pointing anywhere else is left, with a warning, as today. Nothing else in the home is touched.

**Uninstall.** Boots out the menu job, then the service job; removes both plists, the link only when it points into the app or at the older binary, unregisters and removes the app, and removes any older layout and the plugin work folders. The data stays.

**Opening the app.** A no-argument launch is either an open (Spotlight, Finder, the Dock) or a notification click while no menu runs. `applicationDidFinishLaunching`'s `NSApplicationLaunchIsDefaultLaunchKey` tells them apart (true for an open); unless it is true, the process waits up to 2 s for a click. It runs `agent-office service start` (the CLI beside it); if that fails, it shows an alert with the detail and exits 1 (as when the unpacked app is opened before any install). Then a page click runs `agent-office open -- <page-id>`; an update click or an open waits up to 5 s for the menu's `local.agent-office.menu.ready` distributed notification (sent once the menu knows the service's state, from the event stream opening or a `service status` report, or at the latest 3 s after it has drawn its item, so a menu opened by a launch doesn't first show Not Running; the menu that kickstart just started may not be up yet), then posts `local.agent-office.menu.show`, which the menu answers by opening itself (`statusItem.button?.performClick`). Then it exits 0. If macOS instead routes an open to the running menu (it was started from the bundle's main executable, so LaunchServices may count it as the running app), the menu's `applicationShouldHandleReopen` opens the menu, first running `agent-office service start` when Not Running. The spike records which path runs. A menu that is already running makes `service start` cheap: both jobs are loaded, so it only kickstarts without `-k` and pings.

**Self-update** (rules of `self-update` in force, changed here; D15 adds the start guard). Step 2 checks the unpacked `agent-office-<v>/Agent Office.app` with `notifier.req` and its `Contents/MacOS/agent-office` with `agent-office.req`, and runs that binary's `--version`. Step 6 becomes: write `update-state.json`, then swap the checked app from `<home>/updates/<v>/release/` into `~/Applications/Agent Office.app` in one `renamex_np(RENAME_SWAP)`, so the checked bytes are the installed bytes (when the home is on another volume and the rename fails with `EXDEV`, copy it to a temp name in `~/Applications` and run step 2's signature checks on the copy first), register it, and remove the old copy; a failed swap removes `update-state.json` and leaves the old app whole (`swap_failed`). There is no longer a half-swapped state. The installed binary for the canonical-path test (`add-self-update` D4 step 8 (a)), the installed version, and the CLI's own path (`<app>/Contents/MacOS/agent-office --version`, and the release's `Agent Office.app/Contents/MacOS/agent-office service install`) all come from one function, `Targets::installed_binary()`. A swap is refused with `swap_failed` when `~/Applications` isn't writable.

**Release.** The tarball holds `agent-office-<version>/Agent Office.app` beside `LICENSE` and `THIRD-PARTY-NOTICES.md`; `release.yml` builds the Rust binary, runs `build.sh` with `AGENT_OFFICE_BIN` and the signing identity, verifies both requirements inside the app, and checks the unpacked tarball the same way. `add-self-update`'s archive checks (regular files and folders only, one top folder) already allow an app bundle with no links; the build makes none.

**Crossing from today's layout.** Only the owner's machine runs Agent Office. The first app release is installed by hand once (`docs/operations.md`: unpack, run `Agent Office.app/Contents/MacOS/agent-office service install`), which moves the older layout. An installed updater from `add-self-update` would refuse that release (it looks for `bin/agent-office` and checks its signature before replacing anything), so it fails safe with `signature_mismatch` until that one manual install: nothing is replaced before its signature check. It is noisy, though: in notify mode each new prerelease posts an update notice whose install then fails with a signature message that reads like tampering, and in automatic mode each 6-hourly check downloads and fails again. So `docs/operations.md` tells the owner to install the first app release by hand as soon as it is out (or set updates to Off until then), and says the signature message is expected in that window. A bridge release carrying both layouts isn't worth it for one machine (Planner's Calls).

**Dev builds.** `build.sh` puts its app in `target/app/`, with the same id and usually a higher build number (it stamps the commit count), and LaunchServices prefers the newer of two bundles with one id. The spike checks, with a dev copy stamped higher, that a click never goes to it while the installed app is registered; install re-registers the installed path. While a branch build is installed (task 7.2), installing a `main` prerelease by hand would bring back `<home>/bin` beside the app, so task 7.2 says not to.

### D15. Start Guard: Put Back a Build That Can't Start (Owner, 12/16/2026)

**Problem** (found on `main` 2c74868). After a self-update swap the new build opens the store, which migrates, in `service/mod.rs` before `update::start::before_serving` reads `update-state.json`. If that open fails:
- nothing is recorded and no notice is posted;
- the old build is gone;
- launchd (`KeepAlive` true, `ThrottleInterval` 10) restarts the failing build every 10 s for ever.

A failed migration usually leaves the schema where it was, since plain migrations commit all or nothing. Only a failure after a committed step (a table rebuild, or plain migrations after one) leaves it part-way. The preflight migrates a `VACUUM INTO` copy taken before the run hold, and the hold doesn't stop API writes, so live data can still trip a migration that passed the preflight.

**Owner decisions** (page `add-update-start-guard-decisions` v1, 12/16/2026, by the owner). They partly relax fail-forward of 12/5/2026 for this one case:
1. **Scope.** The guard acts when a new build fails before serving and a read-only `PRAGMA user_version` (through SQLite, so WAL is honoured) still equals the old build's schema. It puts the previous app back, the old build starts, and the old build records `not_applied`. There is no database restore; backups stay a record only.
2. **Detect.** Two ways:
   - The new build catches its own start error in `run_foreground`'s `Err` arm (`cli/service.rs`), plus a panic through `catch_unwind` around `service::run`, and reverts at once (as built: inside `service::run`, under the lock; see Reverting on an error).
   - A start counter in `update-state.json` catches a build that dies without reaching that arm (an abort, `SIGKILL`). It reverts on the 3rd start that doesn't reach serving.

   A lock clash (`AlreadyRunning`) and a failed port bind never trigger a revert or count as a start. There is no watchdog process in the old build.
3. **Keep the previous app** with the binary and restore both together (here, the whole previous app).
4. **Set aside and notify.** Every revert sets the version aside, so only `agent-office update --to` installs it again, and posts one "Update didn't take", asked installs included.
5. **Schema moved.** Record the failure in `update-state.json`, post one notification (marked posted in the file, so the 10 s restarts don't repeat it), and let launchd keep restarting, so a fixed install takes over by itself.
6. **Order.** This lands in this change, not first on today's layout (the owner overrode that recommendation).
7. **Preflight and record backup** stay where they are.

**`update-state.json`** keeps `{from, to, started_ms, auto}` and gains, all `#[serde(default)]`:
- `from_schema` (the old build's `user_version`, written at swap time);
- `starts` (count);
- `reverted` (`{reason}`, written by the new build just before it puts the old app back);
- `start_failed` (`{reason, schema, notified}`).

`StateFile` has no `deny_unknown_fields`, so older and newer builds read each other's files.

**Keeping the previous app.** The old build keeps it, so this protects only updates made from a build that already has this change.
- **The service's install** (D14 step 6). Before the swap, the old build writes `update-state.json` with `from_schema` and `starts: 0`. The `renamex_np(RENAME_SWAP)` then leaves the old app whole at the release path. The old build moves that to `<home>/updates/previous/Agent Office.app`, replacing any earlier one. It is kept in the home, not in `~/Applications`, so LaunchServices never sees two apps with one id there.
- **On another volume.** When the home is on another volume (the `EXDEV` path of D14), the old app ends up at the temp name in `~/Applications`. It is copied to `<home>/updates/previous/` and then removed from `~/Applications`.
- **When keeping fails.** The install goes on with no kept copy, and the guard falls back to fail-forward.
- **The CLI's own path** (service stopped, `cli/update.rs`). The old, trusted CLI first writes `update-state.json` (with `from_schema`, `starts: 0`). If that write fails it bootstraps the old plist again as today, with the app still in place. Then it moves the installed app to `<home>/updates/previous/Agent Office.app` and runs the release's `service install`, which finds nothing installed and places the new app with a plain rename. If the move fails it copies across volumes, or goes on without a kept copy. Before every later `bootstrap_again`, the CLI boots the job out and waits until it is unloaded (the release's install may have loaded it), then puts the kept app back: a swap when the release's install has already placed a new app, a rename otherwise. So the plist it bootstraps always has its program.

**The guard on the start path** (`update::guard`, run by every build that has this change):
- **Arming.** After the lock is taken and the port is bound, and before the store opens, `service::run` reads `update-state.json`. It arms when the file names `to` = this build's `VERSION`, `from_schema` is set, `<home>/updates/previous/Agent Office.app` exists, and the file can be written atomically with `starts` one higher. If the write fails it starts unarmed (fail-forward) and logs a code. Arming sets a flag in this process. Only that flag lets an error revert, so errors before arming (config, the stale socket, the token, the socket bind, `AlreadyRunning`, the TCP bind) never revert, and none of them count.
- **Counting.** When `starts` reaches 3, it tries to revert before opening the store. If the revert is refused (schema moved, `user_version` can't be read, or `start_failed` already set), it opens the store as usual, so a passing fault such as a full disk doesn't become a permanent outage. On that path, when the schema moved and `start_failed` isn't set yet, it records `start_failed` `{reason: unserved_starts}` and posts the one "Update couldn't start" before opening the store, so a build that crashes without an error (an abort or a kill) after moving the schema still says so once (planner's call after the group 3 review, 12/16/2026).
- **Reverting on an error.** `service::run` runs everything after arming inside its own error handling, with `catch_unwind` around it, while `service.lock` is still held. An error or panic there, while armed, goes to the revert. `run_foreground` only maps the result to an exit code.
- **Clean start.** `before_serving` records `installed` and removes `update-state.json` as today, and the guard then removes `<home>/updates/previous/`. From then on a failure is fail-forward.
- **The revert itself:**
  0. If `start_failed` is set, a revert is refused on both paths: a later error exits 1 quietly.
  1. Read `user_version` read-only (`SQLITE_OPEN_READ_ONLY`, a 5 s busy timeout). A busy, locked or recovery error is "can't tell": on the error path exit 1 without recording anything and decide again on the next start; on the counter path open the store as usual.
  2. If it equals `from_schema`, write `reverted` into the file (if that write fails, go on: the swap matters more than the notice).
  3. Put the kept app back: one `renamex_np(RENAME_SWAP)` into `~/Applications`, or a plain rename when nothing is installed there. When the home is on another volume, copy it to a temp name in `~/Applications` first and swap that. Then run `lsregister -f`.
  4. Remove the failed app, now at the kept or temp path.
  5. Exit 75, so launchd starts the old binary from the same path.

  If putting the app back fails, the guard clears `reverted`, records `start_failed` `{reason: revert_failed}`, posts the one notice as for a moved schema, and exits 1.

  The old build's `before_serving` reads `to` ≠ its `VERSION` and records `not_applied`. Because `reverted` is set, it also sets the version aside and posts one "Update didn't take", whether the install was automatic or asked for. It uses this body in place of `add-self-update`'s automatic `not_applied` body, so there is still one notice: "Update to {to} didn't start, so {from} is back. It won't be installed again automatically; run agent-office update --to {to} to try it again." When `start_failed` is set (a fixed install after a failed start), the start posts no update notice. The menu follows by D12, since the app on disk now matches the old service.
- **Schema moved.** If `user_version` ≠ `from_schema`, the guard doesn't revert. When `start_failed.notified` isn't yet set, it writes `start_failed` (`reason` a code, `schema` the version read) and posts one notice through the notifier (no store needed), titled "Update couldn't start": "Update to {to} couldn't start and can't be undone automatically. Run agent-office service install from a working release." It then marks `notified` and exits 1. Later starts open the store again (Counting) and exit 1 quietly if it still fails, and launchd keeps restarting. A later manual install of a fixed release starts cleanly and clears the file.
- **Without the guard's fields** (a file from a build without this change, or no kept copy), the start is fail-forward as today.

**Signal stops.** A SIGTERM or SIGINT before serving (Quit, `service stop`, logout during a slow migration) takes its count back, so only failed starts count.

**Install and uninstall.** `service install` removes `<home>/updates/previous/`, since a manual install ends any pending update, except when `update-state.json` names the installing build as `to` with `from_schema` set (the CLI path's own release install). `service uninstall` always removes it.

**Outside the guard.** A build killed before its Rust code runs (a loader or code-signing kill) never counts a start. The install's checks cover that case instead: the new binary's `--version` and its `service check` on the database copy both run before the swap.

**Test hook.** `AGENT_OFFICE_TEST_FAIL_START` = `before_open` | `after_migrate` | `panic`, read only under test hooks, makes a test build fail at that point. `AGENT_OFFICE_TEST_CROSS_VOLUME`, also only under test hooks, makes the CLI's own path copy rather than rename. The service tests' `GuardRig` (`tests/service.rs`) puts a test app whose `agent-office` links to the real test build in a temp `HOME`'s applications folder; `fake_release` (`tests/common/mod.rs`) places an app for the CLI path's tests. The start-record tests live in `tests/service.rs` and the notices in `tests/notify.rs`.

## Planner's Calls

- One app in `~/Applications`, keeping the id `local.agent-office.notify` and both signing pins; the source folder stays `macos/notifier/` (D13, D14).
- The app layout lands in this change, not a change of its own: the menu is built once against the final layout and D12 needs no half-swap case. Only the owner's install crosses, so the crossing is one manual install, not a bridge release (D14).
- `service install` installs only from inside an app; a bare binary is refused (D14).
- The start counter is written after the lock and the port bind, not right after the lock, so neither a lock clash nor a port bind failure counts (D15, decision 2).
- A no-argument launch tells an open from a click by `NSApplicationLaunchIsDefaultLaunchKey`, waiting up to 2 s for a click unless the key is true (D14).
- Plain AppKit (`NSStatusItem`, `NSMenu`), not SwiftUI's `MenuBarExtra`, for macOS 13 support and full control of item updates (D7).
- The menu plist is safe to rewrite at start and is; the service's own plist is still only reported (`plist_outdated`) (D2).
- 5 s status poll while down, 60 s Restarting, 15 s Starting, 75 s request limit for the confirm routes, coalesced reads every 500 ms at most, 1–5 s reconnect, 60 s after an unauthorized stream (D3, D4, D5).
- Titles cut at 50 characters in the menu (the sketch's figure) (D8).
- `agent-office open --waiting` opens the browser's existing `/waiting` view; it can't be given with a page id (D7, D9).
- Quit asks first in an app-drawn alert (D9; Q1, the owner's pick). The alert guards only against a slip of the mouse; it isn't a security guard, so it needs no service dialog.
- `service stop` leaves the menu job alone; only Quit from the menu stops both, by exiting cleanly after the stop (D9).
- The menu gives `agent-office service start` 30 s (its own 15 s `/ping` wait plus launchctl), `service stop` 10 s, `service status` 10 s, and `open` 30 s (D9, D4).

## Open Questions

Asked on the plan page; the answers are recorded here before task 0.1.

- **Q1. Confirm before Quit.** Answered on v1: Ask First (D9).
- **Q2. How to open Agent Office again after Quit.** Answered on v1 as a redirect toward the ideal end state (D1, Plan Page); replaced by Q3.
- **Q3. How Agent Office lives as a Mac app** (plan v2; answered on v3: One App). Recommended: one `Agent Office.app` in `~/Applications` holding everything (D14). The alternative is to move only today's helper bundle there and keep the binary in the home, which keeps the two-file swap and its half-swapped state for good.

## Global Constraints

- Labels `local.agent-office` (service, unchanged) and `local.agent-office.menu`; plist `~/Library/LaunchAgents/local.agent-office.menu.plist`; log `~/Library/Logs/agent-office/menu.log`.
- App `~/Applications/Agent Office.app`, id `local.agent-office.notify`, name "Agent Office", `LSUIElement` true; executables `Contents/MacOS/Agent Office` (verbs `post`, `post-update`, `menu`; none is an open) and `Contents/MacOS/agent-office`; `~/.local/bin/agent-office` links to the latter; build output `target/app/Agent Office.app`; tarball `agent-office-<version>/Agent Office.app` beside `LICENSE` and `THIRD-PARTY-NOTICES.md`.
- Older layout moved by install: `<home>/bin/agent-office`, `<home>/AgentOfficeNotifier.app`.
- Start guard (D15): kept app `<home>/updates/previous/Agent Office.app`; read-only `user_version` with a 5 s busy timeout; notices "Update didn't take" (revert) and "Update couldn't start" (moved schema or failed revert); `update-state.json` fields `from_schema`, `starts`, `reverted`, `start_failed` (all `#[serde(default)]`); reverts on the 3rd unserved start; revert exit 75, moved-schema exit 1; test hook `AGENT_OFFICE_TEST_FAIL_START` (`before_open`, `after_migrate`, `panic`); the applications folder comes from `Targets` (under `HOME`), the same for the swap and the guard.
- Distributed notifications `local.agent-office.menu.show` and `local.agent-office.menu.ready`; a no-argument launch waits up to 2 s for a click unless `NSApplicationLaunchIsDefaultLaunchKey` is true, and up to 5 s for `menu.ready`.
- Menu job: `RunAtLoad`, `KeepAlive {SuccessfulExit: false}`, `ThrottleInterval` 10, `LimitLoadToSessionType` Aqua, `ProcessType` Interactive.
- Exit codes of the menu: 0 after Quit, 75 for a version change, 1 for a fatal error.
- Timings: status poll 5 s (each `service status` 10 s), reconnect 1 s backing off to 5 s (60 s after an unauthorized stream), reads at most every 500 ms, Restarting up to 60 s, Starting up to 15 s, confirm routes 75 s, update check and install 70 s, other routes 30 s, event stream idle limit 45 s, the menu's `service start` 30 s, `service stop` 10 s from the app, `service start` waits 15 s for `/ping`, `service stop` waits 5 s for unload.
- Up to 5 waiting pages; titles 50 characters; count shows "99+" above 99.
- No title, page data, pairing code or session token in a log, argv, file or the Keychain.
- No absolute local paths in code comments, docs or commits.

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Spike and package | `macos/notifier/main.swift` as merged by `add-self-update` | Spike result (D11, D14); `Package.swift`; `AgentOfficeKit`; the moved executable; menu icon assets |
| 2 One app | `launchd.rs`, `notify.rs`, `update/` as merged by `add-self-update`, `release.yml`, `build.sh` | `target/app/Agent Office.app`; `Targets::{applications, app, installed_binary, legacy_bin, legacy_bundle}`; install, older-layout move and uninstall of the app; `render_plist` into the app with `AssociatedBundleIdentifiers`; the update's app check and one-rename swap; the release's app tarball; `LaunchRouter` and the CLI path beside the executable |
| 3 Start guard | `update/start.rs`, `update/install.rs`, `cli/update.rs`, `cli/service.rs`, `service/mod.rs`, group 2's layout | `update::guard` (arm, count, revert, moved-schema report), `StateFile`'s new fields, the keep-previous step in both install paths, the reverted-update notice, the start-guard test hooks |
| 4 Launchd and CLI | `launchd.rs`, `Launchctl`, `cli/service.rs` | `render_menu_plist`, `MENU_LABEL`, `Targets::menu_plist`, `Targets::menu_log`, `ensure_menu_job`, `Launchctl::{bootout_label, is_label_loaded, kickstart}`, `launchd::{start, stop, start_menu}`, `service start`, `service stop`, `menu`, `open --waiting`, install and uninstall of the menu job, the start-up call |
| 5 Client | Owner Channel routes, socket `POST /pair-codes` and `GET /ping`, `service.json` | `Home`, `SocketClient.pairCode` and its ping, `OwnerClient` (pair, get, post, `events() async throws`), `EventStream` parser and `Follower` |
| 6 Menu model | 5, `GET /api/updates` shape | `MenuModel.build(_:now:) -> [MenuEntry]`, `ServiceStateMachine`, `shouldRelaunch(running:onDisk:service:)`, `ClickRouter`, `cleanTitle`, `LastInstallText`, `ServiceState` |
| 7 App | 1, 2, 4–6 | `MenuController` (status item, menu, actions, Quit, Start, confirm states, notification delegate, version exit) |
| 8 Browser | `Settings.vue` | Read-only Unattended card |
| 9 Docs | all | Architecture, guide, operations, development, DESIGN.md, roadmap |

## Review Focus

- Pairing: the code and the session token never reach argv, a URL, output, a log, a file or the Keychain; a 401 re-pairs once, not in a loop.
- Every request meets the Host, Origin and header guard; nothing is sent that the browser couldn't send.
- No path turns on Install Automatically or Unattended Reopen without the service's dialog.
- Quit leaves the menu stopped (exit 0) and the service unloaded; a crash or a version change restarts the menu.
- `ensure_menu_job` runs only for the installed binary, never for a test or dev service, and never starts a menu the owner quit while the service was down.
- Agent-written titles can't spoof menu items (control and bidi characters removed, plain titles).
- Uninstall removes the menu job before the service job and the app.
- The start guard reverts only when armed (its own version, `from_schema`, a kept copy) and the read-only `user_version` equals `from_schema`; a lock clash or port bind never counts; the counter is written before the store opens; a revert never touches the database; every revert sets the version aside and posts one notice; a moved schema posts one notice across restarts.
- Install, the older layout's move and uninstall never delete data or a link that isn't ours; the update swap is one rename and leaves the old app whole when it fails.
- Every rule that asks "is this the installed binary" uses `Targets::installed_binary()`, canonicalised; after the archive, no requirement in force under `openspec/specs/` names `<home>/bin` or `AgentOfficeNotifier.app` (task 0.2, checked again at archive).

## Risks / Trade-offs

- **The crossing.** An installed updater from before this change refuses every app release (`signature_mismatch`, with notices in notify mode and repeated downloads in automatic mode) until the owner installs one by hand (D14). Nothing is replaced before that refusal; the operations guide says to install by hand at once.
- **Dragging the app to the Trash** leaves both LaunchAgents, and launchd retries the missing program every 10 s until `agent-office service uninstall` runs or the plists are removed. Docs say to uninstall with the command.
- **Dev copies share the id** (D14); the spike checks clicks still reach the installed app.

- **A second launch waits for `menu.ready`.** An open that starts a no-argument process while the menu already runs waits the full 5 s, since that menu sent `menu.ready` long before. If 1.1(c) shows an open starts a second process, the Launcher checks NSRunningApplication for a running menu first and posts menu.show at once.
- **Click routing.** If macOS hands a click to a short-lived `post` process, the D11 fallback costs a second click. The spike settles it first.
- **The service is stopped by Quit.** Agents' `wait` exits and hooks deliver nothing until the next start; answers made before stay held. The confirm alert says so.
- **The menu is a second paired client.** Each launch makes a new browser session row; idle ones are pruned after 30 days, as today.
- **No automated test drives the AppKit menu.** The model is unit-tested; the glue is checked by hand.
- **The start guard acts on its own.** It puts an older app back without asking, but only when the new build can't start and the schema hasn't moved, and it always says so in a notice (D15). It protects only updates made from a build that has it, and it can't be tried live without a broken release, so its proof is the tests of group 3.
- **A schema moved part-way** leaves the new build restarting every 10 s with one notice; the owner recovers with a manual install of a fixed release (D15, decision 5).
- **A broken menu build** can't stop the service: the two jobs are separate, and the service never waits on the menu.

## Assumptions

- macOS hands a notification click to the running instance of the bundle (checked in task 1.1, 12/17/2026: the click reached the running menu process of the copy in `~/Applications`; macOS then also sent that process a reopen about 20 ms later, so the menu ignores a reopen within 1.5 s of a click, D11).
- With no menu running, a click launches the installed copy with no arguments and hands it the click (task 1.1: the click arrived 0.2 ms after launch; `NSApplicationLaunchIsDefaultLaunchKey` was present and false). A registered dev copy with a higher `CFBundleVersion` never took a click or a launch.
- Opening the app while the menu runs reopens the running menu (task 1.1: Spotlight sent a reopen to the running process; no second process started).
- A running process keeps working when its app is swapped by rename under it, and a self-signed app in `~/Applications` can be replaced by rename without a prompt (task 1.1: a LaunchAgent's process swapped a rebuilt, self-signed copy into `~/Applications` with one `renamex_np(RENAME_SWAP)` while the menu ran from it; no prompt, and both running processes kept going).
- The service's `osascript` dialog shows no new privacy prompt when the service runs from inside the app (task 1.1: a `display dialog` from `osascript`, run by a LaunchAgent's process inside the app, showed at once and returned OK with no privacy prompt)
- Spike clean-up (12/17/2026): `local.agent-office.spike-agent` booted out (`launchctl print` returns 113) and its plist deleted; the spike app, its swap copy and the dev copy unregistered with `lsregister -u` and deleted (`lsregister -dump` lists no `local.agent-office.spike`); the throwaway self-signed identity lived in a scratch keychain file, never the login keychain, and that keychain was deleted. A Notification Center entry for "Agent Office Spike" may stay in System Settings; macOS gives no way to remove it from the command line..
- `AssociatedBundleIdentifiers` makes the system's login items name Agent Office. macOS may honour it only for a program and an app with the same Team ID, which a self-signed certificate lacks, so this is an observation in Hands-On Check 1, not a pass condition. Seen at the 7.2 install (12/17/2026): both LaunchAgents are listed by name as "Agent Office", as two entries, with no developer name, so the key names them but doesn't group them; the guide says so.
- `launchctl kickstart gui/<uid>/<label>` starts a loaded job that exited cleanly under `KeepAlive {SuccessfulExit: false}` (checked in task 4.4 by hand, 12/17/2026: a throwaway job running `sleep 2; exit 0` exited 0 and stayed `not running` with its run count at 1 for 15 s; `launchctl kickstart` ran it again (run count 2, exit 0); it was then booted out and its plist deleted).
- `swift build` works on the release runner (`macos-15` with Xcode), as `swiftc` does today (checked on the first release after merge).

## Ordering and Overlap

- **`add-self-update` is done.** It merged and was archived on the public `main` (`openspec/changes/archive/2026-12-14-add-self-update/`); this change consumes its browser update routes and event, `--mode` and the dialog for `auto`, the `post-update` verb, `plist_outdated`, `AgentOfficeVersion` in the app, the canonical-path test, `update-state.json` and its start code. Task 0.1 checks each against `main` before building.
- **Public history.** The plan was written on the old private history and moved onto the public `main` (2c74868) on 12/16/2026 with `git rebase --onto`; the old commit stays on the local branch `backup/add-menu-bar-app-pre-rewrite` until this change merges. Nothing of the old history is pushed.
- **Specs in force this change alters** (written against `main` 2c74868, rechecked in task 0.2): `self-update` "Verified Before Install", "Install Gate and Refusals", "Swap and Restart", "Install Outcome Recorded at Start", "Integration Brought to Version at Start", "Install Floor", "Update Command Input and Build" and "Update Test Hooks" (MODIFIED, scenario names kept); `service-lifecycle` "Foreground Run" (MODIFIED, exit 75 after a revert); `service-lifecycle` "Paths and Overrides" (MODIFIED) and its install, uninstall and notifier-bundle rules (REMOVED, moved to `mac-app`); `release-delivery` "Release Contents" and "Install From a Release" (REMOVED) and "Release Carries the Licence and Notices" (MODIFIED); `notifications` "Clicking Opens the Page" and "Update Notifications" (REMOVED, replaced by "A Click Opens the Page From the App" and "Update Notices"). The start guard is new `self-update` requirements (D15). `service-lifecycle` "Start-Up Order" is left as it is: a copy with the guard step would pass 500 characters and fail `--strict`, and "Start Guard Arming and Counting" states its own place in the order. Its code reads paths through `Targets`, so group 2 changes them in one place.

## Baseline

Recorded 12/16/2026 (task 0.3) on `feat/add-menu-bar-app` at 6866ea3, whose base is `main` 2c74868 (`origin/main` had not moved, so task 0.1's merge was a no-op). Every interface of `add-self-update` this change consumes is present: the browser update routes and `update_changed` (`service/browser_api.rs`), `plist_outdated`, `StateFile` and `before_serving` (`update/start.rs`), the swap and `AGENT_OFFICE_TEST_LAUNCHCTL` (`update/install.rs`, `update/config.rs`), `bootstrap_again` (`cli/update.rs`), `run_foreground` (`cli/service.rs`), the `post-update` verb (`service/notify.rs`, `macos/notifier/main.swift`) and `AgentOfficeVersion` (`macos/notifier/stamp-version.sh`).

| Command | Result |
|---|---|
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass: 798 passed, 3 ignored |
| `cargo build --release`, `sh macos/notifier/build.sh` | Pass (the Swift tests and `check-app.sh` don't exist yet) |
| `pnpm --dir web build`, `typecheck`, `test` | Pass: 286 unit tests |
| `pnpm --dir web e2e` | Pass: 215 |
| `sh scripts/docs/check-links.sh`, `openspec validate --all --strict` | Pass |

No pre-existing failures.

## Hands-On Check

To be recorded in task 7.2 (smoke) and task 10.1.

**Smoke (task 7.2, 12/17/2026, build 0.0.0-dev+1404956).** Installed over 0.1.0-pre.767 after a database backup. Read back: `<home>/bin` and `<home>/AgentOfficeNotifier.app` gone; `~/.local/bin/agent-office` points into `~/Applications/Agent Office.app`; `service status` running at the new version; `local.agent-office.menu` loaded and running from the app's `Agent Office` executable; the menu log shows it paired over the socket and opened its stream. Spotlight indexes the app. The lamp showed 8, and the browser's Waiting on You held 8 pages. The owner clicked Check Now (the checked time updated) and Open All Pages… (the page list opened). On a built-in display with a full menu bar, macOS hides the lamp behind the notch, as it does for any status item. Login items list two "Agent Office" entries (see Assumptions). The lamp showed on the external display. Only the count was compared; the menu's five rows weren't checked against the list, so Hands-On Check 10.1 step 2 covers them.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 0 | Independent design read (general-purpose subagent), before the decisions page | Same recommendations on all questions but one (automatic installs without a dialog, from the pre-replan `add-self-update`); flagged first rollout without a menu plist, Quit after KeepAlive, the swap under a running menu, title spoofing, Quit's meaning | All folded in: D2 `ensure_menu_job`, `SuccessfulExit: false`, D12 version exit, D8 title cleaning; Quit asked as question 2 |
| 1 | Fresh plan reviewer (general-purpose subagent), 12/11/2026 | 6 material, 10 minor: removing the switch broke "Turn On Waiting Modal" and two e2e tests; URLSession would store the 30-day cookie on disk; a failed swap could make the menu restart every 10 s; the spike reused the live bundle id; plan questions referenced but not defined; 30 s limit below the update routes' | Material: REMOVED "Turn On Waiting Modal" with its e2e and a11y steps in group 6; ephemeral session with no cookie store or cache (`testSessionStoresNoCookies`); `shouldRelaunch(running:onDisk:service:)` relaunches only when the bundle on disk matches the service; spike under `local.agent-office.spike`, unregistered after; Open Questions Q1 and Q2 and the Quit alert as a planner's call; 70 s for update check and install, 45 s idle limit on events. Minor: status-line order; declines on the updates route and the other setting bodies tested; `LogCode` refuses free text; Reconnecting named and Starting's timeout tested; no menu job without the helper executable; `swift build` without `--arch` and `--show-bin-path`, `.build/` ignored; CLI-layer tests for the new commands and a MODIFIED "Open Command"; the public-repo dependency on the roadmap row; hands-on steps for Install Now and the update click; D11 fallback wording; tests on the docs tasks and D13's file list. The `unattended-reopen` rewording was tried and dropped: a MODIFIED copy of that over-long requirement fails `--strict`, and "the browser route" already names the route whoever calls it |
| 2 | Same reviewer, confirmation pass | 0 material, 1 minor (task 2.3 didn't name the start-up's `Launchctl` under test hooks) — "No further material findings" | Task 2.3 names `SystemLaunchctl` in release builds and the update code's stand-in under test hooks, failing closed |
| 3 | Independent design read (general-purpose subagent), after the owner's plan answer | Compared moving the helper bundle (A), a separate launcher (B) and one app holding everything (C); recommended C, kept id, `~/Applications`, one manual crossing | D14 added; group 2 One App; `mac-app` spec; Q2 redrafted as Q3 |
| 4 | Fresh plan reviewer (general-purpose subagent), 12/11/2026 | 5 material, 10 minor: install through the `~/.local/bin` link would be refused (non-canonical `current_exe`); REMOVED requirements dropped the asset name, embedded UI and plugin, release signing, `AGENT_OFFICE_HOME`, the PATH warning and ignored bootout errors; "Paths and Overrides" in force still named `<home>/bin`; task 0.2's update-click text contradicted D14; spike checks (e) and (f) run from a terminal could pass falsely | Material: canonical `current_exe` and `install_via_link_uses_installed_app`; the lost rules carried into `mac-app` (new "Install Links and Loads the Jobs"), pins "ad hoc in a source build", orphaned tests named; MODIFIED "Paths and Overrides", "Update Test Hooks" listed, task 0.2 greps every spec in force; task 0.2 and the notifications delta start Agent Office on a click with no menu; spike signed with a stable identity, swap and dialog run from a throwaway LaunchAgent, dev copy stamped higher. Minor: stale task numbers; `service/notify.rs`; the crossing's noise stated in D14, Risks and the operations task; swap source and `EXDEV`; layout checked by `check-app.sh` in the acceptance commands; failed start alert, `menu.ready`, `NSApplicationLaunchIsDefaultLaunchKey`, reopen starts the service; login-items naming moved to Assumptions; temp-copy sweep; quarantine warning and `gh release download`; `self-update` in the proposal's capabilities |
| 5 | Same reviewer, confirmation pass | 0 material, 4 minor (task 6.1 and two design lines still described the old launch; nothing required `menu.ready`; the link and jobs had no named test) — "No further material findings" | Task 6.1 follows D14's launch; Global Constraints and Planner's Calls updated; `mac-app` requires `menu.ready`; `install_links_and_loads_both_jobs` and `install_warns_when_local_bin_is_not_on_path` named |
| 6 | Fresh plan reviewer (general-purpose subagent), after the move to the public `main` and D15 | 5 material: the release's own `service install` removed the copy the CLI path kept; a failed revert had no outcome; a moved schema after 3 crashes never tried the store again; "Install Gate and Refusals" still named `<home>/bin`; "armed" was decided outside the process that armed. 10 minor (notice bodies and titles, unwritable state file, Interfaces renumbering, kept test names, tarball licence, start order and foreground exit codes, D4 prefix, loader kills) | Install keeps `previous/` for its own update; the CLI writes the state file before the move and puts the app back before every bootstrap; a failed revert records `start_failed` `revert_failed`; a refused revert opens the store; busy reads decide next start; an armed-in-this-process flag, with the revert under the lock; MODIFIED "Install Gate and Refusals", "Install Outcome Recorded at Start" and "Foreground Run"; the minors fixed |
| 7 | Same lane, fresh confirmation reviewer | 0 material, 10 minor (CLI put-back under a loaded job; "refused" undefined; a busy read on the counter path never opened the store; `start_failed` in "Update Notices"; the Ordering list; the CLI move's failure rule; decision 2's wording; a second applications-folder source; signal stops counted; the proposal's file list). No further material findings | The CLI boots the job out before a put-back and copies across volumes; `start_failed` refuses a revert on both paths; can't-tell opens the store on the counter path; signal stops take their count back; the test applications folder comes from `Targets`; the rest fixed as named |
| 8 | Branch review at T3 (6 independent reviewers: update engine, install, menu client, menu, release, specs and docs), 7c051b5, 12/16/2026 | 1 material, raised by 2 of 6: dev and e2e services posted through the installed app whatever their home. About 20 minor: uninstall didn't check its home; install and uninstall replaced or removed any app at the path; the kept app could be half copied across volumes; signature tests didn't check paths; a quit from outside the menu skipped Quit; shared socket checks; unauthorized reconnect backoff; spec Purpose sections; home wording; guide notices; doc and plan slips | Posts only for the installed service's home, and e2e gets its own `HOME`; uninstall refuses another home's service; install and uninstall touch only an app with our id; the kept app is copied through a temp name; codesign fake records paths; any other quit exits 1; one shared socket check; 60 s backoff after an unauthorized stream; specs, design, guide, operations and docs reworded |
