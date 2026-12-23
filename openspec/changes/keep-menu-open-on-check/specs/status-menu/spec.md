## MODIFIED Requirements

### Requirement: Service State in the Menu
The menu SHALL show the service as Running while the event stream is open; Restarting for up to 60 s after the stream drops while an install was in progress; Starting for up to 15 s after Start Service; otherwise, while the stream is down, it SHALL run `agent-office service status` every 5 s and show Reconnecting (sections kept) while it reports `running` or `running (slow)`, and Not Running when it reports `not running`.

#### Scenario: Starting times out (`testStartingTimesOut`)
- **WHEN** Start Service is chosen and 16 s pass with the stream down and `service status` reporting `not running`
- **THEN** the state is Starting, then Not Running

#### Scenario: Reconnecting (`testReconnectingKeepsSections`)
- **WHEN** the stream drops with no install in progress and `service status` reports `running (slow)`
- **THEN** the header reads "Running · Reconnecting…" and the waiting and updates sections keep their last content

#### Scenario: Restarting after an install (`testStreamDropDuringInstallReadsRestarting`)
- **WHEN** the stream drops while the last `GET /api/updates` had `installing` set, then 61 s pass with the stream still down and `service status` reporting `not running`
- **THEN** the state is Restarting, then Not Running

### Requirement: Waiting Pages in the Menu
The Waiting on You section SHALL list at most 5 waiting pages, newest `updated_ms` first, each with its age ("Now" under a minute), then Open Waiting on You… and Open All Pages…, or "Nothing Waiting" and Open All Pages…. A page SHALL run `agent-office open -- <page-id>`, Open Waiting on You… `agent-office open --waiting`, and Open All Pages… `agent-office open`, with the notifier's program and home rules.

#### Scenario: Five newest (`testWaitingListsFiveNewestFirst`)
- **WHEN** seven pages wait with different `updated_ms`
- **THEN** the section is headed "Waiting on You (7)" and lists the five newest, newest first

#### Scenario: Open actions (`testOpenActionsRunTheCli`)
- **WHEN** a waiting page, Open Waiting on You… and Open All Pages… are chosen
- **THEN** the actions are `open -- <id>`, `open --waiting` and `open`, each a separate argv item and none through a shell

### Requirement: Pending Confirm in the Menu
While a turn-on request is out, its item SHALL read "Confirm on Your Mac…" and be disabled. A decline is the unattended route's `confirmed: false`, or the updates route's reply with a `mode` other than `auto`; then the item SHALL show the earlier state.

#### Scenario: Pending and declined (`testPendingConfirmThenDeclined`)
- **WHEN** the unattended request is out, then answers `{on: false, confirmed: false}`; and separately Install Automatically is out, then the updates route answers with `mode: "notify"`
- **THEN** each item reads "Confirm on Your Mac…" disabled, then its earlier state, enabled

#### Scenario: Other setting bodies (`testUpdateSettingBodies`)
- **WHEN** Off, Notify, Stable, Prerelease and Unattended Reopen off are chosen
- **THEN** the bodies are `{"mode":"off"}`, `{"mode":"notify"}`, `{"channel":"stable"}`, `{"channel":"prerelease"}` and `{"on":false}`, each with a 30 s limit and none shown as pending

### Requirement: Updates Section Status
The line under Check Now SHALL be the first that applies of "Installing <to>…", the item "Install <version>" while an update is available, "Couldn't check: <reason>" and "Up To Date". Under "Install <version>", one more line SHALL show why the last install was refused, else why the last check failed. Then SHALL come the Last Install line ("Last Install: None Yet", or "Last Install, <ago>:" with the outcome in the words `add-self-update` set for it), and the "finish updating" line when `plist_outdated`.

#### Scenario: Status lines (`testUpdateStatusLines`)
- **WHEN** the model is built for installing `0.2.0`, for `0.2.0` available, for a `fetch_failed` error with no update known, and for up to date with no error
- **THEN** the line after Check Now reads "Installing 0.2.0…", "Install 0.2.0" (an item that installs), "Couldn't check: " with the detail, and "Up To Date"; and an available version that cleans to nothing reads "Install Update"

#### Scenario: Failed check with an update known (`testFailedCheckShowsUnderAKnownUpdate`)
- **WHEN** the model is built for `0.2.0` available with a `fetch_failed` error
- **THEN** Check Now reads "Check Failed", the outcome line is "Install 0.2.0", and the line after it reads "Couldn't check: " with the detail

#### Scenario: Last Install wording (`testLastInstallTextMatchesWordingTable`)
- **WHEN** `LastInstallText` is given no install and each outcome in the wording table, including a null `to`
- **THEN** each text equals the table's, with "the update" for a null `to`, after "Last Install: None Yet" or "Last Install, 5m Ago:"

#### Scenario: Refusal shown (`testInstallRefusalReasons`)
- **WHEN** the install item gets 409 `run_open`, 409 `update_running`, and 500 `download_failed`
- **THEN** the line after "Install <version>" reads the plain-words reason for each

#### Scenario: Plist outdated (`testPlistOutdatedLine`)
- **WHEN** the model is built with `plist_outdated: true`
- **THEN** the section holds "Run agent-office service install to finish updating"

### Requirement: Updates Section Controls
The Updates section SHALL offer "Install <version>" when an update is available and none is installing, Check Now, an Updates submenu (Off, Notify, Install Automatically) and a Channel submenu (Stable, Prerelease) with the current one checked. While installing, Check Now and both submenus SHALL be disabled.

#### Scenario: Disabled while installing (`testInstallingDisablesUpdateActions`)
- **WHEN** the model is built with `installing` set
- **THEN** there is no install item and Check Now and both submenus are disabled

## ADDED Requirements

### Requirement: Check Now Keeps the Menu Open
Choosing Check Now by click, Return, Space or an accessibility press SHALL start a check and leave the menu open, and the menu SHALL show the check's progress and outcome in place. Assistive technology SHALL see Check Now as one menu item with its title, its badge text, its enabled state and a press action.

#### Scenario: Progress in place (`testCheckNowShowsItsProgress`)
- **WHEN** Check Now is chosen with the menu up to date, and the reply then has `0.2.0` available
- **THEN** Check Now reads "Checking…" and stays enabled, then reads when it checked, and the line under it goes from "Up To Date" to "Install 0.2.0"

#### Scenario: The menu stays open (manual check, task 2.4)
- **WHEN** Check Now is chosen by click, Return, Space and an accessibility press
- **THEN** the menu stays open each time and shows the result, including when the menu was opened by opening the app

### Requirement: Check Now Shows Its State
Beside its title, Check Now SHALL show the first that applies of "Checking…" while a check it started is out and nothing is installing, "Check Failed" when the last check failed, and when it last checked ("Checked 4m Ago"); before the first check it SHALL show nothing.

#### Scenario: Badge (`testCheckNowBadge`)
- **WHEN** the model is built with a check out, with a check out while installing, with a `fetch_failed` error, with a check 4 minutes ago, and before any check
- **THEN** Check Now shows "Checking…", "Checked 4m Ago", "Check Failed", "Checked 4m Ago" and nothing

### Requirement: One Check at a Time From the Menu
While a check started from the menu is out, or an install is under way, choosing Check Now SHALL send nothing. It SHALL stay enabled while checking, so it keeps the highlight.

#### Scenario: Pressed twice (`testRepeatCheckIsIgnored`)
- **WHEN** Check Now is chosen while its check is out, and while an install is under way
- **THEN** no request is accepted either time, and one is accepted again once the check has ended

### Requirement: An Open Menu Changes in Place
A change to the menu SHALL leave the items that stay where they are, so an open menu keeps its highlight and an open submenu.

#### Scenario: Items that stay aren't touched (`testCheckNowIsNeverMoved`)
- **WHEN** the menu changes between any two of its states that both show the Updates section
- **THEN** the edits neither remove nor insert Check Now

### Requirement: A Check That Gets No Answer Says So
When a check request fails or its reply can't be read, the menu SHALL show "Couldn't check: " with a plain reason until the next Check Now or install, a view with a newer check, or the menu closes after showing it. While the service is Restarting, Starting or Not Running it SHALL keep no such failure.

#### Scenario: Reasons (`testFailedCheckRequestSaysWhy`)
- **WHEN** the request ends unreachable, timed out, unauthorized, refused, and with a reply that isn't an updates view
- **THEN** the reasons read "Agent Office didn't answer", "it took too long", "reconnecting to Agent Office", "it stopped (refused)" and "it stopped (bad_reply)"

#### Scenario: Cleared (`testCheckFailureClears`)
- **WHEN** a failure is shown and then, separately, Check Now is chosen, an install is chosen, a view with a different `last_check_ms` is read, the menu closes, and the service goes Not Running
- **THEN** the failure is gone each time, and a view with the same `last_check_ms` keeps it
- **AND** a request that fails after a newer check was read leaves no failure

### Requirement: A Check Is Spoken
For a check started from the menu, while the menu is open, the menu SHALL ask assistive technology to announce "Checking for updates" and then the outcome, once. A failed check SHALL be announced as failed even when an update is known. A check the service runs by itself SHALL announce nothing.

#### Scenario: Announcements (`testCheckAnnouncements`)
- **WHEN** a check is out, then ends with `0.2.0` available, with nothing newer, with an error, with an error while `0.2.0` is known, with an install under way, and with the service Not Running
- **THEN** the texts are "Checking for updates", then "0.2.0 is available", "Up to date", "Couldn't check: " with the reason for both errors, "Installing 0.2.0", and none

#### Scenario: Spoken once (manual check, task 2.4)
- **WHEN** an accessibility observer watches a check from the menu, a check the service runs itself, and one that ends after the menu closed
- **THEN** it hears each text once for the first, and no outcome for the others
