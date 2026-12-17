# status-menu Specification

## Purpose

The Agent Office menu in the macOS menu bar: how it starts and pairs, how it reads the service and stays current, what it shows and does, Quit and Start Service, its icon, and how it follows a self-update.

## Requirements

### Requirement: Menu App Runs Under Its Own LaunchAgent
The app's main executable SHALL accept a third verb, `menu`, which runs it as a long-running menu bar app; `post` and `post-update` SHALL behave as before, and a launch with no arguments SHALL follow `mac-app`, "Opening the App". The menu SHALL be started by the LaunchAgent `local.agent-office.menu` (`service-lifecycle`), and SHALL exit 0 only after Quit, 75 when it must be started again from a new bundle, and 1 on a fatal error or any other quit, so its LaunchAgent starts it again.

#### Scenario: Verbs (`testVerbParsing`)
- **WHEN** the argument parser gets `menu`, `post p t`, `post-update t b`, no arguments, `-psn_0_1`, and `bogus`
- **THEN** it returns menu, post, post-update, open, open, and a usage error (exit 2)

### Requirement: The Menu Pairs on the Owner Channel
The menu SHALL read the port from `<home>/service.json` and talk to `http://127.0.0.1:<port>` only. It SHALL pair at launch, and once again after a 401, by reading `<home>/socket-token`, calling `POST /pair-codes` on the agent socket with that token, and at once posting the code to `POST /api/pair` (`browser-access`, "A Native Client Pairs in One Process"). A second 401 in a row SHALL leave it reconnecting rather than pair again at once.

#### Scenario: Socket pairing request (`testSocketPairRequestCarriesToken`)
- **WHEN** `SocketClient.pairCode` talks to a test Unix socket server in a temp home whose `socket-token` holds `T`
- **THEN** the server reads one `POST /pair-codes` with `X-Agent-Office-Token: T`, and the call returns the `code` from its JSON reply

#### Scenario: Pair again once on 401 (`testRepairsOnceOn401`)
- **WHEN** a GET gets 401, pairing succeeds, and the retried GET gets 401 again
- **THEN** pairing ran exactly once more and the client reports unauthorized

### Requirement: The Token Goes Only to a Checked Port
After an unreachable service, a timeout or a closed stream, the menu SHALL get an answer to `GET /ping` on the agent socket and read `<home>/service.json` again before it sends the session token to the port. Pairing counts as checked, since the code came over the socket and the port is read after it.

#### Scenario: Token never sent unchecked (`testTokenNeverSentWhenSocketPingFails`)
- **WHEN** the service was unreachable, a request timed out or the stream ended, and the socket's `GET /ping` then fails
- **THEN** no request carrying the session token is sent, and the port is read from `service.json` again once the ping answers

### Requirement: Menu Requests Meet the Owner Channel Guards
Every request SHALL carry `Cookie: ao_session=<token>` and `X-Agent-Office: 1`, and every request other than GET SHALL carry `Origin: http://127.0.0.1:<port>`. A `Set-Cookie` with a new token SHALL replace the one held in memory; no cookie store or cache SHALL keep it.

#### Scenario: Guard headers (`testOwnerRequestsCarryGuardHeaders`)
- **WHEN** the client sends a GET and a POST through a stubbed URL protocol after pairing
- **THEN** both carry the cookie and `X-Agent-Office: 1`, only the POST carries `Origin: http://127.0.0.1:<port>`, and the URL host is `127.0.0.1:<port>`

#### Scenario: No cookie store (`testSessionStoresNoCookies`)
- **WHEN** the client's session configuration is read after pairing
- **THEN** it has no cookie storage, accepts no cookies, sets none itself and has no URL cache

#### Scenario: Limits (`testRequestLimits`)
- **WHEN** the client sends each route through the stub
- **THEN** update check and install use 70 s, the two turn-on routes 75 s, the event stream an idle limit of 45 s and no overall limit, and the rest 30 s

#### Scenario: Refreshed cookie (`testNewSetCookieReplacesToken`)
- **WHEN** a reply sets `ao_session` to a new token
- **THEN** the next request carries the new token

### Requirement: The Menu Stays Current From the Event Stream
The menu SHALL open `GET /api/events` before it reads, then read `GET /api/pages`, `GET /api/settings` and `GET /api/updates`, and read all three again on every event and on `resync`, at most once every 500 ms. When the stream ends it SHALL reopen it after 1 s, backing off to 5 s (60 s after a stream refused as unauthorized even after a fresh pairing), and read everything again once it is open.

#### Scenario: Stream parsing (`testEventStreamParsesEnvelopesAndResync`)
- **WHEN** the parser is fed a keep-alive comment, an event split across two chunks, and a `resync` envelope
- **THEN** it yields the event once, then `resync`, and ignores the comment

#### Scenario: Subscribe first, then read (`testReadsAfterStreamOpens`)
- **WHEN** the client starts against a stub that records request order
- **THEN** `/api/events` is requested before any of the three reads, and two events within 500 ms cause one further read of each

### Requirement: Service State in the Menu
The menu SHALL show the service as Running while the event stream is open; Restarting for up to 60 s after the stream drops while an install was in progress; Starting for up to 15 s after Start Service; otherwise, while the stream is down, it SHALL run `agent-office service status` every 5 s and show Reconnecting (sections kept) while it reports `running` or `running (slow)`, and Not Running when it reports `not running`.

#### Scenario: Starting times out (`testStartingTimesOut`)
- **WHEN** Start Service is chosen and 16 s pass with the stream down and `service status` reporting `not running`
- **THEN** the state is Starting, then Not Running

#### Scenario: Reconnecting (`testReconnectingKeepsSections`)
- **WHEN** the stream drops with no install in progress and `service status` reports `running (slow)`
- **THEN** the header reads "Running · reconnecting…" and the waiting and updates sections keep their last content

#### Scenario: Restarting after an install (`testStreamDropDuringInstallReadsRestarting`)
- **WHEN** the stream drops while the last `GET /api/updates` had `installing` set, then 61 s pass with the stream still down and `service status` reporting `not running`
- **THEN** the state is Restarting, then Not Running

### Requirement: The Menu While Not Running
When Not Running, the menu SHALL show only its header, Start Service and Quit Agent Office, and the icon SHALL be greyed.

#### Scenario: Not running (`testNotRunningShowsOnlyStartAndQuit`)
- **WHEN** the model is built for Not Running with waiting pages and an update known from before
- **THEN** its entries are the header, Start Service and Quit Agent Office, and the icon is marked disabled

### Requirement: Menu Bar Icon Shows the Waiting Count
The status item SHALL show a one-colour template image of the app's desk lamp, with the Waiting on You count as its title when the count is above 0 ("99+" above 99) and no title at 0. Its accessibility label SHALL be "Agent Office, N waiting", or "Agent Office, not running".

#### Scenario: Count (`testIconTitleShowsCount`)
- **WHEN** the icon model is built for 0, 2 and 150 waiting pages, and for Not Running
- **THEN** the titles are empty, "2", "99+" and empty, and the labels name the count or "not running"

### Requirement: Menu Sections
While Running, the menu SHALL hold, in order: a header naming the version and state; the Waiting on You section; the Updates section; Unattended Reopen, checked when on; and Quit Agent Office.

#### Scenario: Order (`testMenuModelSectionsInOrder`)
- **WHEN** the model is built for Running with one waiting page, no update and Unattended off
- **THEN** the entries are the header, the Waiting on You heading, the page, Open Waiting on You…, Open All Pages…, the Updates section, Unattended Reopen unchecked and Quit Agent Office, in that order

### Requirement: Waiting Pages in the Menu
The Waiting on You section SHALL list at most 5 waiting pages, newest `updated_ms` first, each with its age, then Open Waiting on You… and Open All Pages…, or "Nothing waiting" and Open All Pages…. A page SHALL run `agent-office open -- <page-id>`, Open Waiting on You… `agent-office open --waiting`, and Open All Pages… `agent-office open`, with the notifier's program and home rules.

#### Scenario: Five newest (`testWaitingListsFiveNewestFirst`)
- **WHEN** seven pages wait with different `updated_ms`
- **THEN** the section is headed "Waiting on You (7)" and lists the five newest, newest first

#### Scenario: Open actions (`testOpenActionsRunTheCli`)
- **WHEN** a waiting page, Open Waiting on You… and Open All Pages… are chosen
- **THEN** the actions are `open -- <id>`, `open --waiting` and `open`, each a separate argv item and none through a shell

### Requirement: Updates Section Status
The Updates section SHALL show a status line, the first that applies of "Installing <to>…", "<version> is available", "Couldn't check: <detail>" and "Up to date", when it last checked, the Last Install line in the words `add-self-update` set for it, and "Run agent-office service install to finish updating" when `plist_outdated`. While an update is available, a refused install SHALL show its reason in the status line.

#### Scenario: Status lines (`testUpdateStatusLines`)
- **WHEN** the model is built for installing `0.2.0`, for `0.2.0` available with a `fetch_failed` error, for a `fetch_failed` error with no update known, and for up to date with no error
- **THEN** the status lines are "Installing 0.2.0…", "0.2.0 is available", "Couldn't check: " with the detail, and "Up to date"

#### Scenario: Last Install wording (`testLastInstallTextMatchesWordingTable`)
- **WHEN** `LastInstallText` is given no install and each outcome in the wording table, including a null `to`
- **THEN** each text equals the table's, with "the update" for a null `to`

#### Scenario: Refusal shown (`testInstallRefusalReasons`)
- **WHEN** Install Now gets 409 `run_open`, 409 `update_running`, and 500 `download_failed`
- **THEN** the status line reads the plain-words reason for each

#### Scenario: Plist outdated (`testPlistOutdatedLine`)
- **WHEN** the model is built with `plist_outdated: true`
- **THEN** the section holds "Run agent-office service install to finish updating"

### Requirement: Updates Section Controls
The Updates section SHALL offer Install Now when an update is available and none is installing, Check Now, an Updates submenu (Off, Notify, Install Automatically) and a Channel submenu (Stable, Prerelease) with the current one checked. While installing, Check Now and both submenus SHALL be disabled.

#### Scenario: Disabled while installing (`testInstallingDisablesUpdateActions`)
- **WHEN** the model is built with `installing` set
- **THEN** Install Now is absent and Check Now and both submenus are disabled

### Requirement: Owner-Only Turn-Ons Go Through the Service's Dialog
Choosing Install Automatically SHALL post only `{mode: "auto"}` to `POST /api/updates/settings`, and turning Unattended Reopen on SHALL post only `{on: true}` to `POST /api/settings/unattended`, each with a 75 s limit. The menu SHALL draw no confirm of its own for either and SHALL use no route that skips the service's dialog. Turning either off SHALL need no dialog.

#### Scenario: Exact bodies (`testTurnOnsPostOnlyTheirRoute`)
- **WHEN** Install Automatically and then Unattended Reopen are chosen against a stub that records requests
- **THEN** exactly one `POST /api/updates/settings` with `{"mode":"auto"}` and one `POST /api/settings/unattended` with `{"on":true}` were sent, each with a 75 s limit

### Requirement: Pending Confirm in the Menu
While a turn-on request is out, its item SHALL read "Confirm on your Mac…" and be disabled. A decline is the unattended route's `confirmed: false`, or the updates route's reply with a `mode` other than `auto`; then the item SHALL show the earlier state.

#### Scenario: Pending and declined (`testPendingConfirmThenDeclined`)
- **WHEN** the unattended request is out, then answers `{on: false, confirmed: false}`; and separately Install Automatically is out, then the updates route answers with `mode: "notify"`
- **THEN** each item reads "Confirm on your Mac…" disabled, then its earlier state, enabled

#### Scenario: Other setting bodies (`testUpdateSettingBodies`)
- **WHEN** Off, Notify, Stable, Prerelease and Unattended Reopen off are chosen
- **THEN** the bodies are `{"mode":"off"}`, `{"mode":"notify"}`, `{"channel":"stable"}`, `{"channel":"prerelease"}` and `{"on":false}`, each with a 30 s limit and none shown as pending

### Requirement: Page Titles Are Cleaned
Every page title shown in the menu SHALL have each run of whitespace turned into one space, control characters and the Unicode bidi controls U+200E, U+200F, U+202A–U+202E and U+2066–U+2069 removed, be trimmed, and be cut to 50 characters with "…"; a title that cleans to nothing SHALL show the page id. A check's error detail SHALL be cleaned the same way and cut to 80. Titles SHALL be set as plain menu item titles, never parsed as markup.

#### Scenario: Cleaning (`testCleanTitleRemovesControlsAndBidiAndCuts`)
- **WHEN** `cleanTitle` gets a title with a newline, a tab, U+202E, U+0007 and 80 characters
- **THEN** it returns one line with none of them, 50 characters ending in "…"

### Requirement: Quit Stops Agent Office
Quit Agent Office SHALL first ask in an app-drawn alert whether to quit, saying agents can't publish pages or get answers until Agent Office is opened again. On Quit it SHALL run `agent-office service stop` (10 s limit) and, when that succeeds, exit 0, so its LaunchAgent doesn't start it again. When the stop fails it SHALL show the error and keep running. Cancel SHALL change nothing.

#### Scenario: Quit (manual check, Hands-On Check 5)
- **WHEN** the owner chooses Quit Agent Office and confirms
- **THEN** `agent-office service status` reports `not running`, the menu is gone, and neither comes back until Agent Office is opened, `agent-office service start` runs, or the next login

#### Scenario: Quit always present (`testQuitEntryAlwaysPresent`)
- **WHEN** the model is built for Running, Restarting, Starting and Not Running
- **THEN** each ends with Quit Agent Office, key equivalent ⌘Q

### Requirement: Start Service From the Menu
While Not Running, Start Service SHALL run `agent-office service start` and show Starting until the event stream opens or 15 s pass. If the command fails, Starting SHALL end at once and the menu SHALL show the CLI's error in an alert.

#### Scenario: Start (manual check, Hands-On Check 6)
- **WHEN** the service is booted out from a terminal and the owner chooses Start Service
- **THEN** the menu shows Starting, then Running

### Requirement: The Menu Follows a Self-Update
After each read of `GET /api/updates` that names the service's `version`, the menu SHALL read its bundle's `AgentOfficeVersion` from disk afresh and exit 75, so its LaunchAgent starts the new app, only when the version it launched with, the one on disk and the service's `version` are all set, the one on disk equals the service's, and the one it launched with doesn't. Otherwise it SHALL keep running.

#### Scenario: Relaunch rule (`testVersionMismatchRequestsRelaunch`)
- **WHEN** `shouldRelaunch` is asked for (running, on disk, service) = (`0.1.0`, `0.2.0`, `0.2.0`), (`0.2.0`, `0.2.0`, `0.2.0`), (`0.1.0`, `0.2.0`, `0.1.0`), (none, `0.2.0`, `0.2.0`) and (`0.1.0`, none, `0.2.0`)
- **THEN** only the first is true, so the menu never restarts before the service runs the new version

### Requirement: Menu Logs Hold No Page Text
The menu's log lines SHALL hold only event and route names, status codes, error codes and outcomes: never a page title or data, a pairing code, a session token or the socket token.

#### Scenario: Log line shape (`testLogLinesTakeCodesOnly`)
- **WHEN** the logging helper's API is used
- **THEN** it accepts only a `LogEvent` case, an optional `LogCode` (which refuses anything but `[a-z_]{1,40}`, so a title can't be passed) and an optional status number, and has no entry point that takes free text
