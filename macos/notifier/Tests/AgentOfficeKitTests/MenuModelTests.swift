// The menu model (status-menu): the service state machine, the entries built
// from the service's reads, the icon, the actions and their argv or writes,
// the relaunch rule, and the routing of notification clicks and no-argument
// launches. Everything here is pure; the AppKit glue is checked by hand.
@testable import AgentOfficeKit
import Foundation
import XCTest

/// A clock the tests move by hand.
final class TestClock: @unchecked Sendable {
    private let lock = NSLock()
    private var current: Date

    init(_ start: Date) { current = start }

    var now: Date {
        lock.lock()
        defer { lock.unlock() }
        return current
    }

    func advance(_ seconds: TimeInterval) {
        lock.lock()
        current = current.addingTimeInterval(seconds)
        lock.unlock()
    }
}

/// Builders for the service's JSON, shaped as the Rust types serialise it.
enum Fixture {
    static let now = Date(timeIntervalSince1970: 1_800_000_000)

    /// Milliseconds since the epoch, `seconds` before `now`.
    static func ms(ago seconds: TimeInterval) -> Int64 {
        Int64((now.timeIntervalSince1970 - seconds) * 1000)
    }

    static func json(_ object: Any) -> Data {
        try! JSONSerialization.data(withJSONObject: object, options: [.sortedKeys])
    }

    /// `GET /api/pages`: the snapshot's `{boot, seq, pages}` flattened with
    /// `waiting` and `sessions`. `pages` are (id, title, seconds ago);
    /// `waiting` names the waiting ids (all of them by default).
    static func pages(_ pages: [(String, String, TimeInterval)], waiting: [String]? = nil) -> Data {
        json([
            "boot": "01JF0000000000000000000000",
            "seq": 7,
            "pages": pages.map { id, title, ago in
                [
                    "id": id, "page_type": "options", "title": title, "session": "s-1", "version": 1,
                    "revision": 1, "closed": false, "created_ms": ms(ago: ago + 60), "updated_ms": ms(ago: ago),
                    "pinned_ms": NSNull(), "held": 0, "claimed": 0,
                ] as [String: Any]
            },
            "waiting": waiting ?? pages.map { $0.0 },
            "sessions": [String: Any](),
        ] as [String: Any])
    }

    /// `GET /api/settings`; an older service's when `askOnPages` is nil.
    static func settings(unattended on: Bool, askOnPages: Bool? = false) -> Data {
        var settings: [String: Any] = ["unattended": ["on": on, "on_ms": on ? ms(ago: 3600) as Any : NSNull()]]
        if let askOnPages { settings["ask_on_pages"] = ["on": askOnPages] }
        return json(settings)
    }

    /// `GET /api/updates` (`UpdatesView`), with each field overridable.
    static func updates(
        version: String = "0.1.0",
        mode: String = "notify",
        channel: String = "stable",
        lastCheckAgo: TimeInterval? = 240,
        lastError: (String, String)? = nil,
        latest: String? = nil,
        available: Bool = false,
        installing: String? = nil,
        lastInstall: [String: Any]? = nil,
        plistOutdated: Bool = false
    ) -> Data {
        json([
            "version": version,
            "dev": false,
            "mode": mode,
            "channel": channel,
            "channel_picked": false,
            "last_check_ms": lastCheckAgo.map { ms(ago: $0) as Any } ?? NSNull(),
            "last_error": lastError.map { ["code": $0.0, "detail": $0.1] as Any } ?? NSNull(),
            "latest": latest.map { ["version": $0, "url": "https://example.invalid/r/\($0)"] as Any } ?? NSNull(),
            "available": available,
            "installing": installing.map { ["to": $0, "started_ms": ms(ago: 5)] as Any } ?? NSNull(),
            "last_install": lastInstall as Any? ?? NSNull(),
            "plist_outdated": plistOutdated,
        ] as [String: Any])
    }

    /// A state that has read all three.
    static func state(
        service: ServiceState = .running,
        pages: Data = Fixture.pages([("p-1", "Pick a name", 60)]),
        unattended: Bool = false,
        askOnPages: Bool? = false,
        updates: Data = Fixture.updates()
    ) -> MenuState {
        var state = MenuState(service: service, bundleVersion: "0.0.9")
        let settings = settings(unattended: unattended, askOnPages: askOnPages)
        let read = state.absorb(Snapshot(pages: pages, settings: settings, updates: updates))
        XCTAssertTrue(read)
        return state
    }
}

extension Array where Element == MenuEntry {
    /// The titles of every entry but separators.
    var titles: [String] { filter { $0.role != .separator }.map(\.title) }

    func entry(_ title: String, file: StaticString = #filePath, line: UInt = #line) -> MenuEntry? {
        let found = first { $0.title == title }
        XCTAssertNotNil(found, "no entry \(title) in \(titles)", file: file, line: line)
        return found
    }

    /// The Updates section: from its heading to the next separator.
    var updatesSection: [MenuEntry] {
        guard let start = firstIndex(where: { $0.role == .heading && $0.title == "Updates" }) else { return [] }
        let rest = self[start...]
        let end = rest.firstIndex(where: { $0.role == .separator }) ?? endIndex
        return Array(self[start..<end])
    }

    /// The line under Check Now.
    var outcome: MenuEntry? { first { $0.id == "outcome" } }
    /// The line under "Install <version>".
    var note: MenuEntry? { first { $0.id == "note" } }
    var checkNow: MenuEntry? { first { $0.id == "check" } }
}

final class MenuModelTests: XCTestCase {
    let now = Fixture.now

    // MARK: - Sections

    func testMenuModelSectionsInOrder() {
        let entries = MenuModel.build(Fixture.state(), now: now)
        XCTAssertEqual(entries.titles, [
            "Agent Office 0.1.0 · Running",
            "Waiting on You (1)",
            "Pick a name",
            "Open Waiting on You…",
            "Open All Pages…",
            "Updates",
            "Check Now",
            "Up To Date",
            "Last Install: None Yet",
            "Updates",
            "Channel",
            "Keep Questions on Pages",
            "Unattended Reopen",
            "Quit Agent Office",
        ])
        XCTAssertEqual(entries.first?.role, .heading)
        XCTAssertFalse(entries[0].isEnabled)
        XCTAssertEqual(entries.first { $0.title == "Waiting on You (1)" }?.role, .heading)
        XCTAssertEqual(entries.first { $0.title == "Updates" }?.role, .heading)
        let questions = entries.entry("Keep Questions on Pages")
        XCTAssertEqual(questions?.isChecked, false)
        XCTAssertEqual(questions?.isEnabled, true)
        XCTAssertEqual(questions?.action, .setAskOnPages(true))
        let unattended = entries.entry("Unattended Reopen")
        XCTAssertEqual(unattended?.isChecked, false)
        XCTAssertEqual(unattended?.isEnabled, true)
        XCTAssertEqual(unattended?.action, .setUnattended(true))
        // Sections are set apart, the two settings sharing one; nothing starts or ends with a separator.
        XCTAssertEqual(entries.filter { $0.role == .separator }.count, 4)
        XCTAssertNotEqual(entries.first?.role, .separator)
        XCTAssertNotEqual(entries.last?.role, .separator)

        // The version falls back to the bundle's before any update read.
        var unread = MenuState(service: .running, bundleVersion: "0.0.9")
        XCTAssertEqual(MenuModel.build(unread, now: now).first?.title, "Agent Office 0.0.9 · Running")
        unread.bundleVersion = nil
        XCTAssertEqual(MenuModel.build(unread, now: now).first?.title, "Agent Office · Running")
        // A section with nothing read yet is left out.
        XCTAssertEqual(MenuModel.build(unread, now: now).titles, ["Agent Office · Running", "Quit Agent Office"])

        // With nothing waiting: "Nothing Waiting" and Open All Pages… only.
        let idle = MenuModel.build(Fixture.state(pages: Fixture.pages([])), now: now)
        XCTAssertEqual(Array(idle.titles[1...3]), ["Waiting on You (0)", "Nothing Waiting", "Open All Pages…"])
        XCTAssertEqual(idle.entry("Nothing Waiting")?.role, .text)
        XCTAssertFalse(idle.titles.contains("Open Waiting on You…"))
    }

    /// An older service's settings hold only `unattended`.
    func testMenuLeavesOutQuestionsWithoutTheSetting() {
        var state = Fixture.state(askOnPages: nil)
        XCTAssertNil(state.askOnPages)
        let titles = MenuModel.build(state, now: now).titles
        XCTAssertTrue(titles.contains("Unattended Reopen"))
        XCTAssertFalse(titles.contains("Keep Questions on Pages"))

        // A service that names it brings the item in, and an older one after it takes the item out again.
        func read(_ askOnPages: Bool?) -> [String] {
            state.absorb(Snapshot(
                pages: Fixture.pages([]), settings: Fixture.settings(unattended: false, askOnPages: askOnPages),
                updates: Fixture.updates()))
            return MenuModel.build(state, now: now).titles
        }
        XCTAssertTrue(read(true).contains("Keep Questions on Pages"))
        let older = read(nil)
        XCTAssertFalse(older.contains("Keep Questions on Pages"))
        XCTAssertTrue(older.contains("Unattended Reopen"))
    }

    func testRelativeTimeLabels() {
        // Labels, so in Title Case (keep-menu-open-on-check D3).
        XCTAssertEqual(RelativeTime.age(ms: Fixture.ms(ago: 59), now: now), "Now")
        XCTAssertEqual(RelativeTime.age(ms: Fixture.ms(ago: -30), now: now), "Now")
        XCTAssertEqual(RelativeTime.age(ms: Fixture.ms(ago: 60), now: now), "1m")
        XCTAssertEqual(RelativeTime.ago(ms: Fixture.ms(ago: 240), now: now), "4m Ago")
        XCTAssertEqual(RelativeTime.ago(ms: Fixture.ms(ago: 10), now: now), "Just Now")
    }

    func testWaitingListsFiveNewestFirst() {
        // Typed here: GitHub's older Swift reads this arithmetic inside the tuples as Int.
        let twoDays: TimeInterval = 2 * 86_400 + 5
        let threeHours: TimeInterval = 3 * 3600 + 30
        let pages = Fixture.pages([
            ("a", "Seven minutes", 420), ("b", "One minute", 60), ("c", "Two days", twoDays),
            ("d", "Three hours", threeHours), ("e", "Thirty seconds", 30), ("f", "Ten minutes", 600),
            ("g", "Five minutes", 300), ("h", "Not waiting", 1),
        ], waiting: ["a", "b", "c", "d", "e", "f", "g"])
        let state = Fixture.state(pages: pages)
        XCTAssertEqual(state.waiting?.count, 7)
        let entries = MenuModel.build(state, now: now)
        XCTAssertEqual(Array(entries.titles[1...8]), [
            "Waiting on You (7)",
            "Thirty seconds", "One minute", "Five minutes", "Seven minutes", "Ten minutes",
            "Open Waiting on You…", "Open All Pages…",
        ])
        let listed = entries.filter { if case .openPage = $0.action { return true } else { return false } }
        XCTAssertEqual(listed.map(\.detail), ["Now", "1m", "5m", "7m", "10m"])
        XCTAssertEqual(listed.map(\.action), ["e", "b", "g", "a", "f"].map { MenuAction.openPage($0) })

        // Ages: minutes, hours, days, rounded down.
        XCTAssertEqual(RelativeTime.age(ms: Fixture.ms(ago: threeHours), now: now), "3h")
        XCTAssertEqual(RelativeTime.age(ms: Fixture.ms(ago: twoDays), now: now), "2d")

        // Pages with the same `updated_ms` are listed by id.
        let tied = Fixture.state(pages: Fixture.pages([("tie-b", "Tie B", 120), ("tie-a", "Tie A", 120), ("old", "Old", 900)]))
        XCTAssertEqual(
            MenuModel.build(tied, now: now).compactMap { if case .openPage(let id) = $0.action { id } else { nil } },
            ["tie-a", "tie-b", "old"]
        )

        // A title that cleans to nothing shows the page id.
        let blank = Fixture.state(pages: Fixture.pages([("blank-1", "\u{202E}\n\u{0007}", 60)]))
        XCTAssertEqual(MenuModel.build(blank, now: now).entry("blank-1")?.action, .openPage("blank-1"))

        // Titles are cleaned, never shown raw.
        let raw = Fixture.state(pages: Fixture.pages([("x", "Line one\nline\u{202E}two", 60)]))
        XCTAssertNotNil(MenuModel.build(raw, now: now).entry("Line one linetwo"))

        // A waiting id that isn't a page id is left out.
        let odd = Fixture.state(pages: Fixture.pages([("x", "Fine", 60), ("Bad Id", "Odd", 60)]))
        XCTAssertEqual(odd.waiting?.map(\.id), ["x"])
    }

    func testOpenActionsRunTheCli() {
        XCTAssertEqual(MenuAction.openPage("p-1").command, CliCommand(arguments: ["open", "--", "p-1"], limit: 30))
        // A page id is agent-written and may start with "-": after "--" it is
        // one argv item the CLI reads as the page id, never as a flag.
        XCTAssertEqual(MenuAction.openPage("-x").command?.arguments, ["open", "--", "-x"])
        XCTAssertEqual(MenuAction.openPage("--waiting").command?.arguments, ["open", "--", "--waiting"])
        XCTAssertEqual(MenuAction.openWaiting.command, CliCommand(arguments: ["open", "--waiting"], limit: 30))
        XCTAssertEqual(MenuAction.openAll.command, CliCommand(arguments: ["open"], limit: 30))
        // A page title with spaces or quotes never reaches the argv; the id
        // is one item of its own, run without a shell.
        for action in [MenuAction.openPage("p-1"), .openWaiting, .openAll] {
            XCTAssertNil(action.write)
            XCTAssertFalse(action.command!.arguments.contains { $0.contains(" ") })
        }
        // The other commands the menu runs, with their limits (D9, D4).
        XCTAssertEqual(MenuAction.startService.command, CliCommand(arguments: ["service", "start"], limit: 30))
        XCTAssertEqual(CliCommand.serviceStart, CliCommand(arguments: ["service", "start"], limit: 30))
        XCTAssertEqual(CliCommand.serviceStop, CliCommand(arguments: ["service", "stop"], limit: 10))
        XCTAssertEqual(CliCommand.serviceStatus, CliCommand(arguments: ["service", "status"], limit: 10))
        // Quit asks first, so it runs nothing by itself.
        XCTAssertNil(MenuAction.quit.command)
        XCTAssertNil(MenuAction.quit.write)

        let entries = MenuModel.build(Fixture.state(), now: now)
        XCTAssertEqual(entries.entry("Pick a name")?.action, .openPage("p-1"))
        XCTAssertEqual(entries.entry("Open Waiting on You…")?.action, .openWaiting)
        XCTAssertEqual(entries.entry("Open All Pages…")?.action, .openAll)
    }

    // MARK: - Service state

    func testNotRunningShowsOnlyStartAndQuit() {
        let state = Fixture.state(
            service: .notRunning,
            updates: Fixture.updates(latest: "0.2.0", available: true)
        )
        let entries = MenuModel.build(state, now: now)
        XCTAssertEqual(entries.titles, ["Agent Office 0.1.0 · Not Running", "Start Service", "Quit Agent Office"])
        XCTAssertEqual(entries.entry("Start Service")?.action, .startService)
        let icon = IconModel(state)
        XCTAssertTrue(icon.appearsDisabled)
        XCTAssertEqual(icon.title, "")
        // Other states draw the icon normally.
        for service in [ServiceState.running, .reconnecting, .restarting, .starting] {
            XCTAssertFalse(IconModel(Fixture.state(service: service)).appearsDisabled)
        }
    }

    func testStreamDropDuringInstallReadsRestarting() {
        let clock = TestClock(now)
        var machine = ServiceStateMachine(clock: { clock.now })
        machine.streamOpened()
        XCTAssertEqual(machine.state, .running)
        XCTAssertFalse(machine.isPolling)

        machine.streamEnded(installing: true)
        XCTAssertTrue(machine.isPolling)
        XCTAssertEqual(machine.state, .restarting)
        XCTAssertEqual(machine.nextChange, now.addingTimeInterval(60))
        machine.statusReported(.notRunning)
        clock.advance(30)
        // Failed reopens while down don't restart the window.
        machine.streamEnded(installing: true)
        machine.statusReported(.notRunning)
        XCTAssertEqual(machine.state, .restarting)
        clock.advance(31)
        machine.statusReported(.notRunning)
        XCTAssertEqual(machine.state, .notRunning)
        XCTAssertNil(machine.nextChange)

        // The stream opening again ends it at once.
        machine.streamOpened()
        machine.streamEnded(installing: true)
        clock.advance(10)
        machine.streamOpened()
        XCTAssertEqual(machine.state, .running)

        // A drop with no install isn't Restarting.
        machine.streamEnded(installing: false)
        XCTAssertEqual(machine.state, .reconnecting)
    }

    func testStartingTimesOut() {
        let clock = TestClock(now)
        var machine = ServiceStateMachine(clock: { clock.now })
        machine.statusReported(.notRunning)
        XCTAssertEqual(machine.state, .notRunning)

        machine.startChosen()
        XCTAssertEqual(machine.state, .starting)
        XCTAssertEqual(machine.nextChange, now.addingTimeInterval(15))
        clock.advance(5)
        machine.statusReported(.notRunning)
        XCTAssertEqual(machine.state, .starting)
        clock.advance(11)
        machine.statusReported(.notRunning)
        XCTAssertEqual(machine.state, .notRunning)

        // A failed start ends Starting at once (status-menu, "Start Service
        // From the Menu"): the last report stands.
        machine.startChosen()
        clock.advance(1)
        machine.startFailed()
        XCTAssertEqual(machine.state, .notRunning)
        XCTAssertNil(machine.nextChange)

        // Starting ends when the stream opens.
        machine.startChosen()
        clock.advance(2)
        machine.streamOpened()
        XCTAssertEqual(machine.state, .running)

        // The timings in force (D4).
        XCTAssertEqual(ServiceStateMachine.restartingLimit, 60)
        XCTAssertEqual(ServiceStateMachine.startingLimit, 15)
        XCTAssertEqual(ServiceStateMachine.pollInterval, 5)
    }

    func testReconnectingKeepsSections() {
        let clock = TestClock(now)
        var machine = ServiceStateMachine(clock: { clock.now })
        // Before anything is known, the menu shows Not Running.
        XCTAssertEqual(machine.state, .notRunning)
        XCTAssertTrue(machine.isPolling)
        machine.streamOpened()
        machine.streamEnded(installing: false)
        XCTAssertEqual(machine.state, .reconnecting)
        machine.statusReported(.running)
        XCTAssertEqual(machine.state, .reconnecting)
        machine.statusReported(.notRunning)
        XCTAssertEqual(machine.state, .notRunning)
        machine.statusReported(.running)
        XCTAssertEqual(machine.state, .reconnecting)

        // `service status` output: running and running (slow) are running.
        XCTAssertEqual(ServiceStatusReport.parse(Data(#"{"state":"running","pid":12,"version":"0.1.0"}"#.utf8)), .running)
        XCTAssertEqual(ServiceStatusReport.parse(Data(#"{"state":"running (slow)","pid":12}"#.utf8)), .running)
        XCTAssertEqual(ServiceStatusReport.parse(Data(#"{"state":"not running","pid":null}"#.utf8)), .notRunning)
        XCTAssertNil(ServiceStatusReport.parse(Data(#"{"state":"odd"}"#.utf8)))
        XCTAssertNil(ServiceStatusReport.parse(Data("not json".utf8)))

        // The menu keeps the sections it last read.
        let running = Fixture.state(service: .running, updates: Fixture.updates(latest: "0.2.0", available: true))
        var reconnecting = running
        reconnecting.service = .reconnecting
        let before = MenuModel.build(running, now: now)
        let after = MenuModel.build(reconnecting, now: now)
        XCTAssertEqual(after.first?.title, "Agent Office 0.1.0 · Running · Reconnecting…")
        XCTAssertEqual(Array(after.dropFirst()), Array(before.dropFirst()))

        for (service, header) in [
            (ServiceState.restarting, "Agent Office 0.1.0 · Restarting…"),
            (.starting, "Agent Office 0.1.0 · Starting…"),
        ] {
            var state = running
            state.service = service
            let entries = MenuModel.build(state, now: now)
            XCTAssertEqual(entries.first?.title, header)
            XCTAssertEqual(Array(entries.dropFirst()), Array(before.dropFirst()))
        }
    }

    // MARK: - Writes

    func testUpdateSettingBodies() {
        let cases: [(MenuAction, String)] = [
            (.setMode(.off), #"{"mode":"off"}"#),
            (.setMode(.notify), #"{"mode":"notify"}"#),
            (.setChannel(.stable), #"{"channel":"stable"}"#),
            (.setChannel(.prerelease), #"{"channel":"prerelease"}"#),
            (.setUnattended(false), #"{"on":false}"#),
        ]
        for (action, body) in cases {
            guard let write = action.write else { return XCTFail("\(action) writes nothing") }
            XCTAssertNil(action.command)
            XCTAssertEqual(String(decoding: write.body, as: UTF8.self), body)
            XCTAssertEqual(write.limit, .standard)
            XCTAssertEqual(write.limit.overall, 30)
            var state = Fixture.state(unattended: true)
            state.began(write)
            XCTAssertFalse(state.pendingAuto)
            XCTAssertFalse(state.pendingUnattended)
            let entries = MenuModel.build(state, now: now)
            XCTAssertFalse(entries.contains { $0.title == "Confirm on Your Mac…" }, "\(action)")
            XCTAssertFalse(entries.flatMap { $0.submenu ?? [] }.contains { $0.title == "Confirm on Your Mac…" })
        }
        // The turn-ons and the update actions go to their routes.
        XCTAssertEqual(MenuAction.setMode(.auto).write, .updateMode(.auto))
        XCTAssertEqual(MenuAction.setUnattended(true).write, .unattended(on: true))
        XCTAssertEqual(MenuAction.installNow.write, .installUpdate)
        XCTAssertEqual(MenuAction.checkNow.write, .checkUpdates)
        XCTAssertNil(MenuAction.startService.write)

        // The submenus' radio items carry these actions, the current one checked.
        let entries = MenuModel.build(Fixture.state(updates: Fixture.updates(mode: "notify", channel: "prerelease")), now: now)
        let section = entries.updatesSection
        let modes = section.first { $0.title == "Updates" && $0.submenu != nil }?.submenu ?? []
        XCTAssertEqual(modes.map(\.title), ["Off", "Notify", "Install Automatically"])
        XCTAssertEqual(modes.map(\.action), [.setMode(.off), .setMode(.notify), .setMode(.auto)])
        XCTAssertEqual(modes.map(\.isChecked), [false, true, false])
        let channels = section.first { $0.title == "Channel" }?.submenu ?? []
        XCTAssertEqual(channels.map(\.title), ["Stable", "Prerelease"])
        XCTAssertEqual(channels.map(\.action), [.setChannel(.stable), .setChannel(.prerelease)])
        XCTAssertEqual(channels.map(\.isChecked), [false, true])
    }

    func testPendingConfirmThenDeclined() {
        // Unattended Reopen: out, then declined.
        var state = Fixture.state(unattended: false)
        state.began(.unattended(on: true))
        XCTAssertTrue(state.pendingUnattended)
        var item = MenuModel.build(state, now: now).first { $0.action == .setUnattended(true) }
        XCTAssertEqual(item?.title, "Confirm on Your Mac…")
        XCTAssertEqual(item?.isEnabled, false)
        XCTAssertEqual(item?.isChecked, false)
        // Keep Questions on Pages has no dialog, so it can still be chosen.
        XCTAssertEqual(MenuModel.build(state, now: now).entry("Keep Questions on Pages")?.isEnabled, true)
        state.finished(.unattended(on: true), .success(OwnerReply(status: 200, body: Data(#"{"on":false,"confirmed":false}"#.utf8))))
        XCTAssertFalse(state.pendingUnattended)
        item = MenuModel.build(state, now: now).first { $0.action == .setUnattended(true) }
        XCTAssertEqual(item?.title, "Unattended Reopen")
        XCTAssertEqual(item?.isEnabled, true)
        XCTAssertEqual(item?.isChecked, false)
        // Turned on: checked, and its action turns it off.
        state.began(.unattended(on: true))
        state.finished(.unattended(on: true), .success(OwnerReply(status: 200, body: Data(#"{"on":true,"confirmed":true}"#.utf8))))
        XCTAssertEqual(state.unattended, true)
        item = MenuModel.build(state, now: now).first { $0.title == "Unattended Reopen" }
        XCTAssertEqual(item?.isChecked, true)
        XCTAssertEqual(item?.action, .setUnattended(false))

        // Install Automatically: out, then the updates route answers notify.
        var updates = Fixture.state(updates: Fixture.updates(mode: "notify"))
        updates.began(.updateMode(.auto))
        XCTAssertTrue(updates.pendingAuto)
        func autoItem(_ s: MenuState) -> MenuEntry? {
            MenuModel.build(s, now: now).updatesSection.first { $0.submenu != nil && $0.title == "Updates" }?
                .submenu?.first { $0.action == .setMode(.auto) }
        }
        XCTAssertEqual(autoItem(updates)?.title, "Confirm on Your Mac…")
        XCTAssertEqual(autoItem(updates)?.isEnabled, false)
        XCTAssertEqual(autoItem(updates)?.isChecked, false)
        updates.finished(.updateMode(.auto), .success(OwnerReply(status: 200, body: Fixture.updates(mode: "notify"))))
        XCTAssertFalse(updates.pendingAuto)
        XCTAssertEqual(autoItem(updates)?.title, "Install Automatically")
        XCTAssertEqual(autoItem(updates)?.isEnabled, true)
        XCTAssertEqual(autoItem(updates)?.isChecked, false)
        // Confirmed: the route answers auto.
        updates.began(.updateMode(.auto))
        updates.finished(.updateMode(.auto), .success(OwnerReply(status: 200, body: Fixture.updates(mode: "auto"))))
        XCTAssertEqual(autoItem(updates)?.isChecked, true)
        XCTAssertEqual(updates.updates?.mode, .auto)

        // A request that fails (the 75 s limit) also ends the wait, changing nothing.
        var timedOut = Fixture.state(unattended: false)
        timedOut.began(.unattended(on: true))
        timedOut.finished(.unattended(on: true), .failure(.timedOut))
        XCTAssertFalse(timedOut.pendingUnattended)
        XCTAssertEqual(timedOut.unattended, false)
        XCTAssertEqual(OwnerWrite.unattended(on: true).limit.overall, 75)
        XCTAssertEqual(OwnerWrite.updateMode(.auto).limit.overall, 75)
    }

    // MARK: - Icon

    func testIconTitleShowsCount() {
        func icon(_ count: Int, service: ServiceState = .running) -> IconModel {
            let pages = (0..<count).map { ("p-\($0)", "Page \($0)", TimeInterval($0 + 1)) }
            return IconModel(Fixture.state(service: service, pages: Fixture.pages(pages)))
        }
        XCTAssertEqual(icon(0).title, "")
        XCTAssertEqual(icon(0).accessibilityLabel, "Agent Office, 0 waiting")
        XCTAssertEqual(icon(2).title, "2")
        XCTAssertEqual(icon(2).accessibilityLabel, "Agent Office, 2 waiting")
        XCTAssertEqual(icon(99).title, "99")
        XCTAssertEqual(icon(150).title, "99+")
        XCTAssertEqual(icon(150).accessibilityLabel, "Agent Office, 150 waiting")
        let down = icon(2, service: .notRunning)
        XCTAssertEqual(down.title, "")
        XCTAssertEqual(down.accessibilityLabel, "Agent Office, not running")
        XCTAssertTrue(down.appearsDisabled)
        XCTAssertFalse(icon(2).appearsDisabled)
    }

    // MARK: - Updates section

    func testUpdateStatusLines() {
        func section(_ updates: Data) -> [MenuEntry] {
            MenuModel.build(Fixture.state(updates: updates), now: now).updatesSection
        }
        let installing = section(Fixture.updates(latest: "0.2.0", available: true, installing: "0.2.0"))
        XCTAssertEqual(installing.map(\.title).prefix(3), ["Updates", "Check Now", "Installing 0.2.0…"])
        XCTAssertEqual(installing.outcome?.role, .text)
        XCTAssertNil(installing.note)

        // An update turns the line into the item that installs it.
        let available = section(Fixture.updates(latest: "0.2.0", available: true))
        XCTAssertEqual(available.map(\.title).prefix(4), ["Updates", "Check Now", "Install 0.2.0", "Last Install: None Yet"])
        XCTAssertEqual(available.outcome?.role, .item)
        XCTAssertEqual(available.outcome?.action, .installNow)
        XCTAssertEqual(available.outcome?.isEnabled, true)
        XCTAssertNil(available.note)
        // The version is one plain line; one that cleans to nothing isn't named.
        XCTAssertEqual(section(Fixture.updates(latest: "0.2.0\n\u{202E}x", available: true)).outcome?.title, "Install 0.2.0 x")
        XCTAssertEqual(section(Fixture.updates(latest: "\u{202E}", available: true)).outcome?.title, "Install Update")
        XCTAssertEqual(section(Fixture.updates(latest: nil, available: true)).outcome?.title, "Install Update")

        let failed = section(Fixture.updates(lastError: ("fetch_failed", "connection refused\nby host")))
        XCTAssertEqual(failed.outcome?.title, "Couldn't check: connection refused by host")
        XCTAssertEqual(failed.outcome?.role, .text)
        XCTAssertNil(failed.outcome?.action)
        XCTAssertNil(failed.note)
        let long = section(Fixture.updates(lastError: ("fetch_failed", String(repeating: "d", count: 200)))).outcome?.title
        XCTAssertEqual(long, "Couldn't check: " + String(repeating: "d", count: 79) + "…")

        let idle = section(Fixture.updates())
        XCTAssertEqual(idle.map(\.title).prefix(3), ["Updates", "Check Now", "Up To Date"])
        XCTAssertEqual(idle.outcome?.role, .text)
        XCTAssertEqual(idle.checkNow?.action, .checkNow)
        // Found but set aside (not available): up to date.
        XCTAssertEqual(section(Fixture.updates(latest: "0.2.0", available: false)).outcome?.title, "Up To Date")

        // The Last Install line: two lines, disabled.
        let installed = MenuModel.build(Fixture.state(updates: Fixture.updates(
            version: "0.2.0",
            lastInstall: ["from": "0.1.0", "to": "0.2.0", "outcome": "installed", "ms": Fixture.ms(ago: 7200)]
        )), now: now)
        let last = installed.entry("Last Install, 2h Ago:")
        XCTAssertEqual(last?.subtitle, "Updated from 0.1.0 to 0.2.0.")
        XCTAssertEqual(last?.role, .text)
        XCTAssertEqual(last?.isEnabled, false)
    }

    func testInstallingDisablesUpdateActions() {
        let entries = MenuModel.build(Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true, installing: "0.2.0")), now: now)
        let section = entries.updatesSection
        XCTAssertFalse(section.contains { $0.action == .installNow })
        XCTAssertEqual(section.first { $0.title == "Check Now" }?.isEnabled, false)
        XCTAssertEqual(section.first { $0.title == "Updates" && $0.submenu != nil }?.isEnabled, false)
        XCTAssertEqual(section.first { $0.title == "Channel" }?.isEnabled, false)
        // Not installing: all enabled.
        let idle = MenuModel.build(Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true)), now: now).updatesSection
        XCTAssertEqual(idle.first { $0.action == .installNow }?.isEnabled, true)
        XCTAssertEqual(idle.first { $0.title == "Check Now" }?.isEnabled, true)
        XCTAssertEqual(idle.first { $0.title == "Updates" && $0.submenu != nil }?.isEnabled, true)
        XCTAssertEqual(idle.first { $0.title == "Channel" }?.isEnabled, true)
    }

    func testInstallRefusalReasons() {
        let cases: [(ClientError, String)] = [
            (.refused(status: 409, code: "run_open"), "An unattended run is open; try again when it ends."),
            (.refused(status: 409, code: "update_running"), "Another install is running."),
            (.refused(status: 500, code: "download_failed"), "Install of 0.2.0 stopped (download_failed)."),
            (.timedOut, "Install of 0.2.0 stopped (timed_out)."),
            (.refused(status: 500, code: nil), "Install of 0.2.0 stopped (refused)."),
        ]
        for (error, text) in cases {
            var state = Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true))
            state.began(.installUpdate)
            state.finished(.installUpdate, .failure(error))
            let section = MenuModel.build(state, now: now).updatesSection
            // Install is still offered, to try again, with the reason under it.
            XCTAssertEqual(section.map(\.title).prefix(4), ["Updates", "Check Now", "Install 0.2.0", text])
            XCTAssertEqual(section.note?.role, .text)
            // Trying again, or checking, clears it.
            state.began(.installUpdate)
            XCTAssertNil(state.installRefusal)
        }
        // With no version known, "the update".
        XCTAssertEqual(installRefusalText(code: "bad_signature", version: nil), "Install of the update stopped (bad_signature).")
        // Installing wins over an old refusal.
        var state = Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true))
        state.finished(.installUpdate, .failure(.refused(status: 409, code: "run_open")))
        state.finished(.checkUpdates, .success(OwnerReply(status: 200, body: Fixture.updates(latest: "0.2.0", available: true, installing: "0.2.0"))))
        XCTAssertEqual(MenuModel.build(state, now: now).outcome?.title, "Installing 0.2.0…")
        // A read with `installing` set clears it.
        var reread = Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true))
        reread.finished(.installUpdate, .failure(.refused(status: 409, code: "run_open")))
        XCTAssertTrue(reread.absorb(Snapshot(
            pages: Fixture.pages([]), settings: Fixture.settings(unattended: false),
            updates: Fixture.updates(latest: "0.2.0", available: true, installing: "0.2.0")
        )))
        XCTAssertNil(reread.installRefusal)
        // Shown only while an update is available.
        var gone = Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true))
        gone.finished(.installUpdate, .failure(.refused(status: 409, code: "run_open")))
        gone.absorb(Snapshot(pages: Fixture.pages([]), settings: Fixture.settings(unattended: false), updates: Fixture.updates()))
        XCTAssertEqual(MenuModel.build(gone, now: now).outcome?.title, "Up To Date")
        XCTAssertNil(MenuModel.build(gone, now: now).note)
        // A view with nothing available ends it.
        XCTAssertNil(gone.installRefusal)
        // The version in the refusal is one plain line.
        var odd = Fixture.state(updates: Fixture.updates(latest: "0.2.0\n\u{202E}x", available: true))
        odd.finished(.installUpdate, .failure(.refused(status: 500, code: "download_failed")))
        XCTAssertEqual(MenuModel.build(odd, now: now).note?.title, "Install of 0.2.0 x stopped (download_failed).")
        // An accepted install clears it.
        state.finished(.installUpdate, .success(OwnerReply(status: 202, body: Data(#"{"to":"0.2.0"}"#.utf8))))
        XCTAssertNil(state.installRefusal)
    }

    // MARK: - Check Now (keep-menu-open-on-check)

    /// The updates route's reply to a check.
    func reply(_ updates: Data) -> Result<OwnerReply, ClientError> {
        .success(OwnerReply(status: 200, body: updates))
    }

    func testCheckNowShowsItsProgress() {
        var state = Fixture.state()
        XCTAssertEqual(MenuModel.build(state, now: now).outcome?.title, "Up To Date")
        state.began(.checkUpdates)
        XCTAssertTrue(state.pendingCheck)
        var entries = MenuModel.build(state, now: now)
        XCTAssertEqual(entries.checkNow?.detail, "Checking…")
        // Greyed, it would lose the highlight.
        XCTAssertEqual(entries.checkNow?.isEnabled, true)
        XCTAssertEqual(entries.outcome?.title, "Up To Date")
        state.finished(.checkUpdates, reply(Fixture.updates(lastCheckAgo: 1, latest: "0.2.0", available: true)))
        XCTAssertFalse(state.pendingCheck)
        entries = MenuModel.build(state, now: now)
        XCTAssertEqual(entries.checkNow?.detail, "Checked Just Now")
        XCTAssertEqual(entries.outcome?.title, "Install 0.2.0")
        XCTAssertEqual(entries.outcome?.action, .installNow)
    }

    func testCheckNowBadge() {
        func badge(_ state: MenuState) -> String? { MenuModel.build(state, now: now).checkNow?.detail }
        var checking = Fixture.state(updates: Fixture.updates(lastError: ("fetch_failed", "timed out")))
        XCTAssertEqual(badge(checking), "Check Failed")
        checking.began(.checkUpdates)
        XCTAssertEqual(badge(checking), "Checking…")
        // An install under way beats the check.
        var installing = Fixture.state(updates: Fixture.updates(installing: "0.2.0"))
        installing.began(.checkUpdates)
        XCTAssertEqual(badge(installing), "Checked 4m Ago")
        XCTAssertEqual(badge(Fixture.state()), "Checked 4m Ago")
        XCTAssertNil(badge(Fixture.state(updates: Fixture.updates(lastCheckAgo: nil))))
    }

    func testRepeatCheckIsIgnored() {
        var state = Fixture.state()
        XCTAssertTrue(state.accepts(.checkUpdates))
        state.began(.checkUpdates)
        XCTAssertFalse(state.accepts(.checkUpdates))
        // Only the check waits.
        XCTAssertTrue(state.accepts(.installUpdate))
        XCTAssertTrue(state.accepts(.updateMode(.off)))
        state.finished(.checkUpdates, .failure(.timedOut))
        XCTAssertTrue(state.accepts(.checkUpdates))
        state.began(.checkUpdates)
        state.finished(.checkUpdates, reply(Fixture.updates()))
        XCTAssertTrue(state.accepts(.checkUpdates))
        XCTAssertFalse(Fixture.state(updates: Fixture.updates(installing: "0.2.0")).accepts(.checkUpdates))
    }

    func testFailedCheckRequestSaysWhy() {
        let cases: [(Result<OwnerReply, ClientError>, String)] = [
            (.failure(.unreachable), "Agent Office didn't answer"),
            (.failure(.noService), "Agent Office didn't answer"),
            (.failure(.noHome), "Agent Office didn't answer"),
            (.failure(.streamClosed), "Agent Office didn't answer"),
            (.failure(.timedOut), "it took too long"),
            (.failure(.unauthorized), "reconnecting to Agent Office"),
            (.failure(.refused(status: 500, code: nil)), "it stopped (refused)"),
            (.failure(.refused(status: 500, code: "store_failed")), "it stopped (store_failed)"),
            (.failure(.badReply), "it stopped (bad_reply)"),
            (.success(OwnerReply(status: 200, body: Data("{}".utf8))), "it stopped (bad_reply)"),
        ]
        for (result, reason) in cases {
            var state = Fixture.state()
            state.began(.checkUpdates)
            state.finished(.checkUpdates, result)
            XCTAssertFalse(state.pendingCheck)
            XCTAssertEqual(state.checkFailure?.reason, reason)
            let entries = MenuModel.build(state, now: now)
            XCTAssertEqual(entries.outcome?.title, "Couldn't check: \(reason)")
            XCTAssertEqual(entries.checkNow?.detail, "Check Failed")
            XCTAssertEqual(entries.checkNow?.isEnabled, true)
        }
        // It is newer than the error the service last recorded.
        var state = Fixture.state(updates: Fixture.updates(lastError: ("fetch_failed", "old")))
        state.began(.checkUpdates)
        state.finished(.checkUpdates, .failure(.timedOut))
        XCTAssertEqual(MenuModel.build(state, now: now).outcome?.title, "Couldn't check: it took too long")
    }

    func testCheckFailureClears() {
        func failed() -> MenuState {
            var state = Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true))
            state.began(.checkUpdates)
            state.finished(.checkUpdates, .failure(.timedOut))
            XCTAssertNotNil(state.checkFailure)
            return state
        }
        func read(_ updates: Data) -> Snapshot {
            Snapshot(pages: Fixture.pages([]), settings: Fixture.settings(unattended: false), updates: updates)
        }
        var state = failed()
        state.began(.checkUpdates)
        XCTAssertNil(state.checkFailure)
        state = failed()
        state.began(.installUpdate)
        XCTAssertNil(state.checkFailure)
        state = failed()
        state.absorb(read(Fixture.updates(lastCheckAgo: 1)))
        XCTAssertNil(state.checkFailure)
        state = failed()
        state.menuClosed()
        XCTAssertNil(state.checkFailure)
        // A check outlives the menu: still the only one, and its failure
        // waits for the next opening.
        state = Fixture.state()
        state.began(.checkUpdates)
        state.menuClosed()
        XCTAssertFalse(state.accepts(.checkUpdates))
        state.finished(.checkUpdates, .failure(.timedOut))
        XCTAssertNotNil(state.checkFailure)
        // The header says what is wrong.
        for service in [ServiceState.notRunning, .starting, .restarting] {
            state = failed()
            state.service = service
            XCTAssertNil(state.checkFailure, "\(service)")
            // Nor is one that ends then kept.
            state.began(.checkUpdates)
            state.finished(.checkUpdates, .failure(.unreachable))
            XCTAssertNil(state.checkFailure, "\(service)")
            XCTAssertFalse(state.pendingCheck)
        }
        // A view kept from another version goes, and the failure with it.
        state = failed()
        state.absorb(read(Data(#"{"version":"0.9.0"}"#.utf8)))
        XCTAssertNil(state.checkFailure)
        // The same check read again changes nothing, nor does reconnecting.
        state = failed()
        state.absorb(read(Fixture.updates(latest: "0.2.0", available: true)))
        state.service = .reconnecting
        XCTAssertNotNil(state.checkFailure)
        // A newer check ended while this one was out: its result stands.
        state = Fixture.state()
        state.began(.checkUpdates)
        state.absorb(read(Fixture.updates(lastCheckAgo: 1)))
        XCTAssertTrue(state.pendingCheck)
        state.finished(.checkUpdates, .failure(.timedOut))
        XCTAssertNil(state.checkFailure)
        XCTAssertFalse(state.pendingCheck)
    }

    func testFailedCheckShowsUnderAKnownUpdate() {
        var state = Fixture.state(updates: Fixture.updates(lastError: ("fetch_failed", "timed out"), latest: "0.2.0", available: true))
        var section = MenuModel.build(state, now: now).updatesSection
        XCTAssertEqual(section.map(\.title).prefix(4), ["Updates", "Check Now", "Install 0.2.0", "Couldn't check: timed out"])
        XCTAssertEqual(section.checkNow?.detail, "Check Failed")
        XCTAssertEqual(section.note?.role, .text)
        // A refused install is the later news, and the only line.
        state.began(.installUpdate)
        state.finished(.installUpdate, .failure(.refused(status: 409, code: "update_running")))
        section = MenuModel.build(state, now: now).updatesSection
        XCTAssertEqual(section.note?.title, "Another install is running.")
        XCTAssertEqual(section.filter { $0.id == "note" }.count, 1)
    }

    func testCheckAnnouncements() {
        func said(_ updates: Data, service: ServiceState = .running) -> String? {
            MenuModel.checkAnnouncement(Fixture.state(service: service, updates: updates))
        }
        var state = Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true))
        state.began(.checkUpdates)
        XCTAssertEqual(MenuModel.checkAnnouncement(state), "Checking for updates")
        // The request failed: never spoken as the update known before.
        state.finished(.checkUpdates, .failure(.timedOut))
        XCTAssertEqual(MenuModel.checkAnnouncement(state), "Couldn't check: it took too long")
        XCTAssertEqual(said(Fixture.updates(latest: "0.2.0", available: true)), "0.2.0 is available")
        XCTAssertEqual(said(Fixture.updates(latest: nil, available: true)), "An update is available")
        XCTAssertEqual(said(Fixture.updates()), "Up to date")
        XCTAssertEqual(said(Fixture.updates(lastError: ("fetch_failed", "timed out"))), "Couldn't check: timed out")
        XCTAssertEqual(said(Fixture.updates(lastError: ("fetch_failed", "timed out"), latest: "0.2.0", available: true)), "Couldn't check: timed out")
        XCTAssertEqual(said(Fixture.updates(latest: "0.2.0", available: true, installing: "0.2.0")), "Installing 0.2.0")
        var installing = Fixture.state(updates: Fixture.updates(installing: "0.2.0"))
        installing.began(.checkUpdates)
        XCTAssertEqual(MenuModel.checkAnnouncement(installing), "Installing 0.2.0")
        for service in [ServiceState.notRunning, .starting, .restarting] {
            XCTAssertNil(said(Fixture.updates(), service: service), "\(service)")
        }
        XCTAssertEqual(said(Fixture.updates(), service: .reconnecting), "Up to date")
    }

    // MARK: - Identity

    func testEntryIdsAreUniqueAndStable() {
        for state in MenuEditsTests.states {
            let entries = MenuModel.build(state, now: now)
            let ids = entries.map(\.id)
            XCTAssertEqual(Set(ids).count, ids.count, "\(ids)")
            XCTAssertFalse(ids.contains(""))
            for submenu in entries.compactMap(\.submenu) {
                XCTAssertEqual(Set(submenu.map(\.id)).count, submenu.count)
                XCTAssertFalse(submenu.contains { $0.id.isEmpty })
            }
        }
        XCTAssertEqual(MenuModel.build(Fixture.state(updates: Fixture.updates(plistOutdated: true)), now: now).map(\.id), [
            "header", "before:waiting", "waiting", "page:p-1", "waiting.open", "pages.open",
            "before:updates", "updates", "check", "outcome", "last-install", "plist", "mode", "channel",
            "before:ask-on-pages", "ask-on-pages", "unattended", "before:quit", "quit",
        ])
        XCTAssertEqual(
            MenuModel.build(Fixture.state(service: .notRunning), now: now).map(\.id),
            ["header", "before:start", "start", "before:quit", "quit"])
        // The same thing keeps its id while its words change.
        var state = Fixture.state()
        let before = MenuModel.build(state, now: now).map(\.id)
        state.began(.unattended(on: true))
        state.began(.updateMode(.auto))
        state.began(.checkUpdates)
        XCTAssertEqual(MenuModel.build(state, now: now).map(\.id), before)
    }

    func testPlistOutdatedLine() {
        let line = "Run agent-office service install to finish updating"
        let outdated = MenuModel.build(Fixture.state(updates: Fixture.updates(plistOutdated: true)), now: now).updatesSection
        XCTAssertEqual(outdated.first { $0.title == line }?.role, .text)
        let fine = MenuModel.build(Fixture.state(updates: Fixture.updates(plistOutdated: false)), now: now).updatesSection
        XCTAssertFalse(fine.contains { $0.title == line })
    }

    // MARK: - Quit

    func testQuitEntryAlwaysPresent() {
        for service in [ServiceState.running, .reconnecting, .restarting, .starting, .notRunning] {
            let last = MenuModel.build(Fixture.state(service: service), now: now).last
            XCTAssertEqual(last?.title, "Quit Agent Office", "\(service)")
            XCTAssertEqual(last?.action, .quit)
            XCTAssertEqual(last?.keyEquivalent, "q")
            XCTAssertEqual(last?.isEnabled, true)
        }
        XCTAssertEqual(MenuModel.build(MenuState(service: .notRunning, bundleVersion: nil), now: now).last?.action, .quit)
    }

    // MARK: - Relaunch, clicks and launches

    func testVersionMismatchRequestsRelaunch() {
        XCTAssertTrue(shouldRelaunch(running: "0.1.0", onDisk: "0.2.0", service: "0.2.0"))
        XCTAssertFalse(shouldRelaunch(running: "0.2.0", onDisk: "0.2.0", service: "0.2.0"))
        XCTAssertFalse(shouldRelaunch(running: "0.1.0", onDisk: "0.2.0", service: "0.1.0"))
        XCTAssertFalse(shouldRelaunch(running: nil, onDisk: "0.2.0", service: "0.2.0"))
        XCTAssertFalse(shouldRelaunch(running: "0.1.0", onDisk: nil, service: "0.2.0"))
        XCTAssertFalse(shouldRelaunch(running: "0.1.0", onDisk: "0.2.0", service: nil))
        // An empty version is no version.
        XCTAssertFalse(shouldRelaunch(running: "", onDisk: "0.2.0", service: "0.2.0"))
        XCTAssertEqual(relaunchExitCode, 75)

        // A successful read of the updates reports itself, for the check.
        var state = MenuState(service: .running, bundleVersion: "0.1.0")
        XCTAssertTrue(state.absorb(Snapshot(pages: Fixture.pages([]), settings: Fixture.settings(unattended: false), updates: Fixture.updates(version: "0.2.0"))))
        XCTAssertEqual(state.updates?.version, "0.2.0")
        XCTAssertEqual(state.serviceVersion, "0.2.0")

        // A newer service's reply the full view can't take (an unknown mode,
        // a release with no url, fields missing) still names its version, so
        // the relaunch check runs.
        var newer = MenuState(service: .running, bundleVersion: "0.1.0")
        let weekly = Fixture.json([
            "version": "0.3.0", "mode": "weekly", "channel": "nightly", "last_check_ms": NSNull(),
            "last_error": NSNull(), "latest": ["version": "0.3.0"], "available": false, "installing": NSNull(),
            "last_install": NSNull(), "plist_outdated": false,
        ] as [String: Any])
        XCTAssertTrue(newer.absorb(Snapshot(pages: Fixture.pages([]), settings: Fixture.settings(unattended: false), updates: weekly)))
        XCTAssertEqual(newer.serviceVersion, "0.3.0")
        XCTAssertEqual(newer.updates?.version, "0.3.0")
        XCTAssertEqual(newer.updates?.latest?.version, "0.3.0")
        // The unknown mode and channel check no radio item.
        XCTAssertNil(newer.updates?.mode)
        XCTAssertNil(newer.updates?.channel)
        let section = MenuModel.build(newer, now: now).updatesSection
        XCTAssertFalse((section.first { $0.title == "Updates" && $0.submenu != nil }?.submenu ?? []).contains { $0.isChecked })
        XCTAssertFalse((section.first { $0.title == "Channel" }?.submenu ?? []).contains { $0.isChecked })
        XCTAssertEqual(MenuModel.build(newer, now: now).first?.title, "Agent Office 0.3.0 · Running")
        // Only the same version: the relaunch check runs; the view is kept.
        let onlyVersion = { (v: String) in
            Snapshot(pages: Fixture.pages([]), settings: Fixture.settings(unattended: false), updates: Data(#"{"version":"\#(v)"}"#.utf8))
        }
        XCTAssertTrue(newer.absorb(onlyVersion("0.3.0")))
        XCTAssertEqual(newer.updates?.version, "0.3.0")
        // Only another version: the old view is dropped, so no stale Install
        // Now or Last Install line is shown for the new service.
        XCTAssertTrue(newer.absorb(onlyVersion("0.4.0")))
        XCTAssertEqual(newer.serviceVersion, "0.4.0")
        XCTAssertNil(newer.updates)
        let dropped = MenuModel.build(newer, now: now)
        XCTAssertEqual(dropped.first?.title, "Agent Office 0.4.0 · Running")
        XCTAssertTrue(dropped.updatesSection.isEmpty)

        // A bad read keeps what was read before and reports no read.
        XCTAssertFalse(state.absorb(Snapshot(pages: Data("[]".utf8), settings: Data("{}".utf8), updates: Data("{}".utf8))))
        XCTAssertEqual(state.updates?.version, "0.2.0")
        XCTAssertEqual(state.serviceVersion, "0.2.0")
        XCTAssertEqual(state.waiting, [])
        XCTAssertEqual(state.unattended, false)
    }

    func testNotificationClickRouting() {
        XCTAssertEqual(ClickRouter.route(isDefaultAction: true, userInfo: ["page": "p-1"]), .openPage("p-1"))
        XCTAssertEqual(ClickRouter.route(isDefaultAction: true, userInfo: ["page": "Not A Page"]), .nothing)
        XCTAssertEqual(ClickRouter.route(isDefaultAction: true, userInfo: ["page": 12]), .nothing)
        XCTAssertEqual(ClickRouter.route(isDefaultAction: true, userInfo: [:]), .showMenu)
        XCTAssertEqual(ClickRouter.route(isDefaultAction: false, userInfo: ["page": "p-1"]), .nothing)
        XCTAssertEqual(ClickRouter.route(isDefaultAction: false, userInfo: [:]), .nothing)
    }

    func testNoArgLaunchRouting() {
        // Which launches wait up to 2 s for a click.
        XCTAssertFalse(LaunchRouter.waitsForClick(isDefaultLaunch: true))
        XCTAssertTrue(LaunchRouter.waitsForClick(isDefaultLaunch: nil))
        XCTAssertTrue(LaunchRouter.waitsForClick(isDefaultLaunch: false))
        XCTAssertEqual(LaunchRouter.clickWait, 2)
        XCTAssertEqual(LaunchRouter.readyWait, 5)
        XCTAssertEqual(LaunchRouter.showNotification, "local.agent-office.menu.show")
        XCTAssertEqual(LaunchRouter.readyNotification, "local.agent-office.menu.ready")
        XCTAssertEqual(LaunchRouter.startCommand, CliCommand.serviceStart)

        XCTAssertEqual(LaunchRouter.trigger(click: nil), .open)
        XCTAssertEqual(LaunchRouter.trigger(click: .openPage("p-1")), .click(.openPage("p-1")))

        // Every route starts Agent Office first; then by what launched it.
        XCTAssertEqual(LaunchRouter.route(.open, startSucceeded: true), .showMenu)
        XCTAssertEqual(LaunchRouter.route(.click(.openPage("p-1")), startSucceeded: true), .openPage("p-1"))
        XCTAssertEqual(LaunchRouter.route(.click(.showMenu), startSucceeded: true), .showMenu)
        XCTAssertEqual(LaunchRouter.route(.click(.nothing), startSucceeded: true), .finish)
        for trigger in [LaunchTrigger.open, .click(.openPage("p-1")), .click(.showMenu), .click(.nothing)] {
            XCTAssertEqual(LaunchRouter.route(trigger, startSucceeded: false), .alertAndExit)
        }
        XCTAssertEqual(LaunchOutcome.showMenu.exitCode, 0)
        XCTAssertEqual(LaunchOutcome.openPage("p-1").exitCode, 0)
        XCTAssertEqual(LaunchOutcome.finish.exitCode, 0)
        XCTAssertEqual(LaunchOutcome.alertAndExit.exitCode, 1)
    }
}
