// A launch with no arguments (D14, mac-app "Opening the App"): the owner
// opened Agent Office (Spotlight, Finder, the Dock), or clicked a
// notification while no menu runs. Either way it first runs
// `agent-office service start`; then it opens the clicked page, or asks the
// menu to open itself (`showNotification`, posted once the menu has sent
// `readyNotification` or `readyWait` has passed), and exits 0. A failed
// start shows an alert and exits 1.
import Foundation

/// What started the launch.
public enum LaunchTrigger: Equatable, Sendable {
    /// The owner opened the app.
    case open
    /// A notification click, routed by `ClickRouter`.
    case click(ClickRoute)
}

/// What the launch does after `agent-office service start`.
public enum LaunchOutcome: Equatable, Sendable {
    /// Ask the menu to open itself, then exit.
    case showMenu
    /// Run `agent-office open -- <page-id>`, then exit.
    case openPage(String)
    /// Nothing more (a click that asks for nothing): exit.
    case finish
    /// The start failed: show an alert with its detail, then exit 1.
    case alertAndExit

    /// The exit code once it is done.
    public var exitCode: Int32 { self == .alertAndExit ? 1 : 0 }
}

public enum LaunchRouter {
    /// How long a launch that may be a click waits for the click.
    public static let clickWait: TimeInterval = 2
    /// How long it waits for the menu to say it is ready.
    public static let readyWait: TimeInterval = 5
    /// The distributed notification that asks the running menu to open.
    public static let showNotification = "local.agent-office.menu.show"
    /// The distributed notification the menu posts once its item is drawn.
    public static let readyNotification = "local.agent-office.menu.ready"
    /// Run first, on every no-argument launch.
    public static let startCommand = CliCommand.serviceStart

    /// Whether to wait up to `clickWait` for a click before deciding:
    /// `isDefaultLaunch` is `NSApplicationLaunchIsDefaultLaunchKey`, true
    /// for an open. Missing or false, a click may be on its way.
    public static func waitsForClick(isDefaultLaunch: Bool?) -> Bool {
        isDefaultLaunch != true
    }

    /// The trigger: the click that arrived, else an open.
    public static func trigger(click: ClickRoute?) -> LaunchTrigger {
        click.map(LaunchTrigger.click) ?? .open
    }

    /// What to do once `startCommand` has run.
    public static func route(_ trigger: LaunchTrigger, startSucceeded: Bool) -> LaunchOutcome {
        guard startSucceeded else { return .alertAndExit }
        switch trigger {
        case .open, .click(.showMenu): return .showMenu
        case .click(.openPage(let page)): return .openPage(page)
        case .click(.nothing): return .finish
        }
    }
}
