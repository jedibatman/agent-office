// The menu bar app, run by the `menu` verb under its LaunchAgent
// (status-menu; design D2–D12, D14). AppKit glue only: what the menu shows
// comes from AgentOfficeKit (`MenuModel`, `IconModel`, `MenuState`,
// `ServiceStateMachine`), which is unit-tested; this file is checked by hand.
//
// - A status item with the template desk-lamp icon and the waiting count as
//   its title, and a native menu drawn from `MenuModel` on every change and
//   each time it opens (D7), edited in place. Check Now is the one item it
//   draws itself, so choosing it leaves the menu open to show the result
//   (`CheckNowItem`; keep-menu-open-on-check).
// - The Owner Channel, paired in this process (`Follower`, `OwnerClient`,
//   D3). While the event stream is down it runs `agent-office service
//   status` every 5 s (D4).
// - Opens, Start Service and Quit run the CLI beside the executable
//   (`CliRunner`: argv items, no shell, the environment passed through, the
//   command's limit). Writes go through `OwnerClient`; the two turn-ons wait
//   on the service's own dialog, shown as "Confirm on Your Mac…" (D5).
// - Quit asks first, runs `service stop`, and exits 0 so its LaunchAgent
//   leaves it stopped; a failed stop shows the error and keeps running (D9).
//   Any other quit (Activity Monitor, a script, logout) exits 1, so the
//   LaunchAgent starts the menu again while the service runs.
// - A notification click opens its page or the menu (`ClickRouter`, D11).
// - After a read of `GET /api/updates`, it exits 75 when the bundle on disk
//   is the service's version and not the one it launched with (D12).
// - It opens itself on a reopen (starting the service first when Not
//   Running) and on `local.agent-office.menu.show`, and posts
//   `local.agent-office.menu.ready` once the service's state is known, or
//   3 s after its item is drawn (D14).
//
// Log lines are event names and codes only (`Log`): never a title, page
// data, a pairing code or a token.

import AgentOfficeKit
import AppKit
import Foundation
// The notification types predate Sendable; the handlers below only read
// them on the calling thread.
@preconcurrency import UserNotifications

@MainActor
final class MenuController: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private let client: OwnerClient
    /// Read from the notification delegate, which runs off the main actor.
    nonisolated let reopenFilter = ReopenFilter()
    private let cli: String
    /// The bundle's `AgentOfficeVersion` at launch (D12).
    private let launchVersion: String?
    private var machine = ServiceStateMachine()
    private var state: MenuState
    private var statusItem: NSStatusItem?
    private let menu = NSMenu()
    private var follower: Task<Void, Never>?
    private var poller: Task<Void, Never>?
    private var changeTimer: Task<Void, Never>?
    private var polling = false
    private var quitting = false
    /// `menu.ready` has gone out (D14).
    private var announced = false
    /// The entries the menu shows.
    private var built: [MenuEntry] = []
    private var menuIsOpen = false
    /// `openMenu` will open the menu on the next turn of the run loop.
    private var openQueued = false
    private lazy var checkNow = CheckNowItem(title: MenuModel.checkNowTitle, badges: MenuModel.checkBadgeSamples) { [weak self] in
        self?.perform(.checkNow)
    }

    init(home: Home, cli: String) {
        client = OwnerClient(home: home)
        self.cli = cli
        launchVersion = Self.versionOnDisk()
        state = MenuState(bundleVersion: launchVersion)
        super.init()
    }

    // MARK: - Launch

    func applicationWillFinishLaunching(_ notification: Notification) {
        // Set before launching finishes, so a click that launched us is
        // delivered. Only a bundled app has a notification center.
        if Bundle.main.bundleIdentifier != nil {
            UNUserNotificationCenter.current().delegate = self
        }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = item.button {
            // MenuIcon.png and MenuIcon@2x.png from the bundle's Resources.
            if let image = Bundle.main.image(forResource: "MenuIcon") {
                image.isTemplate = true
                image.size = NSSize(width: 18, height: 18)
                button.image = image
                button.imagePosition = .imageLeading
            }
        }
        menu.autoenablesItems = false
        menu.delegate = self
        item.menu = menu
        statusItem = item
        redraw()

        DistributedNotificationCenter.default().addObserver(
            self, selector: #selector(showRequested(_:)),
            name: Notification.Name(LaunchRouter.showNotification), object: nil,
            suspensionBehavior: .deliverImmediately)
        // Ready once the service's state is known (the stream opened or
        // `service status` answered), so a menu opened by a launch doesn't
        // show Not Running before it knows; at most 3 s after the item is drawn.
        Task {
            try? await Task.sleep(for: .seconds(3))
            announceReady()
        }

        let follower = Follower(client: client)
        self.follower = Task {
            await follower.run { event in await self.handle(event) }
        }
        poller = Task {
            while !Task.isCancelled {
                await pollStatus()
                try? await Task.sleep(for: .seconds(ServiceStateMachine.pollInterval))
            }
        }
    }

    /// A quit that isn't the menu's own Quit, which exits 0 itself without
    /// going through here: a quit Apple Event from Activity Monitor or a
    /// script, or logout. It skipped the confirm and `service stop`, so it
    /// exits 1 and the LaunchAgent (`KeepAlive` while not a successful exit)
    /// starts the menu again; at logout launchd stops the session's jobs
    /// anyway (D9).
    func applicationWillTerminate(_ notification: Notification) {
        Log.event(.quitElsewhere)
        exit(1)
    }

    /// Opening the app while the menu runs (Spotlight, Finder, the Dock):
    /// open the menu, starting the service first when Not Running (D14).
    /// A reopen that is only a notification click's echo opens nothing
    /// (`ReopenFilter`, D11).
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        guard reopenFilter.reopenOpensMenu() else { return false }
        if machine.state == .notRunning {
            startService { self.openMenu() }
        } else {
            openMenu()
        }
        return false
    }

    @objc private func showRequested(_ notification: Notification) {
        openMenu()
    }

    /// Opens the menu on the next turn of the run loop, so a reopen's Apple
    /// Event or a distributed notification returns before the menu tracks.
    /// Not from a main queue block or a main-actor task: those wait for each
    /// other, so nothing would be drawn until the menu closed. Does nothing
    /// while the menu is open or about to be, or an alert is up; in the common modes, so a
    /// request can't wait for an open menu to close and then open it again.
    private func openMenu() {
        guard !menuIsOpen, !openQueued else { return }
        openQueued = true
        RunLoop.main.perform(inModes: [.common]) {
            MainActor.assumeIsolated {
                self.openQueued = false
                guard !self.menuIsOpen, NSApp.modalWindow == nil else { return }
                _ = self.statusItem?.button?.performClick(nil)
            }
        }
    }

    /// Posts `local.agent-office.menu.ready`, once.
    private func announceReady() {
        guard !announced, statusItem != nil else { return }
        announced = true
        DistributedNotificationCenter.default().postNotificationName(
            Notification.Name(LaunchRouter.readyNotification), object: nil, userInfo: nil,
            deliverImmediately: true)
    }

    // MARK: - State

    private func handle(_ event: FollowerEvent) {
        switch event {
        case .streamOpened:
            machine.streamOpened()
        case .streamEnded:
            machine.streamEnded(installing: state.updates?.installing != nil)
        case .snapshot(let snapshot):
            if state.absorb(snapshot),
                shouldRelaunch(running: launchVersion, onDisk: Self.versionOnDisk(), service: state.serviceVersion)
            {
                Log.event(.relaunch)
                exit(relaunchExitCode)
            }
        case .readFailed:
            break
        }
        redraw()
        if case .streamOpened = event { announceReady() }
    }

    /// One `service status` while the event stream is down (D4).
    private func pollStatus() async {
        guard machine.isPolling, !polling else { return }
        polling = true
        defer { polling = false }
        let outcome = await CliRunner.run(.serviceStatus, program: cli)
        // The stream may have opened meanwhile; then the report is stale.
        guard machine.isPolling else { return }
        if let report = ServiceStatusReport.parse(outcome.stdout) {
            machine.statusReported(report)
            redraw()
            announceReady()
        } else {
            Log.event(.commandFailed, code: CliCommand.serviceStatus.logCode, status: outcome.status.map(Int.init))
        }
    }

    /// The bundle's `AgentOfficeVersion`, read from its `Info.plist` on disk
    /// each time: a self-update may have swapped a new app in (D12). Nil for
    /// a source build or a run outside a bundle.
    private static func versionOnDisk() -> String? {
        let url = Bundle.main.bundleURL.appendingPathComponent("Contents/Info.plist")
        guard let data = try? Data(contentsOf: url),
            let plist = try? PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any]
        else { return nil }
        return plist["AgentOfficeVersion"] as? String
    }

    // MARK: - Drawing

    func menuWillOpen(_ menu: NSMenu) {
        menuIsOpen = true
        // Ages and "Checked … Ago" are relative: draw them afresh.
        redraw()
    }

    func menu(_ menu: NSMenu, willHighlight item: NSMenuItem?) {
        checkNow.row.menuHighlighted(item === checkNow, other: item != nil && item !== checkNow)
    }

    func menuDidClose(_ menu: NSMenu) {
        menuIsOpen = false
        checkNow.row.menuClosed()
        state.menuClosed()
        reopenFilter.noteMenuClosed()
    }

    private func redraw() {
        state.service = machine.state
        if let button = statusItem?.button {
            let icon = IconModel(state)
            button.title = icon.title
            button.appearsDisabled = icon.appearsDisabled
            button.setAccessibilityLabel(icon.accessibilityLabel)
        }
        let entries = MenuModel.build(state, now: Date())
        if entries != built {
            edit(menu, from: built, to: entries)
            built = entries
        }
        scheduleChange()
    }

    /// Redraws when Starting or Restarting runs out.
    private func scheduleChange() {
        changeTimer?.cancel()
        guard let next = machine.nextChange else { return }
        changeTimer = Task {
            try? await Task.sleep(for: .seconds(max(0, next.timeIntervalSinceNow) + 0.05))
            if !Task.isCancelled { redraw() }
        }
    }

    /// Turns the menu from the entries `old` into `new` in place, so an open
    /// menu keeps its highlight and an open submenu, and Check Now its one
    /// item (keep-menu-open-on-check D7).
    private func edit(_ menu: NSMenu, from old: [MenuEntry], to new: [MenuEntry]) {
        for edit in menuEdits(from: old.map(\.id), to: new.map(\.id)) {
            switch edit {
            case .remove(let index): menu.removeItem(at: index)
            case .insert(let index): menu.insertItem(emptyItem(for: new[index]), at: index)
            }
        }
        let before = Dictionary(old.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let hasStateColumn = new.contains { $0.isChecked }
        for (item, entry) in zip(menu.items, new) {
            if let item = item as? CheckNowItem {
                item.update(badge: entry.detail, enabled: entry.isEnabled, hasStateColumn: hasStateColumn)
            } else {
                fill(item, with: entry, before: item.representedObject == nil ? nil : before[entry.id])
            }
        }
    }

    /// The item an entry needs, before `fill` gives it its content.
    private func emptyItem(for entry: MenuEntry) -> NSMenuItem {
        switch entry.role {
        case .separator:
            return .separator()
        case .heading:
            if #available(macOS 14, *) { return .sectionHeader(title: entry.title) }
            return NSMenuItem()
        case .item where entry.id == MenuEntry.checkNowId:
            return checkNow
        case .text, .item:
            return NSMenuItem()
        }
    }

    /// Shows an entry in its item. Titles are set as plain titles, never
    /// parsed (D8).
    private func fill(_ item: NSMenuItem, with entry: MenuEntry, before: MenuEntry?) {
        guard entry.role != .separator, entry != before else { return }
        // The entry itself, so a click still does what the item said.
        item.representedObject = entry
        var title = entry.title
        if let subtitle = entry.subtitle {
            if #unavailable(macOS 14.4) { title += " \(subtitle)" }
        }
        if let detail = entry.detail {
            if #unavailable(macOS 14) { title += "  ·  \(detail)" }
        }
        item.title = title
        item.isEnabled = entry.isEnabled
        guard entry.role != .heading else { return }
        if #available(macOS 14.4, *) { item.subtitle = entry.subtitle }
        // A second column: a page's age.
        if #available(macOS 14, *) { item.badge = entry.detail.map { NSMenuItemBadge(string: $0) } }
        // An item with a submenu keeps the action AppKit gave it for that.
        if entry.submenu == nil {
            item.action = entry.action == nil ? nil : #selector(choose(_:))
            item.target = entry.action == nil ? nil : self
        }
        item.keyEquivalent = entry.keyEquivalent ?? ""
        item.state = entry.isChecked ? .on : .off
        if let entries = entry.submenu {
            let submenu = item.submenu ?? NSMenu(title: entry.title)
            submenu.autoenablesItems = false
            edit(submenu, from: before?.submenu ?? [], to: entries)
            if item.submenu == nil { item.submenu = submenu }
        }
    }

    // MARK: - Actions

    @objc private func choose(_ sender: NSMenuItem) {
        guard let entry = sender.representedObject as? MenuEntry, let action = entry.action else { return }
        switch action {
        case .setMode where entry.isChecked, .setChannel where entry.isChecked:
            // The current choice again: nothing to change, and no dialog.
            return
        default:
            perform(action)
        }
    }

    private func perform(_ action: MenuAction) {
        switch action {
        case .quit:
            confirmQuit()
        case .startService:
            startService(then: nil)
        default:
            if let command = action.command {
                run(command)
            } else if let write = action.write {
                send(write)
            }
        }
    }

    /// An open: `agent-office open …`; the CLI opens the browser.
    private func run(_ command: CliCommand) {
        Task {
            let outcome = await CliRunner.run(command, program: cli)
            if !outcome.succeeded {
                Log.event(.commandFailed, code: command.logCode, status: outcome.status.map(Int.init))
            }
        }
    }

    /// A write on the Owner Channel. A turn-on reads "Confirm on Your Mac…"
    /// until the service's dialog is answered (D5); the menu asks nothing
    /// itself. A check is spoken as it starts and ends (keep-menu-open-on-check
    /// D8).
    private func send(_ write: OwnerWrite) {
        guard state.accepts(write) else { return }
        state.began(write)
        redraw()
        if write == .checkUpdates { announceCheck() }
        Task {
            let result: Result<OwnerReply, ClientError>
            do {
                result = .success(try await client.post(write))
            } catch {
                result = .failure(ClientError.from(error))
            }
            state.finished(write, result)
            redraw()
            if write == .checkUpdates { announceCheck() }
        }
    }

    /// Has VoiceOver say where the check is, while the menu is open: the
    /// lines that change aren't where it is reading.
    private func announceCheck() {
        guard menuIsOpen, let text = MenuModel.checkAnnouncement(state) else { return }
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested, userInfo: [
            .announcement: text, .priority: NSAccessibilityPriorityLevel.high.rawValue,
        ])
    }

    /// Start Service (D9): Starting until the stream opens or 15 s pass. A
    /// failed start shows the CLI's error.
    private func startService(then done: (() -> Void)?) {
        machine.startChosen()
        redraw()
        Task {
            let command = CliCommand.serviceStart
            let outcome = await CliRunner.run(command, program: cli)
            if !outcome.succeeded {
                machine.startFailed()
                redraw()
                Log.event(.commandFailed, code: command.logCode, status: outcome.status.map(Int.init))
                alert("Agent Office couldn't start", outcome.failureDetail(command))
            }
            redraw()
            done?()
        }
    }

    /// Quit Agent Office (D9): asks first; on Quit stops the service and
    /// exits 0, so the LaunchAgent leaves the menu stopped.
    private func confirmQuit() {
        guard !quitting else { return }
        activate()
        let ask = NSAlert()
        ask.messageText = "Quit Agent Office?"
        ask.informativeText = "Agents can't publish pages or get your answers until you open Agent Office again."
        ask.addButton(withTitle: "Quit")
        ask.addButton(withTitle: "Cancel")
        guard ask.runModal() == .alertFirstButtonReturn else { return }
        quitting = true
        Task {
            let command = CliCommand.serviceStop
            let outcome = await CliRunner.run(command, program: cli)
            if outcome.succeeded { exit(0) }
            quitting = false
            Log.event(.commandFailed, code: command.logCode, status: outcome.status.map(Int.init))
            alert("Agent Office couldn't stop", outcome.failureDetail(command))
        }
    }

    private func alert(_ title: String, _ detail: String) {
        activate()
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = title
        alert.informativeText = detail
        alert.runModal()
    }

    private func activate() {
        if #available(macOS 14, *) {
            NSApp.activate()
        } else {
            NSApp.activate(ignoringOtherApps: true)
        }
    }

    // MARK: - Notification clicks (D11)

    private func follow(_ route: ClickRoute) {
        switch route {
        case .openPage(let page): run(MenuAction.openPage(page).command!)
        case .showMenu: openMenu()
        case .nothing: break
        }
    }
}

extension MenuController: UNUserNotificationCenterDelegate {
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler done: @escaping () -> Void
    ) {
        reopenFilter.noteClick()
        let route = ClickRouter.route(
            isDefaultAction: response.actionIdentifier == UNNotificationDefaultActionIdentifier,
            userInfo: response.notification.request.content.userInfo)
        Task { @MainActor in self.follow(route) }
        done()
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        done([.banner, .sound])
    }
}
