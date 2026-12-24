Whole branch: review tier T2 (public types in `AgentOfficeKit` change; the menu's request handling changes).

## 1. The Model (Review Tier T2)

- [x] 1.1 Change the label wording (D3): in `MenuModelTests.swift`, `testPendingConfirmThenDeclined`, `testUpdateSettingBodies` (its "nothing reads Confirm" lines too, so they still check something), `testReconnectingKeepsSections`, `testMenuModelSectionsInOrder`, `testUpdateStatusLines` and `testWaitingListsFiveNewestFirst`, plus a new `testRelativeTimeLabels`; and `LastInstallTextTests.swift`. Then change `MenuModel.swift` and `LastInstallText.swift`.
- [x] 1.2 In `MenuModelTests.swift`, add `testCheckNowShowsItsProgress`, `testCheckNowBadge`, `testRepeatCheckIsIgnored`, `testFailedCheckRequestSaysWhy`, `testCheckFailureClears`, `testFailedCheckShowsUnderAKnownUpdate` and `testCheckAnnouncements`; change `testUpdateStatusLines` ("Install Update" too), `testMenuModelSectionsInOrder`, `testInstallingDisablesUpdateActions` and `testInstallRefusalReasons` to D2's order. Then change `MenuModel.swift` and `State.swift` (D2, D5, D6, D8).
- [x] 1.3 In `MenuModelTests.swift`, add `testEntryIdsAreUniqueAndStable`, then give `MenuEntry` its `id` in `MenuModel.swift` (D7's table).
- [x] 1.4 In a new `MenuEditsTests.swift`, add `testMenuEditsApplyInOrder`, `testMenuEditsKeepSharedItems` and `testCheckNowIsNeverMoved` (for every pair from a set of states that show the Updates section, the edits turn the old ids into the new ones and never touch `check`). Then write `MenuEdits.swift` (D7).
- [x] 1.5 `swift test --package-path macos/notifier` passes.

## 2. The App (Review Tier T2)

- [x] 2.1 Add `macos/notifier/Sources/agent-office-notifier/CheckNowView.swift` (D1, D7, D8, D9): drawing, highlight, keyboard, press, disabled look, accessibility. Test: 2.4.
- [x] 2.2 In `MenuController.swift`, edit the menu in place, keep the one Check Now item, call `accepts`, `menuClosed` and the announcements, open the menu with `RunLoop.main.perform`, and drop the orange title (D2, D5, D7, D8). Test: `swift test --package-path macos/notifier` and 2.4.
- [x] 2.3 `swift build --package-path macos/notifier` gives no warnings from these files.
- [ ] 2.4 Run the built `menu` verb against a debug service with the test feeds and the fake release. Both run with a scratch `HOME` and `AGENT_OFFICE_HOME`, `AGENT_OFFICE_TEST_HOOKS=1` and the fake `codesign` and `launchctl`, since an install goes into `HOME`'s `Applications`; confirm the installed app is unchanged before and after the Install row. Record each row in `design.md` (Validation Record):
  - Check Now by click, Return, Space and accessibility press: the menu stays open and the result shows in place.
  - An update found, up to date, a failed check, a failed check with an update known, and the service stopped mid-check.
  - "Install <version>" chosen by pointer and by keyboard in the same opening it appeared in: one install request.
  - A repeat press while checking: one check request. Check Now greyed while installing.
  - The highlight held after a click, gone when the pointer leaves; click, Escape, reopen: nothing highlighted.
  - A submenu left open across a change.
  - Accessibility: one element with the title, label, enabled state and press action, each written down. An observer sees "Checking for updates" and the outcome once each, and nothing for a check the service runs itself or one that ends after the menu closed.
  - Light and dark beside a standard item, with Unattended Reopen on and off.
  - Opened by `local.agent-office.menu.show`: the result still draws. The installed menu hears this too and opens, so do it once.
  - Asked to open again while open, then closed with Escape: it stays closed.
  - The service gone and back with the menu open: Check Now comes back unlit.
  - Updates opened by pointer and by keyboard after a mode change.

## 3. Docs (Review Tier T0)

- [ ] 3.1 Put D4's text in `DESIGN.md`. Test: `pnpm --dir web design:lint` and `pnpm --dir web test`.
- [ ] 3.2 Update `docs/guide.md` (The Menu Bar, Unattended Reopen), `docs/operations.md` (Upgrade), `docs/architecture/flows.md`, `docs/architecture/security.md`, `docs/architecture/README.md` (Known Gaps, the untested AppKit glue now includes `CheckNowView.swift`) and `docs/architecture/bindings/platform/macos.md`; add the `docs/roadmap.md` row. Test: `sh scripts/docs/check-links.sh`.

## 4. Acceptance

- [ ] 4.1 Run and record in `design.md`:
  - `cargo test`
  - `swift test --package-path macos/notifier`
  - `pnpm --dir web typecheck`
  - `pnpm --dir web test`
  - `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e`
  - `pnpm --dir web design:lint`
  - `sh scripts/release/test.sh`, `sh scripts/release/notices.sh --check`
  - `sh scripts/docs/test.sh`, `sh scripts/docs/check-links.sh`
  - `openspec validate keep-menu-open-on-check --strict`

After the merge, the hands-on check runs on the installed release: 2.4's click, keyboard and result rows on the real menu, the menu opened by opening Agent Office, and Check Now with VoiceOver on, which says its name and its badge once each.
