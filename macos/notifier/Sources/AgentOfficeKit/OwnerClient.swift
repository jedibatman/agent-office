// The menu as a client of the Owner Channel (D3), under the same guards as
// the browser: every request goes to `http://127.0.0.1:<port>` and carries
// `X-Agent-Office: 1` and the `ao_session` cookie in its own `Cookie` header,
// and every request other than GET carries `Origin: http://127.0.0.1:<port>`.
//
// Pairing (browser-access, "A Native Client Pairs in One Process"): a code
// from the agent socket's `POST /pair-codes` (`SocketClient`), redeemed at
// once with `POST /api/pair`; the session token comes back in `Set-Cookie`.
// The code and the token live only in this process's memory: the URL
// session has no cookie store, no cache and no credential store, and
// neither value is logged. A 401 pairs again once; a second 401 in a row is
// reported as `unauthorized` and drops the token, so only the event
// stream's reconnect (`events()`) pairs again.
//
// Checked before the token goes out (D3): the loopback port isn't owned, so
// while the service is down another local user could listen on it. After
// pairing the port is known to be the service's; after an unreachable
// service, a timeout or the end of the event stream, the client first asks
// `GET /ping` over the socket in the owner-only home and reads
// `service.json`'s port again, and only then sends the token to that port.
//
// Only the reads and writes the menu needs are offered (`OwnerRead`,
// `OwnerWrite`), each with its limit.
import Foundation

/// Why a request to the service failed. It carries codes and statuses
/// only, never text from a reply.
public enum ClientError: Error, Equatable, Sendable {
    /// The home can't be found (`AGENT_OFFICE_HOME` relative, no `HOME`).
    case noHome
    /// `service.json` is missing or malformed: the service isn't running.
    case noService
    /// The socket or the port can't be reached, or the socket token read.
    case unreachable
    /// 401 after the one retry (socket) or the one new pairing (TCP).
    case unauthorized
    /// Another non-2xx reply, with its `{code}` when it had one.
    case refused(status: Int, code: String?)
    /// No reply within the request's limit.
    case timedOut
    /// A reply that isn't what the route answers.
    case badReply
    /// The event stream ended.
    case streamClosed

    /// The code for the log.
    public var logCode: LogCode {
        switch self {
        case .noHome: return .noHome
        case .noService: return .noService
        case .unreachable: return .unreachable
        case .unauthorized: return .unauthorized
        case .refused(_, let code): return code.flatMap(LogCode.init) ?? .refused
        case .timedOut: return .timedOut
        case .badReply: return .badReply
        case .streamClosed: return LogCode("stream_closed")!
        }
    }

    /// The HTTP status, for the replies that had one.
    public var status: Int? {
        switch self {
        case .unauthorized: return 401
        case .refused(let status, _): return status
        default: return nil
        }
    }

    /// `error` as a client error: a timeout as `timedOut`, anything else
    /// not already one as `unreachable`.
    public static func from(_ error: Error) -> ClientError {
        if let error = error as? ClientError { return error }
        if let error = error as? URLError, error.code == .timedOut { return .timedOut }
        return .unreachable
    }
}

/// A request's limits, in seconds: `overall` for the whole exchange (none
/// for the event stream), `idle` for the longest wait between bytes.
public struct RequestLimit: Equatable, Sendable {
    public let overall: TimeInterval?
    public let idle: TimeInterval

    public init(overall: TimeInterval?, idle: TimeInterval) {
        self.overall = overall
        self.idle = idle
    }

    static func whole(_ seconds: TimeInterval) -> RequestLimit {
        RequestLimit(overall: seconds, idle: seconds)
    }

    /// Most requests, pairing included.
    public static let standard = whole(30)
    public static let pair = standard
    /// Check Now and Install: the CLI's `--check` limit; install
    /// answers 202 only after its own check.
    public static let updateAction = whole(70)
    /// The turn-ons, which wait on the service's dialog (70 s outer limit).
    public static let turnOn = whole(75)
    /// `GET /api/events`: keep-alives come every 15 s.
    public static let events = RequestLimit(overall: nil, idle: 45)
}

/// The update mode, as the service names it.
public enum UpdateMode: String, Sendable, CaseIterable {
    case off, notify, auto
}

/// The update channel, as the service names it.
public enum UpdateChannel: String, Sendable, CaseIterable {
    case stable, prerelease
}

/// The reads the menu makes.
public enum OwnerRead: Sendable, CaseIterable {
    case pages, settings, updates

    public var path: String {
        switch self {
        case .pages: return "/api/pages"
        case .settings: return "/api/settings"
        case .updates: return "/api/updates"
        }
    }

    public var limit: RequestLimit { .standard }
}

/// The writes the menu makes (D3, "Writes used"). Turning on automatic
/// installs or Unattended Reopen goes to the same routes as the browser's,
/// which show the service's own dialog (D5).
public enum OwnerWrite: Equatable, Sendable {
    case checkUpdates
    case installUpdate
    case updateMode(UpdateMode)
    case updateChannel(UpdateChannel)
    case unattended(on: Bool)
    case askOnPages(on: Bool)

    public var path: String {
        switch self {
        case .checkUpdates: return "/api/updates/check"
        case .installUpdate: return "/api/updates/install"
        case .updateMode, .updateChannel: return "/api/updates/settings"
        case .unattended: return "/api/settings/unattended"
        case .askOnPages: return "/api/settings/ask-on-pages"
        }
    }

    /// The JSON body, exactly.
    public var body: Data {
        switch self {
        case .checkUpdates, .installUpdate: return Data("{}".utf8)
        case .updateMode(let mode): return Data("{\"mode\":\"\(mode.rawValue)\"}".utf8)
        case .updateChannel(let channel): return Data("{\"channel\":\"\(channel.rawValue)\"}".utf8)
        case .unattended(let on), .askOnPages(let on): return Data("{\"on\":\(on)}".utf8)
        }
    }

    /// Whether the service asks the owner in its dialog before applying it.
    public var isTurnOn: Bool {
        self == .updateMode(.auto) || self == .unattended(on: true)
    }

    public var limit: RequestLimit {
        switch self {
        case .checkUpdates, .installUpdate: return .updateAction
        case _ where isTurnOn: return .turnOn
        default: return .standard
        }
    }
}

/// A 2xx reply.
public struct OwnerReply: Equatable, Sendable {
    public let status: Int
    public let body: Data
}

public actor OwnerClient {
    /// The session cookie's name.
    public static let cookieName = "ao_session"
    /// The largest reply body read: a bigger one is a bad reply.
    public static let defaultMaxReplyBytes = 8 << 20

    public nonisolated let home: Home
    public nonisolated let session: URLSession
    nonisolated let maxReplyBytes: Int
    private let pairCode: @Sendable () async throws -> String
    private var token: String?
    private var base: URL?
    /// Whether `base` is known to be the service's: set by pairing and by
    /// the socket check, cleared when the service can't be reached or the
    /// stream ends.
    private var verified = false
    /// Set when a 401 outlived its one new pairing: requests send nothing
    /// until `pair()` or `events()` pairs again.
    private var dropped = false
    private var pairing: Task<Void, Error>?
    private var checking: Task<Void, Error>?

    /// A client of `home`. `pairCode` gets a pairing code (the agent
    /// socket's, by default); `protocolClasses` are for tests.
    public init(
        home: Home,
        protocolClasses: [AnyClass] = [],
        pairCode: (@Sendable () async throws -> String)? = nil,
        maxReplyBytes: Int = OwnerClient.defaultMaxReplyBytes
    ) {
        self.home = home
        let config = Self.sessionConfiguration()
        if !protocolClasses.isEmpty {
            config.protocolClasses = protocolClasses + (config.protocolClasses ?? [])
        }
        session = URLSession(configuration: config)
        self.maxReplyBytes = maxReplyBytes
        self.pairCode = pairCode ?? { try await SocketClient.pairCode(home: home) }
    }

    /// An ephemeral session that stores nothing: no cookie store (the token
    /// is read from `Set-Cookie` and sent in `Cookie` by hand), no reply
    /// cache, no credential store.
    public static func sessionConfiguration() -> URLSessionConfiguration {
        let config = URLSessionConfiguration.ephemeral
        config.httpCookieStorage = nil
        config.httpCookieAcceptPolicy = .never
        config.httpShouldSetCookies = false
        config.urlCache = nil
        config.urlCredentialStorage = nil
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        return config
    }

    /// Pairs now (at launch): a fresh code from the socket, redeemed at once
    /// on the port `service.json` names after the socket answered.
    /// Concurrent callers share one pairing.
    public func pair() async throws {
        dropped = false
        if let pairing {
            try await pairing.value
            return
        }
        let task = Task { try await self.pairNow() }
        pairing = task
        defer { pairing = nil }
        try await task.value
    }

    /// `GET` of one of the menu's reads; the reply body.
    public func get(_ read: OwnerRead) async throws -> Data {
        try await send(method: "GET", path: read.path, body: nil, limit: read.limit).body
    }

    /// `POST` of one of the menu's writes.
    public func post(_ write: OwnerWrite) async throws -> OwnerReply {
        try await send(method: "POST", path: write.path, body: write.body, limit: write.limit)
    }

    /// Opens `GET /api/events` and returns once the service has answered,
    /// so the subscription is live. It pairs when there is no token (this is
    /// the one way back after a dropped token). The stream ends when the
    /// connection does, with `timedOut` after 45 s without a byte, or with
    /// `badReply` for a line or event over 1 MiB; ending or cancelling the
    /// consumer closes the connection.
    public nonisolated func events() async throws -> AsyncThrowingStream<Envelope, Error> {
        let bytes: URLSession.AsyncBytes
        do {
            var (base, token) = try await credentials(mayPair: true)
            var (opened, response) = try await openEvents(base: base, token: token)
            if response.statusCode == 401 {
                opened.task.cancel()
                try await pairAgain(after: token)
                (base, token) = try await credentials(mayPair: false)
                (opened, response) = try await openEvents(base: base, token: token)
                if response.statusCode == 401 {
                    opened.task.cancel()
                    await drop()
                    throw ClientError.unauthorized
                }
            }
            await absorb(response)
            guard (200..<300).contains(response.statusCode) else {
                opened.task.cancel()
                throw ClientError.refused(status: response.statusCode, code: nil)
            }
            bytes = opened
        } catch {
            throw await failed(error)
        }
        let connection = bytes.task
        let (stream, continuation) = AsyncThrowingStream<Envelope, Error>.makeStream()
        let pump = Task {
            var parser = EventStreamParser()
            var chunk = Data()
            var ending: Error?
            do {
                for try await byte in bytes {
                    chunk.append(byte)
                    guard byte == UInt8(ascii: "\n") || chunk.count >= 64 * 1024 else { continue }
                    for envelope in try parser.feed(chunk) { continuation.yield(envelope) }
                    chunk.removeAll(keepingCapacity: true)
                }
            } catch {
                connection.cancel()
                ending = ClientError.from(error)
            }
            await self.streamEnded()
            continuation.finish(throwing: ending)
        }
        continuation.onTermination = { _ in
            pump.cancel()
            connection.cancel()
        }
        return stream
    }

    // MARK: - Requests

    private func send(method: String, path: String, body: Data?, limit: RequestLimit) async throws -> OwnerReply {
        do {
            var (base, token) = try await credentials(mayPair: false)
            var (data, response) = try await perform(request(method, path, base: base, token: token, body: body, limit: limit), limit: limit)
            if response.statusCode == 401 {
                // A 401 comes from the session check, before any route runs,
                // so sending again never repeats a change.
                try await pairAgain(after: token)
                (base, token) = try await credentials(mayPair: false)
                (data, response) = try await perform(request(method, path, base: base, token: token, body: body, limit: limit), limit: limit)
                if response.statusCode == 401 {
                    drop()
                    throw ClientError.unauthorized
                }
            }
            absorb(response)
            guard (200..<300).contains(response.statusCode) else {
                throw ClientError.refused(status: response.statusCode, code: SocketClient.errorCode(data))
            }
            return OwnerReply(status: response.statusCode, body: data)
        } catch {
            throw failed(error)
        }
    }

    /// The base and token to send with. With no token it pairs, unless the
    /// token was dropped and `mayPair` is false; when the port isn't known
    /// to be the service's, it checks over the socket first.
    private func credentials(mayPair: Bool) async throws -> (URL, String) {
        if token == nil || base == nil {
            if dropped && !mayPair { throw ClientError.unauthorized }
            try await pair()
        }
        if !verified { try await verify() }
        guard let base, let token else { throw ClientError.unauthorized }
        return (base, token)
    }

    /// `GET /ping` over the socket, then the port read again. Concurrent
    /// callers share one check, as they share one pairing.
    private func verify() async throws {
        if let checking {
            try await checking.value
            return
        }
        let home = self.home
        let task = Task {
            try await SocketClient.ping(home: home)
            try self.checked(home.baseURL())
        }
        checking = task
        defer { checking = nil }
        try await task.value
    }

    private func checked(_ base: URL) {
        self.base = base
        verified = true
    }

    /// Pairs again after a 401 on `used`, unless another request already
    /// did (then the newer token is tried).
    private func pairAgain(after used: String) async throws {
        if token == used { try await pair() }
    }

    private func drop() {
        token = nil
        dropped = true
    }

    private func streamEnded() {
        verified = false
    }

    /// The error to report for a failed request, logged by its code. A
    /// service that can't be reached, a timeout or a cancelled request is
    /// checked over the socket again before the next request. A cancelled
    /// request (the follower cancels its reads on every reconnect) isn't a
    /// failure, so it isn't logged.
    private func failed(_ error: Error) -> ClientError {
        let failure = ClientError.from(error)
        let cancelled = Task.isCancelled || error is CancellationError || (error as? URLError)?.code == .cancelled
        if failure == .unreachable || failure == .timedOut || cancelled { verified = false }
        if !cancelled { Log.event(.requestFailed, code: failure.logCode) }
        return failure
    }

    private func pairNow() async throws {
        do {
            // The socket answering proves the owner's service is up; the
            // port is read after it, so the code goes to the service's port.
            let code = try await pairCode()
            guard isSecret(code) else { throw ClientError.badReply }
            let base = try home.baseURL()
            var request = URLRequest(url: base.appendingPathComponent("api/pair"))
            request.httpMethod = "POST"
            request.timeoutInterval = RequestLimit.pair.idle
            request.setValue("1", forHTTPHeaderField: "X-Agent-Office")
            request.setValue(origin(base), forHTTPHeaderField: "Origin")
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = Data("{\"code\":\"\(code)\"}".utf8)
            let (data, response) = try await perform(request, limit: .pair)
            switch response.statusCode {
            case 200..<300:
                guard let fresh = Self.sessionToken(response) else { throw ClientError.badReply }
                self.base = base
                token = fresh
                verified = true
                Log.event(.paired)
            case 401:
                throw ClientError.unauthorized
            default:
                throw ClientError.refused(status: response.statusCode, code: SocketClient.errorCode(data))
            }
        } catch {
            let failure = ClientError.from(error)
            if failure == .unreachable || failure == .timedOut { verified = false }
            Log.event(.pairFailed, code: failure.logCode, status: failure.status)
            throw failure
        }
    }

    /// Takes a new token from a reply's `Set-Cookie`, when it sets one.
    private func absorb(_ response: HTTPURLResponse) {
        if let fresh = Self.sessionToken(response) { token = fresh }
    }

    private nonisolated func openEvents(base: URL, token: String) async throws -> (URLSession.AsyncBytes, HTTPURLResponse) {
        var request = request("GET", "/api/events", base: base, token: token, body: nil, limit: .events)
        request.setValue("text/event-stream", forHTTPHeaderField: "Accept")
        do {
            let (bytes, response) = try await session.bytes(for: request)
            guard let http = response as? HTTPURLResponse else {
                bytes.task.cancel()
                throw ClientError.badReply
            }
            return (bytes, http)
        } catch {
            throw ClientError.from(error)
        }
    }

    private nonisolated func request(
        _ method: String, _ path: String, base: URL, token: String, body: Data?, limit: RequestLimit
    ) -> URLRequest {
        var request = URLRequest(url: base.appendingPathComponent(String(path.dropFirst())))
        request.httpMethod = method
        request.timeoutInterval = limit.idle
        request.setValue("\(Self.cookieName)=\(token)", forHTTPHeaderField: "Cookie")
        request.setValue("1", forHTTPHeaderField: "X-Agent-Office")
        if method != "GET" { request.setValue(origin(base), forHTTPHeaderField: "Origin") }
        if let body {
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = body
        }
        return request
    }

    private nonisolated func origin(_ base: URL) -> String {
        "http://127.0.0.1:\(base.port ?? 0)"
    }

    /// One exchange, within the limit's overall time, its body read up to
    /// `maxReplyBytes`.
    nonisolated func perform(_ request: URLRequest, limit: RequestLimit) async throws -> (Data, HTTPURLResponse) {
        let session = self.session
        let cap = maxReplyBytes
        do {
            let (data, response) = try await withThrowingTaskGroup(of: (Data, URLResponse).self) { group in
                group.addTask {
                    let (bytes, response) = try await session.bytes(for: request)
                    guard response.expectedContentLength <= Int64(cap) else {
                        bytes.task.cancel()
                        throw ClientError.badReply
                    }
                    var data = Data()
                    for try await byte in bytes {
                        data.append(byte)
                        if data.count > cap {
                            bytes.task.cancel()
                            throw ClientError.badReply
                        }
                    }
                    return (data, response)
                }
                if let overall = limit.overall {
                    group.addTask {
                        try await Task.sleep(for: .seconds(overall))
                        throw ClientError.timedOut
                    }
                }
                defer { group.cancelAll() }
                guard let first = try await group.next() else { throw ClientError.unreachable }
                return first
            }
            guard let http = response as? HTTPURLResponse else { throw ClientError.badReply }
            return (data, http)
        } catch {
            throw ClientError.from(error)
        }
    }

    /// The `ao_session` token a reply sets, when it sets one shaped like a
    /// token. Foundation joins repeated `Set-Cookie` headers with commas;
    /// the service's cookie has no comma in it.
    static func sessionToken(_ response: HTTPURLResponse) -> String? {
        guard let header = response.value(forHTTPHeaderField: "Set-Cookie") else { return nil }
        var found: String?
        for cookie in header.split(separator: ",") {
            guard let pair = cookie.split(separator: ";", maxSplits: 1).first,
                  let equals = pair.firstIndex(of: "=")
            else { continue }
            let name = pair[..<equals].trimmingCharacters(in: .whitespaces)
            let value = pair[pair.index(after: equals)...].trimmingCharacters(in: .whitespaces)
            if name == cookieName, isSecret(value) { found = value }
        }
        return found
    }
}
