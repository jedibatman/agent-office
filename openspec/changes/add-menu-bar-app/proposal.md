# Proposal: Add Menu Bar App

## Why

On 12/11/2026 the owner decided that update controls, and controls like them, belong in a macOS menu bar app that is effectively the agent service, not in browser screens: "The service already runs the CLI in server mode, so a menu bar app is the next step." [`add-self-update`](../archive/2026-12-14-add-self-update/) was replanned the same day to ship its engine with no screen: its browser routes (`GET /api/updates`, `POST /api/updates/settings|check|install`) and the `update_changed` event are kept as this app's API, and until this change lands the owner reads update news in a notification and acts with `agent-office update`. The owner settled this change's scope and look on the page `add-menu-bar-app-decisions` (v1, design D1), and on the plan page asked for the ideal end state rather than a split into smaller changes: Agent Office becomes one Mac app the owner opens like any other (design D14).

## What Changes

- **A self-update that can't start is put back** (owner, 12/16/2026). The installing build keeps the app it replaces until the new build serves. If the new build fails before serving and the database schema hasn't moved, it puts the previous app back, the version is set aside and one "Update didn't take" notice is posted. If the schema moved, it reports once and keeps restarting so a fixed install can take over.
- **One app.** Agent Office becomes `~/Applications/Agent Office.app`, holding the service and CLI binary and the menu; the home keeps only data. Opening it (Spotlight, Finder, the Dock) starts Agent Office and shows the menu. Install moves today's layout into it once; a self-update replaces the whole app in one rename; a release ships the app.
- **A menu bar app.** The app's main executable, today's notifier helper, grows into a long-running menu bar app, kept alive by its own LaunchAgent. Its icon shows the Waiting on You count. One native menu, in sections: the service's version and state; up to five waiting pages and links to Waiting on You and all pages; the update status, Install Now, Check Now, the Last Install line, and the update mode and channel; Unattended Reopen; and Quit Agent Office.
- **The menu talks to the service as the owner.** It pairs itself on the Owner Channel at launch (a one-use code fetched over the socket and traded at once) and keeps its session in memory. Turning on Install Automatically or Unattended Reopen still shows the service's Confirm on your Mac dialog.
- **Quit stops Agent Office.** Quitting from the menu stops the service too; opening the app brings both back, as do the next login and `agent-office service start`. The menu offers Start Service when the service is down for any other reason.
- **New commands:** `agent-office service start`, `agent-office service stop` and `agent-office menu`, and `agent-office open --waiting`.
- **Notification clicks reach the running menu.** A page notification still opens the page; an update notification opens the menu.
- **Browser Settings shows Unattended Reopen read-only** and says to change it from the menu bar.
- **Architecture:** the Owner UI gets a second face, the status menu, and the platform contract gains an optional Status Menu capability.

## Capabilities

### New Capabilities

- `mac-app`: the one app: its layout, signing, install, the move from today's layout, uninstall, opening it, the self-update swap and the release.
- `status-menu`: the menu bar app: how it starts, pairs, reads and stays current, what it shows and does, Quit, Start Service, its icon, and how it follows a self-update.

### Modified Capabilities

- `service-lifecycle`: the menu's LaunchAgent, written by install and removed by uninstall, and loaded by the installed service at start; the old install and uninstall rules move to `mac-app`.
- `release-delivery`: the release's contents and install move to `mac-app`.
- `self-update`: its check, swap and installed-binary rules follow the app layout, and it gains the start guard.
- `cli`: `service start`, `service stop`, `menu` and `open --waiting`.
- `browser-access`: pairing by a native client in one process.
- `browser-ui`: the Settings view shows Unattended Reopen read-only; the Turn On waiting modal goes.
- `notifications`: a running menu takes notification clicks; a click finds the CLI beside the app's executable.

## Impact

- **Swift, `macos/notifier/`:** becomes a Swift package (`Package.swift`): a library `AgentOfficeKit` (service files, socket pairing, the Owner Channel client, the event stream parser, the menu model, title cleaning, the Last Install wording) with `swift test` tests, and the executable (today's `main.swift` plus the menu controller). `build.sh` builds it with `swift build` and assembles `Agent Office.app` with the Rust binary inside, keeping the id `local.agent-office.notify` and both signing requirements. A one-colour menu bar icon renders from the Lucide `lamp-desk` mark.
- **Rust:** `crates/agent-office/src/launchd.rs` (the app layout, install, the older layout's move and uninstall; the menu plist, its install and uninstall, label-taking `Launchctl` methods and `kickstart`, start and stop); `crates/agent-office/src/cli/service.rs`, `cli/open.rs` and `cli/mod.rs` (`service start`, `service stop`, `menu`, `open --waiting`); the service's start-up (load the menu job, installed binary only); `service/notify.rs`; the update code's check and swap; the start guard (`update/guard.rs`, `update/start.rs`, `update/install.rs`, `service/mod.rs`, `cli/service.rs`, `cli/update.rs`, `launchd.rs`).
- **Release:** `.github/workflows/release.yml` builds, signs and ships the app.
- **Web:** `web/src/views/Settings.vue` (read-only Unattended line, no waiting modal), `web/src/api.ts`; `web/e2e/unattended.spec.ts`, `dialog.spec.ts`, `a11y.spec.ts`.
- **Docs:** `docs/architecture/concepts.md` and `docs/architecture/README.md` (the Owner UI's two faces, both context diagrams, rule 10's wording), `bindings/platform/README.md` (Status Menu), `bindings/platform/macos.md`, `runtime.md`, `security.md`, `flows.md`, `docs/guide.md`, `docs/operations.md`, `docs/development.md`, `DESIGN.md`, `docs/roadmap.md`.
- **Ordering:** `add-self-update` (done, archived 12/14/2026) and the public repo move (done) came first; implementation starts on the owner's go-ahead after this plan's approval.
