import Foundation

/// A notification click on the running menu also brings it a reopen, about
/// 20 ms later (seen in the task 1.1 spike). The click already does what it
/// should, so a reopen this soon after one is the click's echo, not the owner
/// opening the app, and must not open the menu (D11). When the click opened
/// the menu, AppKit may hold the echo until the menu closes, so a close
/// restarts the window while an echo is still due.
public final class ReopenFilter: @unchecked Sendable {
    public static let window: TimeInterval = 1.5
    private let lock = NSLock()
    private var lastClick: Date?

    public init() {}

    /// Records a notification click at `now`.
    public func noteClick(at now: Date = Date()) {
        lock.lock(); defer { lock.unlock() }
        lastClick = now
    }

    /// Records the menu closing at `now`: an echo still due may arrive now.
    public func noteMenuClosed(at now: Date = Date()) {
        lock.lock(); defer { lock.unlock() }
        if lastClick != nil { lastClick = now }
    }

    /// Whether a reopen at `now` is the owner opening the app, rather than a
    /// click's echo. Either way the click is used up, so an echo that never
    /// came can't hold a later close's reopen.
    public func reopenOpensMenu(at now: Date = Date()) -> Bool {
        lock.lock(); defer { lock.unlock() }
        guard let click = lastClick else { return true }
        let gap = now.timeIntervalSince(click)
        if gap >= 0 && gap < Self.window {
            lastClick = nil
            return false
        }
        lastClick = nil
        return true
    }
}
