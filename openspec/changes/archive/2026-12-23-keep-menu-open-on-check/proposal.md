## Why

Choosing Check Now in the menu bar closes the menu, so you have to open it again to see whether there is an update. The owner, 12/23/2026: "one small gripe for the system tray app (or whatever it is called) is to have the check now selection keep the menu up rather than have me go back and see if there is an update available".

macOS closes a menu whenever a standard item is chosen, and AppKit has no setting to stop it. An item that draws itself can do its work and leave the menu open.

## What Changes

- **Check Now keeps the menu open and shows what it found.** Its badge reads "Checking…", then the line under it shows the result. A click, Return, Space and VoiceOver all do the same.
- **One line under Check Now holds the result.** It reads "Up To Date", or becomes "Install 0.1.0-pre.1200" when there is an update, which replaces the orange "is available" line and Install Now. The status line above Check Now goes.
- **A check that fails always says so.** Today a check request the service never answers shows nothing, and a failed check is hidden while an update is already known.
- **The menu's short labels use Title Case:** Up To Date; Last Install: None Yet; Last Install, 2h Ago:; Checked 4m Ago; Nothing Waiting; Confirm on Your Mac…; Running · Reconnecting…; and Now, for a page that changed under a minute ago. Sentences stay as they are.
- **`DESIGN.md` allows an item Agent Office draws itself,** names Check Now as the only one, and says what it takes to add another. Its Title Case rule covers the menu's labels.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `status-menu`: a new requirement for Check Now keeping the menu open; the Updates section's status, order and controls; the wording of the labels above.

## Impact

- **Code:** `macos/notifier/Sources/AgentOfficeKit/` (`MenuModel.swift`, `State.swift`, `LastInstallText.swift`, new `MenuEdits.swift`) and `macos/notifier/Sources/agent-office-notifier/` (`MenuController.swift`, new `CheckNowView.swift`, which holds the item and its view).
- **Tests:** `macos/notifier/Tests/AgentOfficeKitTests/` (`MenuModelTests.swift`, `LastInstallTextTests.swift`, new `MenuEditsTests.swift`).
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/operations.md`, `docs/architecture/flows.md`, `docs/architecture/security.md`, `docs/architecture/README.md`, `docs/architecture/bindings/platform/macos.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No service, CLI, browser UI, plugin or schema change.
