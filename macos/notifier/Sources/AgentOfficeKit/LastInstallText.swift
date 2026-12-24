// The Last Install line in the menu's Updates section, in the words the
// owner set for it (add-self-update D6), its lead-in in Title Case
// (keep-menu-open-on-check D3): "Last Install: None Yet", or
// "Last Install, <relative time>: " then the outcome's text.
import Foundation

/// How the last install ended, as `GET /api/updates` reports it
/// (`last_install`). `to` is null only when no version was known.
public struct LastInstall: Equatable, Sendable, Decodable {
    public let from: String
    public let to: String?
    public let outcome: String
    public let ms: Int64

    public init(from: String, to: String?, outcome: String, ms: Int64) {
        self.from = from
        self.to = to
        self.outcome = outcome
        self.ms = ms
    }
}

/// The line, in two parts: `first` ("Last Install: None Yet", or
/// "Last Install, 5m Ago:") and `second`, the outcome's text, when there
/// was an install.
public struct LastInstallText: Equatable, Sendable {
    public let first: String
    public let second: String?

    /// `running` is the running version (`{version}` in the wording).
    public init(_ install: LastInstall?, running: String, now: Date) {
        guard let install else {
            first = "Last Install: None Yet"
            second = nil
            return
        }
        first = "Last Install, \(RelativeTime.ago(ms: install.ms, now: now)):"
        second = Self.outcome(install, running: running)
    }

    /// The whole line.
    public var text: String { second.map { "\(first) \($0)" } ?? first }

    /// The plain words for a failed download check (`{why}`).
    static let why: [String: String] = [
        "checksum_mismatch": "the download didn't match its checksum",
        "bad_archive": "the archive held unexpected files",
        "signature_mismatch": "its code signature didn't match",
        "wrong_version": "it reported a different version",
        "bad_signature": "the update list's signature didn't check out",
    ]

    /// The outcome's text. `{to}` reads "the update" when `to` is null,
    /// with a capital when it starts the sentence. A code that isn't shaped
    /// like one reads "unknown". The versions are made one plain line.
    public static func outcome(_ install: LastInstall, running: String) -> String {
        let from = cleanLine(install.from)
        let running = cleanLine(running)
        let to = install.to.map(cleanLine) ?? "the update"
        let text: String
        switch install.outcome {
        case "installed":
            text = "Updated from \(from) to \(to)."
        case "not_applied":
            text = "Restarted, but \(to) didn't take over. Still on \(running)."
        case "swap_failed":
            text = "Couldn't put \(to) in place. Still on \(from). Try installing again."
        case "fetch_failed", "download_failed":
            text = "Couldn't download \(to). Try again later."
        case let code where why[code] != nil:
            text = "\(to) failed its download checks (\(why[code]!)). Not installed. It will be tried again after the next check."
        case "preflight_failed":
            text = "\(to) couldn't open a copy of your database. Not installed, and it won't be tried automatically again. To try anyway, run agent-office update --to \(to)."
        case "run_open":
            text = "\(to) wasn't installed because an unattended run started. Try again when it ends."
        case let code:
            text = "Install of \(to) stopped (\(LogCode(code)?.rawValue ?? "unknown"))."
        }
        return text.prefix(1).uppercased() + text.dropFirst()
    }
}
