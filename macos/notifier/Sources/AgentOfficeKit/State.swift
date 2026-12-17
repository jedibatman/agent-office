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

/// `GET /api/settings`: `{unattended: {on, on_ms}}`.
private struct SettingsReply: Decodable {
    struct Unattended: Decodable { let on: Bool }
    let unattended: Unattended
}

/// `POST /api/settings/unattended`: `{on, confirmed}`.
private struct UnattendedReply: Decodable {
    let on: Bool
    let confirmed: Bool
}

// MARK: - Menu state

/// Everything the menu is built from. A read that hasn't come in yet is nil,
/// and its section is left out.
public struct MenuState: Equatable, Sendable {
    public var service: ServiceState
    /// The bundle's `AgentOfficeVersion`, shown until the service's is read.
    public var bundleVersion: String?
    public var waiting: [WaitingPage]?
    public var unattended: Bool?
    public var updates: UpdatesView?
    /// The service's `version` from the last read of `GET /api/updates`,
    /// even one whose full view didn't decode: what `shouldRelaunch` gets as
    /// `service`.
    public var serviceVersion: String?
    /// Install Automatically is waiting on the service's dialog.
    public var pendingAuto = false
    /// Unattended Reopen is waiting on the service's dialog.
    public var pendingUnattended = false
    /// The code of the last refused Install Now, until the next Install Now
    /// or Check Now, an accepted install, or a read with an install under
    /// way or nothing available.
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
        if let settings = decode(SettingsReply.self, snapshot.settings) { unattended = settings.unattended.on }
        guard let service = decode(ServiceVersion.self, snapshot.updates) else { return false }
        serviceVersion = service.version
        if let view = decode(UpdatesView.self, snapshot.updates) {
            take(view)
        } else if updates?.version != service.version {
            updates = nil
        }
        return true
    }

    /// A fresh update view. An install under way, or nothing available,
    /// ends the last refusal.
    private mutating func take(_ view: UpdatesView) {
        updates = view
        serviceVersion = view.version
        if view.installing != nil || !view.available { installRefusal = nil }
    }

    /// A write was sent: a turn-on now waits on the service's dialog; Install
    /// Now and Check Now clear the last refusal.
    public mutating func began(_ write: OwnerWrite) {
        switch write {
        case .updateMode(.auto): pendingAuto = true
        case .unattended(on: true): pendingUnattended = true
        case .installUpdate, .checkUpdates: installRefusal = nil
        default: break
        }
    }

    /// A write's reply came back (or it failed). A turn-on stops waiting
    /// whatever the answer: a decline (the unattended route's
    /// `confirmed: false`, or the updates route's `mode` other than `auto`)
    /// leaves the state it reports, which is the earlier one. A refused
    /// install keeps its code.
    public mutating func finished(_ write: OwnerWrite, _ result: Result<OwnerReply, ClientError>) {
        switch write {
        case .updateMode(.auto): pendingAuto = false
        case .unattended(on: true): pendingUnattended = false
        default: break
        }
        switch (write, result) {
        case (.installUpdate, .failure(let error)):
            installRefusal = error.logCode.rawValue
        case (.installUpdate, .success):
            installRefusal = nil
        case (.unattended, .success(let reply)):
            if let answer = decode(UnattendedReply.self, reply.body) { unattended = answer.on }
        case (.updateMode, .success(let reply)), (.updateChannel, .success(let reply)), (.checkUpdates, .success(let reply)):
            if let view = decode(UpdatesView.self, reply.body) { take(view) }
        default:
            break
        }
    }
}
