// The menu's log lines (status-menu, "Menu Logs Hold No Page Text"). A line
// is a time, an event name, an optional code and an optional status number.
// No entry point takes free text, so a page title, page data, a pairing
// code, a session token or the socket token can't be logged by mistake.
import Foundation

/// What happened, by name.
public enum LogEvent: String, CaseIterable, Sendable {
    case paired = "paired"
    case pairFailed = "pair_failed"
    case requestFailed = "request_failed"
    case streamOpened = "stream_opened"
    case streamEnded = "stream_ended"
    case readFailed = "read_failed"
    /// A CLI command the app ran failed; the code names the command.
    case commandFailed = "command_failed"
    /// The menu exits to be started again from the new bundle (D12).
    case relaunch = "relaunch"
    /// The menu can't run (no home); it exits 1.
    case fatal = "fatal"
    /// A quit other than the menu's own Quit; it exits 1 so its LaunchAgent
    /// starts it again.
    case quitElsewhere = "quit_elsewhere"
}

/// A code in a log line: 1 to 40 characters of `a`–`z` and `_`, such as the
/// service's error codes. Anything else is refused.
public struct LogCode: Equatable, Sendable {
    public let rawValue: String

    public init?(_ raw: String) {
        guard (1...40).contains(raw.utf8.count),
              raw.utf8.allSatisfy({ ($0 >= UInt8(ascii: "a") && $0 <= UInt8(ascii: "z")) || $0 == UInt8(ascii: "_") })
        else { return nil }
        rawValue = raw
    }

    private init(known: String) { rawValue = known }

    public static let unauthorized = LogCode(known: "unauthorized")
    public static let timedOut = LogCode(known: "timed_out")
    public static let unreachable = LogCode(known: "unreachable")
    public static let noService = LogCode(known: "no_service")
    public static let noHome = LogCode(known: "no_home")
    public static let badReply = LogCode(known: "bad_reply")
    /// A refusal whose code isn't a log code.
    public static let refused = LogCode(known: "refused")
}

public enum Log {
    /// Writes one line to standard error (the menu's LaunchAgent sends it to
    /// `menu.log`).
    public static func event(_ name: LogEvent, code: LogCode? = nil, status: Int? = nil) {
        var line = "\(timestamp()) event=\(name.rawValue)"
        if let code { line += " code=\(code.rawValue)" }
        if let status { line += " status=\(status)" }
        sinkBox.write(line)
    }

    /// Where lines go instead of standard error; `nil` puts it back. For
    /// tests.
    static func setSink(_ sink: (@Sendable (String) -> Void)?) {
        sinkBox.set(sink)
    }

    private static let sinkBox = Sink()

    private static func timestamp() -> String {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return formatter.string(from: Date())
    }
}

private final class Sink: @unchecked Sendable {
    private let lock = NSLock()
    private var sink: (@Sendable (String) -> Void)?

    func set(_ sink: (@Sendable (String) -> Void)?) {
        lock.lock()
        defer { lock.unlock() }
        self.sink = sink
    }

    func write(_ line: String) {
        lock.lock()
        let sink = self.sink
        lock.unlock()
        if let sink {
            sink(line)
        } else {
            FileHandle.standardError.write(Data((line + "\n").utf8))
        }
    }
}
