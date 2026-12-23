// The menu, built from `MenuState` (D7): pure, so the app only turns the
// entries into `NSMenuItem`s on every change. In order: a header naming the
// version and state; when Not Running, Start Service; otherwise the Waiting
// on You section, the Updates section and Unattended Reopen; and always Quit
// Agent Office. Sections are set apart by separators.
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

    public var role: Role
    /// Plain text: set as the item's title, never parsed.
    public var title: String
    /// A second line under the title (the Last Install line's outcome).
    public var subtitle: String?
    /// A second column (a page's age, when Check Now last checked).
    public var detail: String?
    public var action: MenuAction?
    public var isEnabled: Bool
    /// Drawn with a check mark (a radio item's current choice, a setting on).
    public var isChecked: Bool
    /// Drawn in the caution colour.
    public var isCaution: Bool
    /// The key with ⌘ that chooses it.
    public var keyEquivalent: String?
    public var submenu: [MenuEntry]?

    public init(
        role: Role, title: String = "", subtitle: String? = nil, detail: String? = nil, action: MenuAction? = nil,
        isEnabled: Bool = true, isChecked: Bool = false, isCaution: Bool = false, keyEquivalent: String? = nil,
        submenu: [MenuEntry]? = nil
    ) {
        self.role = role
        self.title = title
        self.subtitle = subtitle
        self.detail = detail
        self.action = action
        self.isEnabled = isEnabled
        self.isChecked = isChecked
        self.isCaution = isCaution
        self.keyEquivalent = keyEquivalent
        self.submenu = submenu
    }

    public static let separator = MenuEntry(role: .separator, isEnabled: false)

    static func heading(_ title: String) -> MenuEntry {
        MenuEntry(role: .heading, title: title, isEnabled: false)
    }

    static func text(_ title: String, subtitle: String? = nil, caution: Bool = false) -> MenuEntry {
        MenuEntry(role: .text, title: title, subtitle: subtitle, isEnabled: false, isCaution: caution)
    }

    static func item(
        _ title: String, _ action: MenuAction?, detail: String? = nil, enabled: Bool = true, checked: Bool = false
    ) -> MenuEntry {
        MenuEntry(role: .item, title: title, detail: detail, action: action, isEnabled: enabled, isChecked: checked)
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

/// The status line for a refused Install Now (D7), by the refusal's code.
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
        var sections: [[MenuEntry]] = [[.heading(header(state))]]
        if state.service == .notRunning {
            sections.append([.item("Start Service", .startService)])
        } else {
            if let waiting = state.waiting { sections.append(waitingSection(waiting, now: now)) }
            if let updates = state.updates { sections.append(updatesSection(updates, state: state, now: now)) }
            if let on = state.unattended {
                let pending = state.pendingUnattended
                sections.append([
                    .item(pending ? confirmTitle : "Unattended Reopen", .setUnattended(!on), enabled: !pending, checked: on)
                ])
            }
        }
        sections.append([MenuEntry(role: .item, title: "Quit Agent Office", action: .quit, keyEquivalent: "q")])
        return Array(sections.joined(separator: [MenuEntry.separator]))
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
        var entries: [MenuEntry] = [.heading("Waiting on You (\(waiting.count))")]
        let newest = waiting.sorted { ($0.updatedMs, $1.id) > ($1.updatedMs, $0.id) }.prefix(waitingLimit)
        for page in newest {
            // A title that cleans to nothing shows the page id.
            let title = cleanTitle(page.title)
            entries.append(.item(title.isEmpty ? page.id : title, .openPage(page.id), detail: RelativeTime.age(ms: page.updatedMs, now: now)))
        }
        entries.append(waiting.isEmpty ? .text("Nothing Waiting") : .item("Open Waiting on You…", .openWaiting))
        entries.append(.item("Open All Pages…", .openAll))
        return entries
    }

    static func updatesSection(_ updates: UpdatesView, state: MenuState, now: Date) -> [MenuEntry] {
        let installing = updates.installing != nil
        var entries: [MenuEntry] = [.heading("Updates")]

        if let to = updates.installing?.to {
            entries.append(.text("Installing \(cleanLine(to))…"))
        } else if let code = state.installRefusal, updates.available {
            entries.append(.text(installRefusalText(code: code, version: updates.latest.map { cleanLine($0.version) })))
        } else if updates.available, let latest = updates.latest {
            entries.append(.text("\(cleanLine(latest.version)) is available", caution: true))
        } else if let error = updates.lastError {
            entries.append(.text("Couldn't check: \(cleanTitle(error.detail, limit: checkDetailLimit))"))
        } else {
            entries.append(.text("Up To Date"))
        }

        if updates.available && !installing {
            entries.append(.item("Install Now", .installNow))
        }
        let checked = updates.lastCheckMs.map { "Checked \(RelativeTime.ago(ms: $0, now: now))" }
        entries.append(.item("Check Now", .checkNow, detail: checked, enabled: !installing))

        let last = LastInstallText(updates.lastInstall, running: updates.version, now: now)
        entries.append(.text(last.first, subtitle: last.second))
        if updates.plistOutdated {
            entries.append(.text("Run agent-office service install to finish updating"))
        }

        let modes: [(UpdateMode, String)] = [(.off, "Off"), (.notify, "Notify"), (.auto, "Install Automatically")]
        let modeItems: [MenuEntry] = modes.map { mode, title in
            let pending = mode == .auto && state.pendingAuto
            return .item(pending ? confirmTitle : title, .setMode(mode), enabled: !pending, checked: updates.mode == mode)
        }
        let channels: [(UpdateChannel, String)] = [(.stable, "Stable"), (.prerelease, "Prerelease")]
        let channelItems: [MenuEntry] = channels.map { channel, title in
            .item(title, .setChannel(channel), checked: updates.channel == channel)
        }
        entries.append(MenuEntry(role: .item, title: "Updates", isEnabled: !installing, submenu: modeItems))
        entries.append(MenuEntry(role: .item, title: "Channel", isEnabled: !installing, submenu: channelItems))
        return entries
    }
}
