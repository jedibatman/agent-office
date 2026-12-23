Whole branch: review tier T2 (public types in `AgentOfficeKit` change; the menu's request handling changes).

## 1. The Model (Review Tier T2)

- [ ] 1.1 In a scratch app outside the repo, settle D8's one accessibility element and the title indent when no item is checked, on this macOS; record both in `design.md` (D8, D9).
- [ ] 1.2 In `macos/notifier/Tests/AgentOfficeKitTests/MenuEditsTests.swift`, add `testMenuEditsKeepSharedItems`, `testMenuEditsApplyInOrder` and `testCheckNowIsNeverMoved` (every pair of menus built from a set of states, applied to the old ids, gives the new ids without touching `check`). Then write `macos/notifier/Sources/AgentOfficeKit/MenuEdits.swift` (D7).
- [ ] 1.3 In `MenuModelTests.swift`, add `testEntryIdsAreUniqueAndStable`, `testCheckNowShowsItsProgress`, `testCheckNowBadge`, `testRepeatCheckIsIgnored`, `testFailedCheckRequestSaysWhy`, `testCheckFailureClears`, `testFailedCheckShowsUnderAKnownUpdate` and `testCheckAnnouncements`; change `testUpdateStatusLines`, `testMenuModelSectionsInOrder`, `testInstallingDisablesUpdateActions` and `testInstallRefusalReasons` to D2's order. Then change `MenuModel.swift` and `State.swift` (D2, D5, D6, D8).
- [ ] 1.4 Change the label wording in `testPendingConfirmThenDeclined`, `testReconnectingKeepsSections`, `testMenuModelSectionsInOrder` and `LastInstallTextTests.swift`, add `testRelativeTimeLabels`, then change `MenuModel.swift` and `LastInstallText.swift` (D3).
- [ ] 1.5 `swift test --package-path macos/notifier` passes.

## 2. The App (Review Tier T2)

- [ ] 2.1 Add `macos/notifier/Sources/agent-office-notifier/CheckNowView.swift` (D1, D7, D8, D9): drawing, highlight, keyboard, press, disabled look, accessibility. Test: 2.4.
- [ ] 2.2 In `MenuController.swift`, edit the menu in place, keep the one Check Now item, call `accepts`, `menuClosed` and the announcements, open the menu with `RunLoop.main.perform`, and drop the orange title (D2, D5, D7, D8). Test: `swift test --package-path macos/notifier` and 2.4.
- [ ] 2.3 `swift build --package-path macos/notifier` gives no warnings from these files.
- [ ] 2.4 Run the built `menu` verb against a debug service on a scratch home with the test feeds, and record each row in `design.md` (Validation Record): check by click, Return, Space and accessibility press, each leaving the menu open with the result in place; an update found, up to date, a failed check, a failed check with an update known, and the service stopped mid-check; a repeat press sending one request; Check Now greyed while installing; the highlight held after a click and gone when the pointer leaves; a submenu left open across a redraw; the menu opened by `menu.show` drawing its result; light and dark beside a standard item.

## 3. Docs (Review Tier T0)

- [ ] 3.1 Put D4's text in `DESIGN.md`. Test: `pnpm --dir web design:lint` and `pnpm --dir web test`.
- [ ] 3.2 Update `docs/guide.md` (The Menu Bar, Unattended Reopen), `docs/operations.md` (Upgrade), `docs/architecture/flows.md`, `docs/architecture/README.md` (Known Gaps, the untested AppKit glue now includes `CheckNowView.swift`) and `docs/architecture/bindings/platform/macos.md`; add the `docs/roadmap.md` row. Test: `sh scripts/docs/check-links.sh`.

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

After the merge, the hands-on check runs on the installed release: 2.4's click, keyboard and result rows on the real menu, and Check Now with VoiceOver on.
