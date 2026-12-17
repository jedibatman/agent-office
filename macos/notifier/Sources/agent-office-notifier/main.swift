// The main executable of Agent Office.app (`Contents/MacOS/Agent Office`),
// beside the service and CLI binary `Contents/MacOS/agent-office`, which it
// runs from beside it (AgentOfficeKit's `cliPath`). Its verbs are parsed by
// AgentOfficeKit's `Verb` (Sources/AgentOfficeKit/Verb.swift).
//
//   agent-office-notifier post <page-id> <title>
//   agent-office-notifier post-update <title> <body>
//   agent-office-notifier menu
//   (no arguments)
//
// `post` posts a "Waiting on you" notification for a page, and
// `post-update` an update notice with the title and body it is given and no
// page. Exit codes: 0 posted, 2 bad arguments, 3 notifications are switched
// off for the app, 4 the post failed, 5 no answer within 10 s.
//
// `menu` runs the menu bar app (MenuController.swift), started by its
// LaunchAgent. Exit codes: 0 after Quit, 75 to be started again from a new
// bundle, 1 on a fatal error.
//
// With no arguments the owner opened the app, or clicked a notification
// while no menu runs (`Launcher`, mac-app "Opening the App"): it starts
// Agent Office with `agent-office service start`, then opens the clicked
// page or asks the menu to open, and exits 0; a failed start shows an alert
// and exits 1.

import AgentOfficeKit
import AppKit
import Foundation
// The notification types predate Sendable; the handlers below only read them
// and exit.
@preconcurrency import UserNotifications

let waitLimit: TimeInterval = 10

/// The CLI to open a page with: the app's own `agent-office`, else the one
/// on `~/.local/bin`. It finds its home itself.
func cli() -> String {
    let executable = Bundle.main.executableURL ?? URL(fileURLWithPath: CommandLine.arguments[0])
    return cliPath(executableURL: executable, userHome: FileManager.default.homeDirectoryForCurrentUser)
}

/// The `post` and `post-update` verbs.
final class Poster: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
    let verb: Verb

    init(verb: Verb) { self.verb = verb }

    func applicationWillFinishLaunching(_ notification: Notification) {
        // Set before launching finishes, so a click that launched us is delivered.
        UNUserNotificationCenter.current().delegate = self
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        switch verb {
        case .post(let page, let title):
            post(page: page, title: title)
            // Posting has 10 s; no answer by then is a failure.
            DispatchQueue.main.asyncAfter(deadline: .now() + waitLimit) { exit(5) }
        case .postUpdate(let title, let body):
            postUpdate(title: title, body: body)
            DispatchQueue.main.asyncAfter(deadline: .now() + waitLimit) { exit(5) }
        case .menu, .open:
            exit(1) // Other delegates run these.
        }
    }

    func post(page: String, title: String) {
        let content = UNMutableNotificationContent()
        content.title = "Waiting on you"
        content.body = String(title.prefix(120))
        content.userInfo = ["page": page]
        deliver(content, identifier: "page-\(page)-\(UUID().uuidString)")
    }

    // An update notice: the title and body as given, and no page. A click
    // on it opens the menu (`ClickRouter`, in the menu or a no-argument
    // launch); this process's own handler below opens nothing for it.
    func postUpdate(title: String, body: String) {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        deliver(content, identifier: "update-\(UUID().uuidString)")
    }

    // Asks for permission, posts `content`, and exits with the outcome.
    func deliver(_ content: UNMutableNotificationContent, identifier: String) {
        let center = UNUserNotificationCenter.current()
        center.requestAuthorization(options: [.alert, .sound]) { granted, error in
            guard granted else {
                FileHandle.standardError.write(Data("not allowed: \(String(describing: error))\n".utf8))
                exit(3)
            }
            let request = UNNotificationRequest(identifier: identifier, content: content, trigger: nil)
            center.add(request) { error in
                if let error = error {
                    FileHandle.standardError.write(Data("post failed: \(error)\n".utf8))
                    exit(4)
                }
                exit(0)
            }
        }
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler done: @escaping () -> Void
    ) {
        // A click handed to this short-lived process (D11): only a click on
        // the notification itself opens the page. An update notice has no
        // page, so it opens nothing here.
        if response.actionIdentifier == UNNotificationDefaultActionIdentifier,
            let page = response.notification.request.content.userInfo["page"] as? String,
            isPageId(page)
        {
            let open = Process()
            open.executableURL = URL(fileURLWithPath: cli())
            // After "--": a page id may start with "-", and is never a flag.
            open.arguments = ["open", "--", page]
            do {
                try open.run()
                open.waitUntilExit()
                if open.terminationStatus != 0 {
                    NSLog("agent-office open exited with status %d", open.terminationStatus)
                }
            } catch {
                NSLog("could not run agent-office open: %@", String(describing: error))
            }
        }
        done()
        exit(0)
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        done([.banner, .sound])
    }
}

/// A launch with no arguments (D14, "Opening the App"): an open by the
/// owner, or a notification click while no menu runs.
@MainActor
final class Launcher: NSObject, NSApplicationDelegate {
    private let cli: String
    private var click: ClickRoute?
    private var decided = false
    private var menuReady = false

    init(cli: String) {
        self.cli = cli
        super.init()
    }

    func applicationWillFinishLaunching(_ notification: Notification) {
        // Set before launching finishes, so a click that launched us is
        // delivered. Only a bundled app has a notification center.
        if Bundle.main.bundleIdentifier != nil {
            UNUserNotificationCenter.current().delegate = self
        }
        // Listened for from the start: the menu may come up while
        // `service start` runs.
        DistributedNotificationCenter.default().addObserver(
            self, selector: #selector(menuIsReady(_:)),
            name: Notification.Name(LaunchRouter.readyNotification), object: nil,
            suspensionBehavior: .deliverImmediately)
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let isDefault = notification.userInfo?[NSApplication.launchIsDefaultUserInfoKey] as? Bool
        if LaunchRouter.waitsForClick(isDefaultLaunch: isDefault) {
            // Maybe a click: give it up to 2 s to be handed over.
            Task {
                try? await Task.sleep(for: .seconds(LaunchRouter.clickWait))
                decide()
            }
        } else {
            decide()
        }
    }

    @objc private func menuIsReady(_ notification: Notification) {
        menuReady = true
    }

    fileprivate func clicked(_ route: ClickRoute) {
        guard !decided else { return }
        click = route
        decide()
    }

    private func decide() {
        guard !decided else { return }
        decided = true
        let trigger = LaunchRouter.trigger(click: click)
        Task {
            let start = LaunchRouter.startCommand
            let started = await CliRunner.run(start, program: cli)
            switch LaunchRouter.route(trigger, startSucceeded: started.succeeded) {
            case .alertAndExit:
                Log.event(.commandFailed, code: start.logCode, status: started.status.map(Int.init))
                failed(started.failureDetail(start))
            case .openPage(let page):
                let open = MenuAction.openPage(page).command!
                let opened = await CliRunner.run(open, program: cli)
                if !opened.succeeded {
                    Log.event(.commandFailed, code: open.logCode, status: opened.status.map(Int.init))
                }
            case .showMenu:
                let deadline = Date() + LaunchRouter.readyWait
                while !menuReady && Date() < deadline {
                    try? await Task.sleep(for: .milliseconds(100))
                }
                DistributedNotificationCenter.default().postNotificationName(
                    Notification.Name(LaunchRouter.showNotification), object: nil, userInfo: nil,
                    deliverImmediately: true)
                // A moment for the notification to leave before the process does.
                try? await Task.sleep(for: .milliseconds(200))
            case .finish:
                break
            }
            exit(LaunchRouter.route(trigger, startSucceeded: started.succeeded).exitCode)
        }
    }

    /// The start failed: say why, then exit 1.
    private func failed(_ detail: String) {
        if #available(macOS 14, *) {
            NSApp.activate()
        } else {
            NSApp.activate(ignoringOtherApps: true)
        }
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = "Agent Office couldn't start"
        alert.informativeText = detail
        alert.runModal()
    }
}

extension Launcher: UNUserNotificationCenterDelegate {
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler done: @escaping () -> Void
    ) {
        let route = ClickRouter.route(
            isDefaultAction: response.actionIdentifier == UNNotificationDefaultActionIdentifier,
            userInfo: response.notification.request.content.userInfo)
        Task { @MainActor in self.clicked(route) }
        done()
    }
}

let verb: Verb
switch Verb.parse(Array(CommandLine.arguments.dropFirst())) {
case .success(let parsed): verb = parsed
case .failure:
    FileHandle.standardError.write(Data(UsageError.text.utf8))
    exit(UsageError.exitCode)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
// Held here: the application keeps only a weak reference to its delegate.
let delegate: NSApplicationDelegate
switch verb {
case .menu:
    guard let home = try? Home.resolve() else {
        Log.event(.fatal, code: .noHome)
        exit(1)
    }
    delegate = MenuController(home: home, cli: cli())
case .open:
    delegate = Launcher(cli: cli())
case .post, .postUpdate:
    delegate = Poster(verb: verb)
}
app.delegate = delegate
app.run()
