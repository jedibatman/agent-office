// The agent-office notifier: posts "Waiting on you" notifications and, when
// one is clicked, opens its page with `agent-office open <page-id>`. It also
// posts update notices with the title and body it is given; those carry no
// page, so a click on one opens nothing.
//
//   agent-office-notifier post <page-id> <title>
//   agent-office-notifier post-update <title> <body>
//
// Exit codes: 0 posted, 2 bad arguments (any first argument but `post` or
// `post-update`), 3 notifications are switched off for the helper, 4 the
// post failed, 5 no answer within 10 s.
//
// Launched by a click (no arguments), it waits up to 10 s for the click to
// be handed over, opens the page, and exits.

import AppKit
import Foundation
import UserNotifications

let waitLimit: TimeInterval = 10
let usage = """
    usage: agent-office-notifier post <page-id> <title>
           agent-office-notifier post-update <title> <body>

    """

func failUsage() -> Never {
    FileHandle.standardError.write(Data(usage.utf8))
    exit(2)
}

func isPageId(_ s: String) -> Bool {
    guard (1...64).contains(s.count) else { return false }
    return s.unicodeScalars.allSatisfy { ("a"..."z").contains($0) || ("0"..."9").contains($0) || $0 == "-" }
}

/// The CLI to open a page with, and the service home to give it:
/// `<bundle's parent>/bin/agent-office` when it is executable (the installed
/// layout, where the bundle's parent is the home), else
/// `~/.local/bin/agent-office` with no home given (it finds its own).
func cli() -> (path: String, home: String?) {
    let parent = Bundle.main.bundleURL.deletingLastPathComponent()
    let installed = parent.appendingPathComponent("bin/agent-office").path
    if FileManager.default.isExecutableFile(atPath: installed) { return (installed, parent.path) }
    let fallback = FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent(".local/bin/agent-office").path
    return (fallback, nil)
}

final class Delegate: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
    let args: [String]

    init(args: [String]) { self.args = args }

    func applicationWillFinishLaunching(_ notification: Notification) {
        // Set before launching finishes, so a click that launched us is delivered.
        UNUserNotificationCenter.current().delegate = self
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let first = args.first, first != "post", first != "post-update", !first.hasPrefix("-psn_") {
            failUsage()
        }
        if args.first == "post" {
            guard args.count == 3 && isPageId(args[1]) else { failUsage() }
            post(page: args[1], title: args[2])
            // Posting has 10 s; no answer by then is a failure.
            DispatchQueue.main.asyncAfter(deadline: .now() + waitLimit) { exit(5) }
            return
        }
        if args.first == "post-update" {
            guard args.count == 3 && !args[1].isEmpty else { failUsage() }
            postUpdate(title: args[1], body: args[2])
            DispatchQueue.main.asyncAfter(deadline: .now() + waitLimit) { exit(5) }
            return
        }
        // Launched for a click: wait for it to be handed over, at most 10 s.
        DispatchQueue.main.asyncAfter(deadline: .now() + waitLimit) { exit(0) }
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
            let (path, home) = cli()
            let open = Process()
            open.executableURL = URL(fileURLWithPath: path)
            open.arguments = ["open", page]
            if let home = home {
                // The installed CLI opens the page of the home it sits in,
                // even one set by AGENT_OFFICE_HOME at install.
                var env = ProcessInfo.processInfo.environment
                env["AGENT_OFFICE_HOME"] = home
                open.environment = env
            }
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

let app = NSApplication.shared
let delegate = Delegate(args: Array(CommandLine.arguments.dropFirst()))
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
