## Context

The menu is an `NSMenu` built from a pure model (`MenuModel` in `AgentOfficeKit`) by `MenuController`. `POST /api/updates/check` answers with the whole updates view once the check ends; a check that couldn't reach the releases is in `last_error`, not an error reply. The request may take up to 70 s.

**What a trial showed** (macOS 27.2.1, a stand-alone app, 12/23/2026):

| Question | Finding |
|---|---|
| Does an item with its own view keep the menu open? | Yes, on a click, Return and Space |
| Is a result drawn while the menu is open? | Yes, unless the menu was opened from inside a `DispatchQueue.main` block or a main-actor task: then nothing queued on the main actor runs until it closes. `openMenu()` does this today |
| Does it look like a standard item? | Close to identical in light and dark. After a click the highlight dropped until the pointer moved, which D7 fixes |
| What does accessibility see? | With a plain `NSMenuItem`, two elements: the item, with no action, and the view inside it. With a subclass that answers for itself, one item with its label and a press that leaves the menu open (D8) |
| Do titles always start at the same place? | No. They sit 14 points further right while any item in the menu is checked. An `NSMenu` that is never shown reports its size, which gives that width and the row height (D9) |
| Does closing and reopening the menu work instead? | It does, with a flash of about 60 ms, and it loses the keyboard's place |

Not tried: macOS 13 to 26, a disabled look, and VoiceOver itself.

## Goals / Non-Goals

**Goals:** choosing Check Now keeps the menu open and shows checking, then an update to install, up to date, or why it failed. It works the same by pointer, keyboard and VoiceOver.

**Non-Goals:** keeping the menu open for any other item (see Follow-Ups); any change to how the service checks or installs; the browser UI.

## Global Constraints

- macOS 13 is the deployment target. No new dependency.
- Logic, wording, order, item identity and spoken text live in `AgentOfficeKit` with tests. `MenuController` and `CheckNowView` only draw, pass events on and post announcements.
- Titles stay plain text, never parsed; versions go through `cleanLine`, a check's error detail through `cleanTitle` cut to 80.
- Log lines stay event names and codes only.
- Check request limit: 70 s, unchanged.

## Decisions

### D1 Agent Office Draws Check Now (Owner, 12/23/2026)

Check Now is an `NSMenuItem` with its own `view`, `CheckNowView`. Passed over: closing and reopening the menu, which flashes and loses the keyboard's place; and a notification with the result, which leaves the menu closed.

### D2 One Line Under Check Now That Becomes Install (Owner, 12/23/2026)

The Updates section reads, in order: the heading, Check Now, the **outcome line**, an optional **note line**, Last Install, the "finish updating" line, the two submenus.

| Outcome Line, First That Applies | Kind |
|---|---|
| "Installing <to>…" | Text |
| "Install <version>", when an update is available ("Install Update" when its version cleans to nothing) | Item: `installNow` |
| Why the last check failed | Text |
| "Up To Date" | Text |

The note line shows only under an "Install <version>" item: why the last install was refused, else why the last check failed.

Passed over: today's two lines moved below Check Now, and the state in the section heading. The orange colour goes, with `MenuEntry.isCaution`: an update is now the one black line among grey ones.

### D3 Title Case for Every Short Label (Owner, 12/23/2026)

"Up To Date", "Last Install: None Yet", "Last Install, 2h Ago:" ("Just Now"), "Checked 4m Ago", "Nothing Waiting", "Confirm on Your Mac…", "Running · Reconnecting…", and a page's age under a minute, "Now". Lines that explain what happened or what to do stay sentences: refusals, "Couldn't check: …", the Last Install outcome, "Run agent-office service install to finish updating". `RelativeTime.age` gives "Now" and otherwise stays ("4m"); `RelativeTime.ago` gives "Just Now" and "4m Ago". Only these labels use them.

### D4 The Design Rule for Drawn Items (Owner, 12/23/2026)

The owner approved the wording after two independent reviews, and that a further drawn item needs the owner's yes and a reason. The owner approved the Voice paragraph, and "Now" in D3, with the plan the same day. Two phrases follow D2 and D3: the sentence about the one coloured line goes, and the badge reads "Checked …". The Menu Bar section's second paragraph in `DESIGN.md` becomes:

> The menu follows macOS, not Blueprint: it has the system's font, colours, highlight, and light and dark look, and no Blueprint tokens apply. Every item but Check Now is a standard one, which macOS draws and makes work with the keyboard and VoiceOver. Agent Office gives these only plain text: section headers, items with check marks, a page's age as a trailing badge, and a second line under the last install. Before macOS 14, ages are appended to the title and headers are plain greyed items; before 14.4, the second line is appended too. Agent-written page titles are cleaned to one plain line before they become item titles. The Quit confirm and error alerts are macOS alerts too.
>
> Agent Office draws Check Now itself, because choosing a standard item closes the menu, and Check Now keeps it open to show the result in place. It shows its "Checked …" time where a badge would sit, on every macOS version. A drawn item must pass for a standard one: the same font, colours, spacing and highlight, in light and dark; greyed when disabled; reached with the arrow keys and chosen with Return or Space; and read and pressed by VoiceOver as one item. Draw another only with the owner's yes, and only when a standard item can't do the job, never for looks; name it here with its reason.

The first paragraph of Voice & Content Strategy becomes:

> Short, plain words, the way a colleague would say them. Title Case for headings, buttons and, in the menu bar menu, every short label of its own: items, states, badges and status lines. Sentence case for everything else, including a menu line that explains what happened or what to do. A page's title stays as its agent wrote it. In Title Case, write "Up To Date".

### D5 What a Check Remembers

`MenuState` gains two things:

- **`pendingCheck`:** true from the request until its reply or failure. Another Check Now meanwhile does nothing (`accepts(_:)`), so a second press can't start a second check. Check Now isn't greyed while checking, since a greyed item loses the highlight and the keyboard's place.
- **`checkFailure`:** why the last request got no usable answer, with the `last_check_ms` known when the request began. If that has changed by the time the request fails, a newer check has ended meanwhile, and nothing is recorded.

| Request Ended With | Reason After "Couldn't check: " |
|---|---|
| `noHome`, `noService`, `unreachable`, `streamClosed` | Agent Office didn't answer |
| `timedOut` | it took too long |
| `unauthorized` | reconnecting to Agent Office |
| `refused`, `badReply`, or a reply that isn't an updates view (`bad_reply`) | the log code, in brackets: "it stopped (refused)" |

It clears on the next Check Now or Install, on a view with a different `last_check_ms`, when the menu closes (it has been seen), and when the service is Restarting, Starting or Not Running, where the header already explains it. In those states a failure isn't recorded either. One that arrives after the menu closed waits for the next opening.

Where both exist, `checkFailure` is shown before `last_error`, as the newer.

### D6 Check Now's Badge

The first that applies: "Checking…" while a check is out and nothing is installing; "Check Failed" when there is a `checkFailure` or a `last_error`; "Checked <ago>"; nothing before the first check. While installing, Check Now is greyed and a press does nothing.

### D7 The Menu Is Edited in Place

Today any change replaces every item, which would drop the highlight, an open submenu and the drawn view. Each `MenuEntry` gets an `id`, unique in its menu and stable while it means the same thing:

| Where | Ids |
|---|---|
| Top | `header`, `start` |
| Waiting on You | `waiting`, `page:<page-id>`, `waiting.none`, `waiting.open`, `pages.open` |
| Updates | `updates`, `check`, `outcome`, `note`, `last-install`, `plist`, `mode`, `channel` |
| Submenus | `mode.off`, `mode.notify`, `mode.auto`, `channel.stable`, `channel.prerelease` |
| End | `unattended`, `quit` |
| Separators | `before:<id of the entry after it>`; for the Waiting and Updates sections that is their heading |

`menuEdits` compares the old ids with the new and gives the removals and insertions; items that stay are updated where they are, submenus the same way. Check Now keeps one item and one view for the life of the app.

**Highlight.** The view paints itself highlighted while its item is highlighted. AppKit drops that after a click, so the view holds it until the pointer leaves, another item is highlighted, Check Now is greyed or taken out, or the menu closes. It takes the keyboard only while highlighted; if it took it always, the menu would open with Check Now already picked.

**Opening.** `openMenu()` uses `RunLoop.main.perform`, so the main actor keeps running while the menu is open. A request to open the menu while it is open or about to be, or while an alert is up, is dropped; held back, it would open the menu again after the owner closed it.

**Size.** The view's least width fits its longest usual badge ("Checked Just Now"), so the menu doesn't change width as the badge changes.

### D8 VoiceOver Sees One Item

Accessibility sees one element for Check Now: a menu item with the title and badge as its title, its enabled state, and a press action that checks. `CheckNowItem`, an `NSMenuItem` subclass, answers the title, the enabled state and `accessibilityPerformPress` itself, and the view and everything in it, text field cells included, stays out of the accessibility tree.

A check started from the menu is spoken while the menu is open, since the lines that change aren't where VoiceOver is: "Checking for updates", then the outcome once ("0.2.0 is available", "Up to date", "Couldn't check: …", "Installing 0.2.0"). A check the service runs by itself says nothing. `MenuModel.checkAnnouncement` gives the text, the first that applies of: checking (while nothing is installing), installing, the last check's failure, the version available, up to date. A failure comes before a known version, so a failed check is never spoken as a success. It gives nothing while Restarting, Starting or Not Running. The controller posts it on the application, as Apple's header asks.

### D9 Sizes on Older macOS

The row height and the width of the check mark column are measured from standard menus that are never shown, so they follow the running macOS. The title starts at 16 points, plus that column while any item in the menu is checked (only Unattended Reopen can be). The badge is macOS's label size (10 points), medium, with 8 points each side. The highlight's inset is 5 points; its corner radius is 8 on macOS 26 and later and 4 before. Only macOS 27 can be checked by hand here, so on an older one the title may be off, by up to the check mark column. The behaviour doesn't depend on it.

## Interfaces

**Group 1 (`AgentOfficeKit`) produces:**

```swift
// MenuModel.swift
public struct MenuEntry { public var id: String  /* isCaution removed */ }
extension MenuModel {
    /// What VoiceOver says about a check started from the menu, for the state
    /// now; nil when there is nothing true to say (D8).
    public static func checkAnnouncement(_ state: MenuState) -> String?
    public static let checkNowTitle: String
    /// The badges Check Now is made wide enough for.
    public static let checkBadgeSamples: [String]
}

// State.swift
extension MenuState {
    public private(set) var pendingCheck: Bool
    public private(set) var checkFailure: CheckFailure?
    /// False for a check while one is out or an install is under way.
    public func accepts(_ write: OwnerWrite) -> Bool
    /// The menu closed: a failure it showed has been seen.
    public mutating func menuClosed()
}
public struct CheckFailure: Equatable, Sendable { public let reason: String }

// MenuEdits.swift
public enum MenuEdit: Equatable, Sendable { case remove(at: Int), insert(at: Int) }
/// Turns `old` into `new`, applied in order: removals first, highest index
/// first; then insertions, lowest first, where `at` is also the entry's index
/// in `new`. An id whose order against every other shared id is unchanged is
/// never touched.
public func menuEdits(from old: [String], to new: [String]) -> [MenuEdit]
```

**Group 2 (the app) consumes** all of the above, and produces `CheckNowItem` with its `CheckNowView` (`update(badge:enabled:hasStateColumn:)`, `menuHighlighted(_:other:)`, `menuClosed()`).

## Risks / Trade-offs

- **The drawn item can drift from macOS's look** in a later release. `DESIGN.md` names it as the one place to check.
- **An update stands out less** without the orange line (owner's choice, D2). The update notification still comes.
- **"Install <version>" installs whatever is newest when the request arrives,** as Install Now does today.
- **A long failure line can widen the open menu.** It is cut to 80 characters, as today.
- **Pressing the lamp, dragging to Check Now and letting go closes the menu.** macOS ends that gesture whatever the item is (tried on macOS 27.2.1 with items that have a view, with and without an action). The check still runs, and the result shows at the next opening.

## Follow-Ups (Named, Not Changed Here)

Other items close the menu when you might want to see what they did: **Install <version>** (its refusal shows only at the next opening), **Unattended Reopen**, the **Updates** and **Channel** choices, and **Start Service**. Each would need the owner's yes under D4.

## Review Record

| Round | Reviewer | Material Findings | Outcome |
|---|---|---|---|
| Plan 1 | Fresh reviewer over the whole change, the code and Apple's headers | 4: a failed check could be spoken as a success; the held highlight could outlive the menu; nothing checked choosing Install, the announcements or the built item's accessibility; the Voice rule missed the "now" badge and page titles | All taken in, with its 10 minor findings (D3, D4, D5, D7, D8; tasks 1.1 to 1.4, 2.4 and 3.2) |
| Plan 2 | The same reviewer over the fixes | 1: the new Install row could have replaced the real installed app | Taken in with its 5 minor findings (D4, D9; tasks 1.2 to 1.4 and 2.4). Closed with "No further material findings" |
| Branch (T2) | Four fresh reviewers in parallel over the whole branch | 1, raised by three of them: a request to open the menu that came while it was open waited, then opened it again after the owner closed it | Fixed with their minor findings: the highlight left on when Check Now is taken out, a submenu's own action wiped by a second update, a missing test for a check that outlives the menu, one constant for the title, and wording |
| Confirmation | A fifth reviewer over the fixes | None; 3 minor | Taken in: no menu under an alert, and wording. "No further material findings" |
| Final | A sixth reviewer over the last fixes, the archive and the merge | None; 3 minor | Two taken in (this record, the roadmap row). Three Rust comments that still say "Install Now" are left for a change that touches the service. "No further material findings" |

## Validation Record

**Full gate, 12/23/2026.**

| Check | Result |
|---|---|
| `cargo test` | 956 passed |
| `swift test --package-path macos/notifier` | 72 passed, no warnings from the build |
| `pnpm --dir web typecheck`, `test`, `build`, `design:lint` | Passed: 465 unit tests, 0 lint errors |
| `pnpm --dir web e2e` | 393 of 394 passed. `comment_across_chart_leaves_chart_unhighlighted` compares two screenshots byte for byte and failed; repeated ten times, it failed once. The branch changes nothing under `web/` or `crates/`, so the fault isn't this change's |
| Release and docs scripts, `check-links.sh`, `openspec validate --strict` | Passed |

**Again after merging `main` (`add-comments-everywhere`), 12/23/2026.** Everything passed: 984 Rust, 72 Swift, 500 UI unit and 493 browser tests, with the same typecheck, build, lint, release, docs and spec checks. The screenshot test above passed this time.

**The built menu, macOS 27.2.1 (2.4).** A debug service, a test feed and the fake release, with a scratch `HOME`. The installed app's binary had the same time and size before and after. Clicks and keys were posted as real events.

| Row | Seen |
|---|---|
| Click, Return, Space, accessibility press | The menu stayed open each time, with "Checking…" and then the result in place |
| Found, up to date, failed, failed with an update known | "Install 0.1.1-pre.2"; "Up To Date"; "Couldn't check: …" under Check Failed; the same as a second line under Install |
| Service killed mid-check | The menu went to Not Running while open. Restarted with the menu still open, Check Now came back unlit |
| Install by pointer, and by keyboard, in the same opening | One download each; then "Installing 0.1.1-pre.2…", with Check Now and both submenus greyed |
| A second Return or press mid-check | One check request |
| Highlight | Held after a click; gone when the pointer left; nothing lit after click, Escape, reopen |
| Channel's submenu open across a check | Stayed open while the outcome line went from Install to Up To Date |
| Updates after a mode change | Opened by pointer and by keyboard, with the new mode checked |
| Accessibility | One `AXMenuItem`, no children. Title "Check Now, Checked Just Now", no label of its own, enabled, one `AXPress` action |
| Announcements | "Checking for updates" and the outcome, once each. Nothing for the service's own checks, or for a check that ended after the menu closed |
| Look, beside a standard item with the same title and badge | At first the title sat 2 points left and the badge's text was a point too large; fixed. Then the same to within half a point, in light and dark, lit, greyed, and with a check mark column. macOS doesn't grey a badge, so Check Now's isn't greyed either |
| Menu opened by opening the app | It opened, and a check's result drew in place |
| `service start` finishing while the menu is open, then Escape | It stayed closed |
| Press the lamp, drag to Check Now, let go | The check ran and the menu closed (Risks) |

Not tried: `local.agent-office.menu.show` itself, which the installed menu would have answered too (it calls the same `openMenu()` as the two rows above); VoiceOver; macOS before 27.

**Hands-on check, 12/24/2026, on the installed 0.1.0-pre.1225 (macOS 27.2.1).** Click, Return, Space, and the menu opened by opening Agent Office: the menu stayed open each time, with "Checking…" and then the result in place, "Up To Date" and later "Install 0.1.0-pre.1240". VoiceOver reads "Check Now, Checked Just Now" once and "Up To Date, dimmed" on the next line. It doesn't speak the two announcements, although the app posts each once; that is left as a [Known Gap](../../../../docs/architecture/README.md#known-gaps).
