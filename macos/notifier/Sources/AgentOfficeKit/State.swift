// What the menu knows (D3, D4, D5): the service's state, kept by
// `ServiceStateMachine` from the event stream, `agent-office service status`
// and the clock; and `MenuState`, the three reads decoded as the service
// sends them, the turn-ons waiting on the service's dialog, and the last
// refused install. `MenuModel` builds the menu from it.
import Foundation

// MARK: - Service state

/// The service as the menu shows it (D4).
public enum ServiceState: Equatable, Sendable {
    /// The event stream is open.
    case running
    /// The stream is down and `service status` last said running: the
    /// sections keep their last content.
    case reconnecting
    /// The stream dropped while an install was under way, for up to 60 s.
    case restarting
    /// Start Service was chosen, for up to 15 s.
    case starting
    /// Anything else.
    case notRunning

    /// Whether the service is there to answer, as far as the menu knows. In
    /// the other states the header says what is going on.
    var answers: Bool { self == .running || self == .reconnecting }
}

/// Why a check the menu asked for got no usable answer
/// (keep-menu-open-on-check D5).
public struct CheckFailure: Equatable, Sendable {
    /// Plain words, after "Couldn't check: ".
    public let reason: String
    /// The last check known when the request began: a view with another one
    /// is newer than this failure.
    let lastCheckMs: Int64?
}

/// What `agent-office service status` printed: `{"state": ...}`.
public enum ServiceStatusReport: Equatable, Sendable {
    /// `running` or `running (slow)`.
    case running
    /// `not running`.
    case notRunning

    /// The report in the command's standard output, or nil when it isn't
    /// one.
    public static func parse(_ output: Data) -> ServiceStatusReport? {
        struct Status: Decodable { let state: String }
        switch (try? JSONDecoder().decode(Status.self, from: output))?.state {
        case "running", "running (slow)": return .running
        case "not running": return .notRunning
        default: return nil
        }
    }
}

/// D4's states and timings, against an injected clock. Feed it the event
/// stream opening and ending, Start Service, and each `service status`
/// report; read `state`. While `isPolling`, run `service status` every
/// `pollInterval` (each within `CliCommand.serviceStatus.limit`); redraw at
/// `nextChange`, when a timed state ends.
public struct ServiceStateMachine: Sendable {
    /// How long Restarting lasts after a drop during an install.
    public static let restartingLimit: TimeInterval = 60
    /// How long Starting lasts after Start Service.
    public static let startingLimit: TimeInterval = 15
    /// How often `service status` runs while the stream is down.
    public static let pollInterval: TimeInterval = 5

    private let clock: @Sendable () -> Date
    private var streamOpen = false
    private var restartingSince: Date?
    private var startingSince: Date?
    /// The last report, or what the stream implied; nil before either.
    private var lastStatus: ServiceStatusReport?

    /// Before the stream opens or a report comes in, the state is Not
    /// Running.
    public init(clock: @escaping @Sendable () -> Date = { Date() }) {
        self.clock = clock
    }

    public var state: ServiceState {
        if streamOpen { return .running }
        let now = clock()
        if let since = restartingSince, now < since + Self.restartingLimit { return .restarting }
        if let since = startingSince, now < since + Self.startingLimit { return .starting }
        return lastStatus == .running ? .reconnecting : .notRunning
    }

    /// Whether `service status` should run: the stream is down.
    public var isPolling: Bool { !streamOpen }

    /// When Restarting or Starting ends, if one is under way.
    public var nextChange: Date? {
        guard !streamOpen else { return nil }
        let now = clock()
        return [
            restartingSince.map { $0 + Self.restartingLimit },
            startingSince.map { $0 + Self.startingLimit },
        ].compactMap { $0 }.filter { $0 > now }.min()
    }

    /// The event stream answered.
    public mutating func streamOpened() {
        streamOpen = true
        restartingSince = nil
        startingSince = nil
        lastStatus = .running
    }

    /// The stream ended or couldn't be opened. `installing` is whether the
    /// last read of `GET /api/updates` had `installing` set. Only a drop of
    /// an open stream counts: a failed reopen while down changes nothing.
    public mutating func streamEnded(installing: Bool) {
        guard streamOpen else { return }
        streamOpen = false
        lastStatus = .running
        restartingSince = installing ? clock() : nil
    }

    /// Start Service was chosen.
    public mutating func startChosen() {
        startingSince = clock()
    }

    /// `agent-office service start` failed: Starting ends now, and the last
    /// report stands.
    public mutating func startFailed() {
        startingSince = nil
    }

    /// `service status` reported.
    public mutating func statusReported(_ report: ServiceStatusReport) {
        lastStatus = report
    }
}

// MARK: - The reads

/// A page waiting on the owner, from `GET /api/pages`.
public struct WaitingPage: Equatable, Sendable {
    public let id: String
    /// As the agent wrote it: clean it before showing it (`cleanTitle`).
    public let title: String
    public let updatedMs: Int64

    public init(id: String, title: String, updatedMs: Int64) {
        self.id = id
        self.title = title
        self.updatedMs = updatedMs
    }
}

/// Why the last check failed (`last_error`).
public struct UpdateError: Equatable, Sendable, Decodable {
    public let code: String
    public let detail: String
}

/// The newest release found (`latest`).
public struct LatestRelease: Equatable, Sendable, Decodable {
    public let version: String
}

/// An install under way (`installing`).
public struct InstallingUpdate: Equatable, Sendable, Decodable {
    public let to: String
    public let startedMs: Int64
}

/// `GET /api/updates`, the service's `UpdatesView` (add-self-update D6), as
/// far as the menu shows it. The settings and check routes answer the same
/// shape. A mode or channel this build doesn't know (a newer service's) is
/// nil, so none is checked; fields the menu doesn't use aren't read.
public struct UpdatesView: Equatable, Sendable, Decodable {
    public let version: String
    public let mode: UpdateMode?
    public let channel: UpdateChannel?
    public let lastCheckMs: Int64?
    public let lastError: UpdateError?
    public let latest: LatestRelease?
    /// The latest release is newer than the running build and not set aside.
    public let available: Bool
    public let installing: InstallingUpdate?
    public let lastInstall: LastInstall?
    public let plistOutdated: Bool

    private enum CodingKeys: String, CodingKey {
        case version, mode, channel, lastCheckMs, lastError, latest, available, installing, lastInstall, plistOutdated
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decode(String.self, forKey: .version)
        mode = (try? c.decode(String.self, forKey: .mode)).flatMap(UpdateMode.init(rawValue:))
        channel = (try? c.decode(String.self, forKey: .channel)).flatMap(UpdateChannel.init(rawValue:))
        lastCheckMs = try c.decodeIfPresent(Int64.self, forKey: .lastCheckMs)
        lastError = try c.decodeIfPresent(UpdateError.self, forKey: .lastError)
        latest = try c.decodeIfPresent(LatestRelease.self, forKey: .latest)
        available = try c.decode(Bool.self, forKey: .available)
        installing = try c.decodeIfPresent(InstallingUpdate.self, forKey: .installing)
        lastInstall = try c.decodeIfPresent(LastInstall.self, forKey: .lastInstall)
        plistOutdated = try c.decode(Bool.self, forKey: .plistOutdated)
    }
}

/// The one field of `GET /api/updates` the relaunch check needs (D12), read
/// on its own so a newer service's reply that the full view can't take
/// still names its version.
private struct ServiceVersion: Decodable {
    let version: String
}

/// The service's JSON, all snake_case.
private func decode<T: Decodable>(_ type: T.Type, _ data: Data) -> T? {
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    return try? decoder.decode(type, from: data)
}

/// `GET /api/pages`: every page summary and the waiting ids. Only what the
/// menu shows is decoded.
private struct PagesReply: Decodable {
    struct Summary: Decodable {
        let id: String
        let title: String
        let updatedMs: Int64
    }

    let pages: [Summary]
    let waiting: [String]

    /// The waiting pages, those with a page id only.
    var waitingPages: [WaitingPage] {
        let byId = Dictionary(pages.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        return waiting.filter(isPageId).compactMap { id in
            byId[id].map { WaitingPage(id: id, title: $0.title, updatedMs: $0.updatedMs) }
        }
    }
}

/// `GET /api/settings`: `{unattended: {on, on_ms}, ask_on_pages: {on}}`, the
/// second left out by an older service.
private struct SettingsReply: Decodable {
    struct Setting: Decodable { let on: Bool }
    let unattended: Setting
    let askOnPages: Setting?
}

/// `POST /api/settings/unattended`: `{on, confirmed}`.
private struct UnattendedReply: Decodable {
    let on: Bool
    let confirmed: Bool
}

/// `POST /api/settings/ask-on-pages`: `{on}`.
private struct AskOnPagesReply: Decodable {
    let on: Bool
}

// MARK: - Menu state

/// Everything the menu is built from. A read that hasn't come in yet is nil,
/// and its section is left out.
public struct MenuState: Equatable, Sendable {
    public var service: ServiceState {
        didSet { if !service.answers { checkFailure = nil } }
    }
    /// The bundle's `AgentOfficeVersion`, shown until the service's is read.
    public var bundleVersion: String?
    public var waiting: [WaitingPage]?
    public var unattended: Bool?
    /// Keep Questions on Pages: also nil when the service's settings don't
    /// name it.
    public var askOnPages: Bool?
    public var updates: UpdatesView?
    /// The service's `version` from the last read of `GET /api/updates`,
    /// even one whose full view didn't decode: what `shouldRelaunch` gets as
    /// `service`.
    public var serviceVersion: String?
    /// Install Automatically is waiting on the service's dialog.
    public var pendingAuto = false
    /// Unattended Reopen is waiting on the service's dialog.
    public var pendingUnattended = false
    /// A check the menu asked for is out.
    public private(set) var pendingCheck = false
    /// Why the menu's last check got no answer, until the next check or
    /// install, a newer check's result, the menu closing, or the service
    /// going away.
    public private(set) var checkFailure: CheckFailure?
    /// The last check known when the one that is out began.
    private var checkedBefore: Int64?
    /// The code of the last refused install, until the next install or check,
    /// an accepted install, or a read with an install under way or nothing
    /// available.
    public var installRefusal: String?

    public init(service: ServiceState = .notRunning, bundleVersion: String?) {
        self.service = service
        self.bundleVersion = bundleVersion
    }

    /// The version to show: the service's, else the bundle's.
    public var version: String? { serviceVersion ?? bundleVersion }

    /// Takes a fresh read of all three. A part that doesn't decode keeps
    /// what was read before. Returns whether `GET /api/updates` named the
    /// service's version (`serviceVersion`), after which the menu checks
    /// `shouldRelaunch`; that holds even when the full view didn't decode.
    /// When it didn't, a view kept from another version is dropped, so the
    /// Updates section never describes a service that has gone.
    @discardableResult
    public mutating func absorb(_ snapshot: Snapshot) -> Bool {
        if let pages = decode(PagesReply.self, snapshot.pages) { waiting = pages.waitingPages }
        if let settings = decode(SettingsReply.self, snapshot.settings) {
            unattended = settings.unattended.on
            askOnPages = settings.askOnPages?.on
        }
        guard let service = decode(ServiceVersion.self, snapshot.updates) else { return false }
        serviceVersion = service.version
        if let view = decode(UpdatesView.self, snapshot.updates) {
            take(view)
        } else if updates?.version != service.version {
            updates = nil
            checkFailure = nil
        }
        return true
    }

    /// A fresh update view. An install under way, or nothing available,
    /// ends the last refusal; another check's result ends a failure.
    private mutating func take(_ view: UpdatesView) {
        updates = view
        serviceVersion = view.version
        if view.installing != nil || !view.available { installRefusal = nil }
        if let failure = checkFailure, view.lastCheckMs != failure.lastCheckMs { checkFailure = nil }
    }

    /// Whether a write is sent when chosen: not a second check while one is
    /// out, and no check during an install.
    public func accepts(_ write: OwnerWrite) -> Bool {
        write != .checkUpdates || (!pendingCheck && updates?.installing == nil)
    }

    /// The menu closed: the failure it showed has been seen.
    public mutating func menuClosed() {
        checkFailure = nil
    }

    /// A write was sent: a turn-on now waits on the service's dialog, and a
    /// check on its answer; an install and a check clear the last refusal and
    /// the last failed check.
    public mutating func began(_ write: OwnerWrite) {
        switch write {
        case .updateMode(.auto): pendingAuto = true
        case .unattended(on: true): pendingUnattended = true
        case .installUpdate, .checkUpdates:
            installRefusal = nil
            checkFailure = nil
            if write == .checkUpdates {
                pendingCheck = true
                checkedBefore = updates?.lastCheckMs
            }
        default: break
        }
    }

    /// A check the menu asked for got no usable answer. Not kept when the
    /// service has gone, or when a newer check has ended meanwhile.
    private mutating func checkFailed(_ error: ClientError) {
        guard service.answers, updates?.lastCheckMs == checkedBefore else { return }
        let reason: String
        switch error {
        case .noHome, .noService, .unreachable, .streamClosed: reason = "Agent Office didn't answer"
        case .timedOut: reason = "it took too long"
        case .unauthorized: reason = "reconnecting to Agent Office"
        case .refused, .badReply: reason = "it stopped (\(error.logCode.rawValue))"
        }
        checkFailure = CheckFailure(reason: reason, lastCheckMs: checkedBefore)
    }

    /// A write's reply came back (or it failed). A turn-on stops waiting
    /// whatever the answer: a decline (the unattended route's
    /// `confirmed: false`, or the updates route's `mode` other than `auto`)
    /// leaves the state it reports, which is the earlier one. A refused
    /// install keeps its code, and a check without an answer its reason.
    public mutating func finished(_ write: OwnerWrite, _ result: Result<OwnerReply, ClientError>) {
        switch write {
        case .updateMode(.auto): pendingAuto = false
        case .unattended(on: true): pendingUnattended = false
        case .checkUpdates: pendingCheck = false
        default: break
        }
        switch (write, result) {
        case (.checkUpdates, .failure(let error)):
            checkFailed(error)
        case (.checkUpdates, .success(let reply)):
            if let view = decode(UpdatesView.self, reply.body) { take(view) } else { checkFailed(.badReply) }
        case (.installUpdate, .failure(let error)):
            installRefusal = error.logCode.rawValue
        case (.installUpdate, .success):
            installRefusal = nil
        case (.unattended, .success(let reply)):
            if let answer = decode(UnattendedReply.self, reply.body) { unattended = answer.on }
        case (.askOnPages, .success(let reply)):
            if let answer = decode(AskOnPagesReply.self, reply.body) { askOnPages = answer.on }
        case (.updateMode, .success(let reply)), (.updateChannel, .success(let reply)):
            if let view = decode(UpdatesView.self, reply.body) { take(view) }
        default:
            break
        }
    }
}
