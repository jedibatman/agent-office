// The main executable of Agent Office.app (`Contents/MacOS/Agent Office`),
// beside the service and CLI binary `Contents/MacOS/agent-office`: it posts
// "Waiting on you" notifications and, when one is clicked, opens its page
// with `agent-office open -- <page-id>`, run from beside it (AgentOfficeKit's
// `cliPath`). It also posts update notices with the title and body it is
// given; those carry no page, so a click on one opens nothing. Its verbs are
// parsed by AgentOfficeKit's `Verb` (Sources/AgentOfficeKit/Verb.swift).
//
//   agent-office-notifier post <page-id> <title>
//   agent-office-notifier post-update <title> <body>
//   agent-office-notifier menu
//
// `menu` will run the menu bar app; until that is built it exits 1.
//
// Exit codes: 0 posted, 1 `menu` (not built yet), 2 bad arguments, 3
// notifications are switched off for the helper, 4 the post failed, 5 no
// answer within 10 s.
//
// Launched by a click (no arguments), it waits up to 10 s for the click to
// be handed over, opens the page, and exits.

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

final class Delegate: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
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
        case .menu:
            exit(1) // Handled before AppKit starts.
        case .open:
            // Launched for a click: wait for it to be handed over, at most 10 s.
            DispatchQueue.main.asyncAfter(deadline: .now() + waitLimit) { exit(0) }
        }
    }

    func post(page: String, title: String) {
        let content = UNMutableNotificationContent()
        content.title = "Waiting on you"
        content.body = String(title.prefix(120))
        content.userInfo = ["page": page]
        deliver(content, identifier: "page-\(page)-\(UUID().uuidString)")
    }

    // An update notice: the title and body as given, and no page, so the
    // click handler opens nothing for it.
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
        // Only a click on the notification itself opens the page. An update
        // notice has no page, so its click opens nothing.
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

let verb: Verb
switch Verb.parse(Array(CommandLine.arguments.dropFirst())) {
case .success(.menu):
    // Until group 7 builds the menu, exit before AppKit starts.
    FileHandle.standardError.write(Data("menu not built yet\n".utf8))
    exit(1)
case .success(let parsed): verb = parsed
case .failure:
    FileHandle.standardError.write(Data(UsageError.text.utf8))
    exit(UsageError.exitCode)
}

let app = NSApplication.shared
let delegate = Delegate(verb: verb)
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
