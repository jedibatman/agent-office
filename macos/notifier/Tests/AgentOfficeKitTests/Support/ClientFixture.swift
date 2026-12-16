// A temp home for the Owner Channel client's tests: `service.json` with a
// made-up port (every request is answered by StubProtocol, never sent), a
// socket token, and a TestSocketServer standing in for the agent socket.
@testable import AgentOfficeKit
import Foundation

/// A value shaped like the service's secrets: 43 characters of base64url.
func secret(_ seed: Character) -> String {
    String(repeating: seed, count: 42) + "Z"
}

final class ClientFixture: @unchecked Sendable {
    /// Never the real service's port; nothing listens on it either way.
    static let port: UInt16 = 47_901
    static let origin = "http://127.0.0.1:47901"

    let dir: URL
    let home: Home
    let server: TestSocketServer
    private let issuedSource: Issued
    /// While set, the socket's `GET /ping` fails (503), as when another
    /// process holds the port and the service is down.
    let pingFails: Box<Bool>
    /// How long the socket waits before answering `GET /ping`, in
    /// microseconds, so concurrent checks overlap.
    let pingDelay: Box<UInt32>

    /// Every pairing code the socket server has handed out, in order.
    var codesIssued: [String] { issuedSource.all }

    init(socketToken: String = "T") throws {
        let fm = FileManager.default
        dir = fm.temporaryDirectory.appendingPathComponent("aok-\(UUID().uuidString.prefix(8))")
        try fm.createDirectory(at: dir, withIntermediateDirectories: true)
        home = Home(url: dir)
        try Data("{\"port\":\(Self.port),\"pid\":1}".utf8).write(to: dir.appendingPathComponent("service.json"))
        try Data("\(socketToken)\n".utf8).write(to: dir.appendingPathComponent("socket-token"))
        let issued = Issued()
        let pingFails = Box(false)
        self.pingFails = pingFails
        let pingDelay = Box<UInt32>(0)
        self.pingDelay = pingDelay
        server = try TestSocketServer(path: dir.appendingPathComponent("agent-office.sock").path) { request in
            if request.method == "GET", request.path == "/ping" {
                usleep(pingDelay.get())
                return pingFails.get() ? (503, "{\"code\":\"unavailable\"}") : (200, "{\"ok\":true,\"version\":\"0.1.0\"}")
            }
            guard request.method == "POST", request.path == "/pair-codes" else { return (404, "{}") }
            let code = issued.next()
            return (200, "{\"code\":\"\(code)\",\"expires_ms\":1}")
        }
        issuedSource = issued
    }

    /// The socket requests to `path` so far.
    func socketRequests(_ path: String) -> [SocketRequest] {
        server.requests.filter { $0.path == path }
    }

    /// Points `service.json` at another port, as a restarted service does.
    func movePort(to port: UInt16) throws {
        try Data("{\"port\":\(port),\"pid\":1}".utf8).write(to: dir.appendingPathComponent("service.json"))
    }

    func tearDown() {
        server.stop()
        try? FileManager.default.removeItem(at: dir)
    }

    /// A client of this home whose requests all go to StubProtocol.
    func client() -> OwnerClient {
        OwnerClient(home: home, protocolClasses: [StubProtocol.self])
    }
}

/// Fresh pairing codes, each 43 characters and different.
final class Issued: @unchecked Sendable {
    private let lock = NSLock()
    private var codes: [String] = []
    func next() -> String {
        lock.lock()
        defer { lock.unlock() }
        let seeds = Array("abcdefghijklmnopqrstuvwxyz")
        let code = String(repeating: seeds[codes.count % seeds.count], count: 40) + "c\(codes.count % 10)Q"
        codes.append(code)
        return code
    }
    var all: [String] {
        lock.lock()
        defer { lock.unlock() }
        return codes
    }
}

/// The stub's answer for `POST /api/pair`: 204 with the session cookie, as
/// the service sets it.
func pairReply(token: String) -> StubReply {
    .respond(status: 204, headers: [
        "Set-Cookie": "ao_session=\(token); HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000",
    ])
}

/// Counts and records, safe to share with the stub's handler.
final class Box<T: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var value: T
    init(_ value: T) { self.value = value }
    func get() -> T {
        lock.lock()
        defer { lock.unlock() }
        return value
    }
    func update<R>(_ change: (inout T) -> R) -> R {
        lock.lock()
        defer { lock.unlock() }
        return change(&value)
    }
}
