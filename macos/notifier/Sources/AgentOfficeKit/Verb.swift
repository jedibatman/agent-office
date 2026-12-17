// The verbs the app's executable takes, parsed from its arguments (after the
// program name).

/// What the executable was started to do.
public enum Verb: Equatable, Sendable {
    /// Post a "Waiting on you" notification for a page.
    case post(page: String, title: String)
    /// Post an update notice with the given title and body, and no page.
    case postUpdate(title: String, body: String)
    /// Run as the menu bar app.
    case menu
    /// Started with no verb: by a click on a notification, or opened by the
    /// owner (macOS may add a `-psn_` argument).
    case open

    public static func parse(_ args: [String]) -> Result<Verb, UsageError> {
        guard let first = args.first else { return .success(.open) }
        switch first {
        case "post" where args.count == 3 && isPageId(args[1]):
            return .success(.post(page: args[1], title: args[2]))
        case "post-update" where args.count == 3 && !args[1].isEmpty:
            return .success(.postUpdate(title: args[1], body: args[2]))
        case "menu" where args.count == 1:
            return .success(.menu)
        case _ where first.hasPrefix("-psn_"):
            return .success(.open)
        default:
            return .failure(UsageError())
        }
    }
}

/// Arguments the executable doesn't take: print `text` and exit `exitCode`.
public struct UsageError: Error, Equatable, Sendable {
    public static let exitCode: Int32 = 2
    public static let text = """
        usage: agent-office-notifier post <page-id> <title>
               agent-office-notifier post-update <title> <body>
               agent-office-notifier menu

        """

    public init() {}
}

/// A page id: 1 to 64 characters of `a`–`z`, `0`–`9` and `-`.
public func isPageId(_ s: String) -> Bool {
    guard (1...64).contains(s.count) else { return false }
    return s.unicodeScalars.allSatisfy { ("a"..."z").contains($0) || ("0"..."9").contains($0) || $0 == "-" }
}
