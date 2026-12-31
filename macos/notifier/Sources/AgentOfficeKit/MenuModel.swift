// The menu, built from `MenuState` (D7): pure, so the app only turns the
// entries into `NSMenuItem`s on every change. In order: a header naming the
// version and state; when Not Running, Start Service; otherwise the Waiting
// on You section, the Updates section, and Keep Questions on Pages with
// Unattended Reopen; and always Quit Agent Office. Sections are set apart by
// separators.
import Foundation

/// One menu item.
public struct MenuEntry: Equatable, Sendable {
    public enum Role: Equatable, Sendable {
        /// A disabled line drawn as a section header.
        case heading
        /// A disabled line of text.
        case text
        /// An item the owner can choose (it may be disabled for now).
        case item
        case separator
    }

    /// What the entry is, unique in its menu and the same while its words
    /// change, so an open menu is edited in place (keep-menu-open-on-check D7).
    public var id: String
    public var role: Role
    /// Plain text: set as the item's title, never parsed.
    public var title: String
    /// A second line under the title (the Last Install line's outcome).
    public var subtitle: String?
    /// A second column (a page's age, what Check Now is doing or when it
    /// last checked).
    public var detail: String?
    public var action: MenuAction?
    public var isEnabled: Bool
    /// Drawn with a check mark (a radio item's current choice, a setting on).
    public var isChecked: Bool
    /// The key with ⌘ that chooses it.
    public var keyEquivalent: String?
    public var submenu: [MenuEntry]?

    public init(
        id: String, role: Role, title: String = "", subtitle: String? = nil, detail: String? = nil,
        action: MenuAction? = nil, isEnabled: Bool = true, isChecked: Bool = false, keyEquivalent: String? = nil,
        submenu: [MenuEntry]? = nil
    ) {
        self.id = id
        self.role = role
        self.title = title
        self.subtitle = subtitle
        self.detail = detail
        self.action = action
        self.isEnabled = isEnabled
        self.isChecked = isChecked
        self.keyEquivalent = keyEquivalent
        self.submenu = submenu
    }

    /// The id of Check Now, which the app draws itself (D1).
    public static let checkNowId = "check"

    /// The separator in front of the entry with this id.
    static func separator(before id: String) -> MenuEntry {
        MenuEntry(id: "before:\(id)", role: .separator, isEnabled: false)
    }

    static func heading(_ id: String, _ title: String) -> MenuEntry {
        MenuEntry(id: id, role: .heading, title: title, isEnabled: false)
    }

    static func text(_ id: String, _ title: String, subtitle: String? = nil) -> MenuEntry {
        MenuEntry(id: id, role: .text, title: title, subtitle: subtitle, isEnabled: false)
    }

    static func item(
        _ id: String, _ title: String, _ action: MenuAction?, detail: String? = nil, enabled: Bool = true,
        checked: Bool = false
    ) -> MenuEntry {
        MenuEntry(id: id, role: .item, title: title, detail: detail, action: action, isEnabled: enabled, isChecked: checked)
    }
}

/// A command the menu runs with the `agent-office` CLI (`cliPath`): its
/// arguments, each one argv item with no shell, and its time limit in
/// seconds (D9, Planner's Calls).
public struct CliCommand: Equatable, Sendable {
    public let arguments: [String]
    public let limit: TimeInterval

    public init(arguments: [String], limit: TimeInterval) {
        self.arguments = arguments
        self.limit = limit
    }

    public static let serviceStart = CliCommand(arguments: ["service", "start"], limit: 30)
    public static let serviceStop = CliCommand(arguments: ["service", "stop"], limit: 10)
    public static let serviceStatus = CliCommand(arguments: ["service", "status"], limit: 10)

    static func open(_ arguments: String...) -> CliCommand {
        CliCommand(arguments: ["open"] + arguments, limit: 30)
    }
}

/// What choosing an entry does: a CLI command, a write on the Owner
/// Channel, or Quit.
public enum MenuAction: Equatable, Sendable {
    case openPage(String)
    case openWaiting
    case openAll
    case startService
    case installNow
    case checkNow
    case setMode(UpdateMode)
    case setChannel(UpdateChannel)
    case setUnattended(Bool)
    case setAskOnPages(Bool)
    /// Asks first in an alert, then runs `CliCommand.serviceStop` (D9).
    case quit

    /// The command it runs, if it runs one.
    public var command: CliCommand? {
        switch self {
        // After "--", so an agent-written id that starts with "-" is the
        // page id, never a flag.
        case .openPage(let page): return .open("--", page)
        case .openWaiting: return .open("--waiting")
        case .openAll: return .open()
        case .startService: return .serviceStart
        default: return nil
        }
    }

    /// The write it sends, if it sends one.
    public var write: OwnerWrite? {
        switch self {
        case .installNow: return .installUpdate
        case .checkNow: return .checkUpdates
        case .setMode(let mode): return .updateMode(mode)
        case .setChannel(let channel): return .updateChannel(channel)
        case .setUnattended(let on): return .unattended(on: on)
        case .setAskOnPages(let on): return .askOnPages(on: on)
        default: return nil
        }
    }
}

/// The status item: its title (the waiting count), its accessibility label,
/// and whether the icon is greyed.
public struct IconModel: Equatable, Sendable {
    public let title: String
    public let accessibilityLabel: String
    public let appearsDisabled: Bool

    public init(_ state: MenuState) {
        if state.service == .notRunning {
            title = ""
            accessibilityLabel = "Agent Office, not running"
            appearsDisabled = true
        } else {
            let count = state.waiting?.count ?? 0
            title = count == 0 ? "" : count > 99 ? "99+" : String(count)
            accessibilityLabel = "Agent Office, \(count) waiting"
            appearsDisabled = false
        }
    }
}

/// Short relative times: a page's age ("Now", "4m", "1h", "2d", rounded
/// down) and how long ago something happened ("Just Now", "4m Ago"). Labels,
/// so in Title Case (keep-menu-open-on-check D3).
public enum RelativeTime {
    public static func age(ms: Int64, now: Date) -> String {
        let seconds = max(0, (Int64(now.timeIntervalSince1970 * 1000) - ms) / 1000)
        switch seconds {
        case ..<60: return "Now"
        case ..<3600: return "\(seconds / 60)m"
        case ..<86_400: return "\(seconds / 3600)h"
        default: return "\(seconds / 86_400)d"
        }
    }

    public static func ago(ms: Int64, now: Date) -> String {
        let age = age(ms: ms, now: now)
        return age == "Now" ? "Just Now" : "\(age) Ago"
    }
}

/// Why an install was refused (D7), by the refusal's code: the line under
/// "Install <version>".
public func installRefusalText(code: String, version: String?) -> String {
    switch code {
    case "run_open": return "An unattended run is open; try again when it ends."
    case "update_running": return "Another install is running."
    default: return "Install of \(version ?? "the update") stopped (\(code))."
    }
}

public enum MenuModel {
    /// The most waiting pages listed.
    public static let waitingLimit = 5
    public static let confirmTitle = "Confirm on Your Mac…"
    /// The longest check error detail shown, in characters, "…" included.
    public static let checkDetailLimit = 80

    public static func build(_ state: MenuState, now: Date) -> [MenuEntry] {
        var sections: [[MenuEntry]] = [[.heading("header", header(state))]]
        if state.service == .notRunning {
            sections.append([.item("start", "Start Service", .startService)])
        } else {
            if let waiting = state.waiting { sections.append(waitingSection(waiting, now: now)) }
            if let updates = state.updates { sections.append(updatesSection(updates, state: state, now: now)) }
            let settings = settingsSection(state)
            if !settings.isEmpty { sections.append(settings) }
        }
        sections.append([MenuEntry(id: "quit", role: .item, title: "Quit Agent Office", action: .quit, keyEquivalent: "q")])
        return sections.enumerated().flatMap { index, section in
            index == 0 ? section : [.separator(before: section[0].id)] + section
        }
    }

    static func header(_ state: MenuState) -> String {
        let version = state.version.map(cleanLine).flatMap { $0.isEmpty ? nil : " \($0)" } ?? ""
        let status: String
        switch state.service {
        case .running: status = "Running"
        case .reconnecting: status = "Running · Reconnecting…"
        case .restarting: status = "Restarting…"
        case .starting: status = "Starting…"
        case .notRunning: status = "Not Running"
        }
        return "Agent Office\(version) · \(status)"
    }

    static func waitingSection(_ waiting: [WaitingPage], now: Date) -> [MenuEntry] {
        var entries: [MenuEntry] = [.heading("waiting", "Waiting on You (\(waiting.count))")]
        let newest = waiting.sorted { ($0.updatedMs, $1.id) > ($1.updatedMs, $0.id) }.prefix(waitingLimit)
        for page in newest {
            // A title that cleans to nothing shows the page id.
            let title = cleanTitle(page.title)
            entries.append(.item(
                "page:\(page.id)", title.isEmpty ? page.id : title, .openPage(page.id),
                detail: RelativeTime.age(ms: page.updatedMs, now: now)))
        }
        entries.append(waiting.isEmpty ? .text("waiting.none", "Nothing Waiting") : .item("waiting.open", "Open Waiting on You…", .openWaiting))
        entries.append(.item("pages.open", "Open All Pages…", .openAll))
        return entries
    }

    /// The Updates section (keep-menu-open-on-check D2): Check Now, then one
    /// line with the outcome, which becomes the item that installs an
    /// update; under that item, a line for what went wrong, if anything did.
    static func updatesSection(_ updates: UpdatesView, state: MenuState, now: Date) -> [MenuEntry] {
        let installing = updates.installing != nil
        let failure = checkFailure(state).map { "Couldn't check: \($0)" }
        var entries: [MenuEntry] = [.heading("updates", "Updates")]
        entries.append(.item(
            MenuEntry.checkNowId, checkNowTitle, .checkNow, detail: checkBadge(updates, state: state, now: now),
            enabled: !installing))

        if let to = updates.installing?.to {
            entries.append(.text("outcome", "Installing \(cleanLine(to))…"))
        } else if updates.available {
            let version = updates.latest.map { cleanLine($0.version) }.flatMap { $0.isEmpty ? nil : $0 }
            entries.append(.item("outcome", "Install \(version ?? "Update")", .installNow))
            let refusal = state.installRefusal.map { installRefusalText(code: $0, version: version) }
            if let note = refusal ?? failure { entries.append(.text("note", note)) }
        } else {
            entries.append(.text("outcome", failure ?? "Up To Date"))
        }

        let last = LastInstallText(updates.lastInstall, running: updates.version, now: now)
        entries.append(.text("last-install", last.first, subtitle: last.second))
        if updates.plistOutdated {
            entries.append(.text("plist", "Run agent-office service install to finish updating"))
        }

        let modes: [(UpdateMode, String)] = [(.off, "Off"), (.notify, "Notify"), (.auto, "Install Automatically")]
        let modeItems: [MenuEntry] = modes.map { mode, title in
            let pending = mode == .auto && state.pendingAuto
            return .item(
                "mode.\(mode.rawValue)", pending ? confirmTitle : title, .setMode(mode), enabled: !pending,
                checked: updates.mode == mode)
        }
        let channels: [(UpdateChannel, String)] = [(.stable, "Stable"), (.prerelease, "Prerelease")]
        let channelItems: [MenuEntry] = channels.map { channel, title in
            .item("channel.\(channel.rawValue)", title, .setChannel(channel), checked: updates.channel == channel)
        }
        entries.append(MenuEntry(id: "mode", role: .item, title: "Updates", isEnabled: !installing, submenu: modeItems))
        entries.append(MenuEntry(id: "channel", role: .item, title: "Channel", isEnabled: !installing, submenu: channelItems))
        return entries
    }

    /// The two settings, each left out until a read names it. Only Unattended
    /// Reopen waits on the service's dialog.
    static func settingsSection(_ state: MenuState) -> [MenuEntry] {
        var entries: [MenuEntry] = []
        if let on = state.askOnPages {
            entries.append(.item("ask-on-pages", "Keep Questions on Pages", .setAskOnPages(!on), checked: on))
        }
        if let on = state.unattended {
            let pending = state.pendingUnattended
            entries.append(.item(
                "unattended", pending ? confirmTitle : "Unattended Reopen", .setUnattended(!on), enabled: !pending,
                checked: on))
        }
        return entries
    }

    /// Why the last check failed: the menu's own request, which is the
    /// newer, else the error the service recorded.
    static func checkFailure(_ state: MenuState) -> String? {
        state.checkFailure?.reason ?? state.updates?.lastError.map { cleanTitle($0.detail, limit: checkDetailLimit) }
    }

    /// What Check Now shows beside its title (D6).
    static func checkBadge(_ updates: UpdatesView, state: MenuState, now: Date) -> String? {
        if state.pendingCheck && updates.installing == nil { return "Checking…" }
        if checkFailure(state) != nil { return "Check Failed" }
        return updates.lastCheckMs.map { "Checked \(RelativeTime.ago(ms: $0, now: now))" }
    }

    public static let checkNowTitle = "Check Now"

    /// Check Now is made wide enough for these, so the menu keeps its width
    /// while they change (D7).
    public static let checkBadgeSamples = ["Checking…", "Check Failed", "Checked Just Now", "Checked 59m Ago"]

    /// What VoiceOver says about a check started from the menu, for the state
    /// now (D8): sentences, spoken. A failure comes before a version known
    /// from before. Nil when the service is down or nothing is known, where
    /// there is nothing true to say.
    public static func checkAnnouncement(_ state: MenuState) -> String? {
        guard state.service.answers, let updates = state.updates else { return nil }
        if let to = updates.installing?.to { return "Installing \(cleanLine(to))" }
        if state.pendingCheck { return "Checking for updates" }
        if let reason = checkFailure(state) { return "Couldn't check: \(reason)" }
        guard updates.available else { return "Up to date" }
        let version = updates.latest.map { cleanLine($0.version) }.flatMap { $0.isEmpty ? nil : $0 }
        return "\(version ?? "An update") is available"
    }
}
