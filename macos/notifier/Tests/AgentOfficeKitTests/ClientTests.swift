// The menu's Owner Channel client (status-menu, "The Menu Pairs on the Owner
// Channel", "Menu Requests Meet the Owner Channel Guards", "The Menu Stays
// Current From the Event Stream", "Owner-Only Turn-Ons Go Through the
// Service's Dialog"; browser-access, "A Native Client Pairs in One
// Process"). The agent socket is a TestSocketServer in a temp home and every
// TCP request is answered by StubProtocol: nothing reaches a real service.
@testable import AgentOfficeKit
import Foundation
import XCTest

final class ClientTests: XCTestCase {
    private var fixture: ClientFixture!

    override func setUpWithError() throws {
        fixture = try ClientFixture()
        StubProtocol.reset { _ in .respond(status: 599) }
    }

    override func tearDown() {
        fixture.tearDown()
        Log.setSink(nil)
    }

    /// The `/api` requests other than pairing, in order.
    private func apiRequests() -> [StubRequest] {
        StubProtocol.requests.filter { $0.path != "/api/pair" }
    }

    func testSocketPairRequestCarriesToken() async throws {
        let code = try await SocketClient.pairCode(home: fixture.home)
        let requests = fixture.server.requests
        XCTAssertEqual(requests.count, 1)
        XCTAssertEqual(requests.first?.method, "POST")
        XCTAssertEqual(requests.first?.path, "/pair-codes")
        XCTAssertEqual(requests.first?.header("X-Agent-Office-Token"), "T")
        XCTAssertEqual(code, fixture.codesIssued.first)

        // A 401 is tried once more with the token file read afresh (the
        // service may have restarted with a new token); a second 401 is
        // reported, not retried.
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("aok-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let tokenFile = dir.appendingPathComponent("socket-token")
        try Data("old".utf8).write(to: tokenFile)
        let fresh = secret("f")
        let refuseAll = Box(false)
        let server = try TestSocketServer(path: dir.appendingPathComponent("agent-office.sock").path) { request in
            if refuseAll.get() || request.header("X-Agent-Office-Token") != "new" {
                try? Data("new".utf8).write(to: tokenFile)
                return (401, "{\"code\":\"unauthorized\",\"detail\":\"x\"}")
            }
            return (200, "{\"code\":\"\(fresh)\",\"expires_ms\":1}")
        }
        defer { server.stop() }
        let again = try await SocketClient.pairCode(home: Home(url: dir))
        XCTAssertEqual(again, fresh)
        XCTAssertEqual(server.requests.map { $0.header("X-Agent-Office-Token") }, ["old", "new"])

        refuseAll.update { $0 = true }
        do {
            _ = try await SocketClient.pairCode(home: Home(url: dir))
            XCTFail("a second 401 must be reported")
        } catch let error as ClientError {
            XCTAssertEqual(error, .unauthorized)
        }
        XCTAssertEqual(server.requests.count, 4)
    }

    func testOwnerRequestsCarryGuardHeaders() async throws {
        let token = secret("a")
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: token)
            case "/api/pages": return .json("{\"pages\":[]}")
            case "/api/updates/check": return .json("{}")
            default: return .respond(status: 599)
            }
        }
        let client = fixture.client()
        try await client.pair()
        _ = try await client.get(.pages)
        _ = try await client.post(.checkUpdates)

        let all = StubProtocol.requests
        XCTAssertEqual(all.map(\.path), ["/api/pair", "/api/pages", "/api/updates/check"])
        for request in all {
            XCTAssertEqual(request.url.scheme, "http")
            XCTAssertEqual(request.url.host, "127.0.0.1")
            XCTAssertEqual(request.url.port, Int(ClientFixture.port))
            XCTAssertEqual(request.header("X-Agent-Office"), "1", request.path)
        }
        let pair = all[0], get = all[1], post = all[2]
        // Pairing is a POST under /api: Origin and the header, no cookie yet.
        XCTAssertEqual(pair.method, "POST")
        XCTAssertEqual(pair.header("Origin"), ClientFixture.origin)
        XCTAssertNil(pair.header("Cookie"))
        XCTAssertEqual(get.method, "GET")
        XCTAssertEqual(get.header("Cookie"), "ao_session=\(token)")
        XCTAssertNil(get.header("Origin"), "a GET carries no Origin")
        XCTAssertEqual(post.method, "POST")
        XCTAssertEqual(post.header("Cookie"), "ao_session=\(token)")
        XCTAssertEqual(post.header("Origin"), ClientFixture.origin)
    }

    func testRepairsOnceOn401() async throws {
        let tokens = Box(0)
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair":
                let n = tokens.update { $0 += 1; return $0 }
                return pairReply(token: secret(n == 1 ? "a" : "b"))
            default:
                return .json("{\"code\":\"unauthorized\",\"detail\":\"unauthorized\"}", status: 401)
            }
        }
        let client = fixture.client()
        try await client.pair()
        do {
            _ = try await client.get(.pages)
            XCTFail("a second 401 must be reported")
        } catch let error as ClientError {
            XCTAssertEqual(error, .unauthorized)
        }
        // One pairing at the start and exactly one more after the 401.
        XCTAssertEqual(fixture.server.requests.count, 2)
        XCTAssertEqual(StubProtocol.requests.filter { $0.path == "/api/pair" }.count, 2)
        let pages = apiRequests()
        XCTAssertEqual(pages.count, 2)
        XCTAssertEqual(pages.map { $0.header("Cookie") }, ["ao_session=\(secret("a"))", "ao_session=\(secret("b"))"])
    }

    func testNewSetCookieReplacesToken() async throws {
        let first = secret("a"), second = secret("b")
        let replies = Box(0)
        StubProtocol.reset { request in
            if request.path == "/api/pair" { return pairReply(token: first) }
            let n = replies.update { $0 += 1; return $0 }
            switch n {
            case 1:
                return .json("{}", headers: ["Set-Cookie": "ao_session=\(second); HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000"])
            case 2:
                // Not a token: a malformed value or another cookie is ignored.
                return .json("{}", headers: ["Set-Cookie": "ao_session=short; Path=/api"])
            case 3:
                return .json("{}", headers: ["Set-Cookie": "other=\(secret("c")); Path=/api"])
            default:
                return .json("{}")
            }
        }
        let client = fixture.client()
        for _ in 0..<4 { _ = try await client.get(.settings) }
        XCTAssertEqual(apiRequests().map { $0.header("Cookie") }, [
            "ao_session=\(first)", "ao_session=\(second)", "ao_session=\(second)", "ao_session=\(second)",
        ])
    }

    func testPairingKeepsCodeAndTokenInMemory() async throws {
        // A socket token shaped like the service's, to look for in the log.
        let socketToken = String(repeating: "9f", count: 32)
        fixture.tearDown()
        fixture = try ClientFixture(socketToken: socketToken)
        let lines = Box<[String]>([])
        Log.setSink { line in lines.update { $0.append(line) } }
        let token = secret("t")
        StubProtocol.reset { request in
            request.path == "/api/pair" ? pairReply(token: token) : .json("{\"pages\":[]}")
        }
        let before = try snapshot(fixture.dir)

        let client = fixture.client()
        try await client.pair()
        _ = try await client.get(.pages)

        let code = try XCTUnwrap(fixture.codesIssued.first)
        let requests = StubProtocol.requests
        XCTAssertEqual(requests.map(\.path), ["/api/pair", "/api/pages"])
        // The code rides only in the body of `/api/pair`.
        XCTAssertEqual(requests[0].bodyText, "{\"code\":\"\(code)\"}")
        for request in requests {
            XCTAssertFalse(request.url.absoluteString.contains(code))
            XCTAssertFalse(request.url.absoluteString.contains(token))
            XCTAssertFalse(request.headers.values.contains { $0.contains(code) })
            if request.path != "/api/pair" { XCTAssertFalse(request.bodyText.contains(code)) }
            XCTAssertFalse(request.bodyText.contains(token))
        }
        // Nothing in the home changed but the server's own socket.
        XCTAssertEqual(try snapshot(fixture.dir), before)
        // No cookie store kept the token.
        XCTAssertFalse((HTTPCookieStorage.shared.cookies ?? []).contains { $0.value == token })
        // The log says it paired, and holds neither secret.
        let logged = lines.get()
        XCTAssertTrue(logged.contains { $0.contains("event=paired") }, "\(logged)")
        for line in logged {
            XCTAssertFalse(line.contains(code))
            XCTAssertFalse(line.contains(token))
            XCTAssertFalse(line.contains(socketToken))
        }
    }

    func testSessionStoresNoCookies() async throws {
        StubProtocol.reset { request in
            request.path == "/api/pair" ? pairReply(token: secret("a")) : .json("{}")
        }
        let client = fixture.client()
        try await client.pair()
        let config = client.session.configuration
        XCTAssertNil(config.httpCookieStorage)
        XCTAssertEqual(config.httpCookieAcceptPolicy, .never)
        XCTAssertFalse(config.httpShouldSetCookies)
        XCTAssertNil(config.urlCache)
        XCTAssertNil(config.urlCredentialStorage)
    }

    func testRequestLimits() async throws {
        let stream = StubStream()
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/events": return .stream(stream)
            case "/api/updates/install": return .json("{\"to\":\"0.2.0\"}", status: 202)
            case "/api/settings/unattended": return .json("{\"on\":true,\"confirmed\":true}")
            default: return .json("{}")
            }
        }
        let client = fixture.client()
        for read in [OwnerRead.pages, .settings, .updates] { _ = try await client.get(read) }
        let writes: [OwnerWrite] = [
            .checkUpdates, .installUpdate, .updateMode(.auto), .unattended(on: true),
            .updateMode(.off), .updateMode(.notify), .updateChannel(.stable), .updateChannel(.prerelease),
            .unattended(on: false),
        ]
        for write in writes { _ = try await client.post(write) }
        let events = try await client.events()
        stream.finish()
        for try await _ in events {}

        let seen = StubProtocol.requests.map { "\($0.method) \($0.path) \(Int($0.timeout))" }
        XCTAssertEqual(seen, [
            "POST /api/pair 30",
            "GET /api/pages 30", "GET /api/settings 30", "GET /api/updates 30",
            "POST /api/updates/check 70", "POST /api/updates/install 70",
            "POST /api/updates/settings 75", "POST /api/settings/unattended 75",
            "POST /api/updates/settings 30", "POST /api/updates/settings 30",
            "POST /api/updates/settings 30", "POST /api/updates/settings 30",
            "POST /api/settings/unattended 30",
            "GET /api/events 45",
        ])
        // Each request's overall limit; the stream has only its idle limit.
        XCTAssertEqual(OwnerWrite.checkUpdates.limit, RequestLimit(overall: 70, idle: 70))
        XCTAssertEqual(OwnerWrite.installUpdate.limit, RequestLimit(overall: 70, idle: 70))
        XCTAssertEqual(OwnerWrite.updateMode(.auto).limit, RequestLimit(overall: 75, idle: 75))
        XCTAssertEqual(OwnerWrite.unattended(on: true).limit, RequestLimit(overall: 75, idle: 75))
        XCTAssertEqual(OwnerWrite.updateChannel(.stable).limit, RequestLimit(overall: 30, idle: 30))
        XCTAssertEqual(OwnerRead.pages.limit, RequestLimit(overall: 30, idle: 30))
        XCTAssertEqual(RequestLimit.pair, RequestLimit(overall: 30, idle: 30))
        XCTAssertEqual(RequestLimit.events, RequestLimit(overall: nil, idle: 45))
    }

    func testReadsAfterStreamOpens() async throws {
        let stream = StubStream()
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/events": return .stream(stream)
            default: return .json("{}")
            }
        }
        let snapshots = Box(0)
        let opened = expectation(description: "stream open")
        let firstRead = expectation(description: "first read")
        let follower = Follower(client: fixture.client())
        let run = Task {
            await follower.run { event in
                switch event {
                case .streamOpened: opened.fulfill()
                case .snapshot:
                    if snapshots.update({ $0 += 1; return $0 }) == 1 { firstRead.fulfill() }
                default: break
                }
            }
        }
        await fulfillment(of: [opened, firstRead], timeout: 5, enforceOrder: true)

        // Two events within 500 ms: one further read of each.
        let envelope = "data: {\"boot\":\"b\",\"seq\":1,\"event\":{\"type\":\"page_changed\"}}\n\n"
        stream.send(envelope)
        try await Task.sleep(for: .milliseconds(100))
        stream.send(envelope.replacingOccurrences(of: "\"seq\":1", with: "\"seq\":2"))
        try await Task.sleep(for: .milliseconds(1500))
        run.cancel()
        await run.value

        let paths = apiRequests().map(\.path)
        XCTAssertEqual(paths.first, "/api/events", "subscribe before reading: \(paths)")
        for read in ["/api/pages", "/api/settings", "/api/updates"] {
            XCTAssertEqual(paths.filter { $0 == read }.count, 2, "\(read) in \(paths)")
        }
        XCTAssertEqual(snapshots.get(), 2)
    }

    func testTurnOnsPostOnlyTheirRoute() async throws {
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/updates/settings": return .json("{\"mode\":\"auto\"}")
            case "/api/settings/unattended": return .json("{\"on\":true,\"confirmed\":true}")
            default: return .respond(status: 599)
            }
        }
        let client = fixture.client()
        _ = try await client.post(.updateMode(.auto))
        _ = try await client.post(.unattended(on: true))
        let sent = apiRequests().map { "\($0.method) \($0.path) \($0.bodyText) \(Int($0.timeout))" }
        XCTAssertEqual(sent, [
            "POST /api/updates/settings {\"mode\":\"auto\"} 75",
            "POST /api/settings/unattended {\"on\":true} 75",
        ])
    }

    /// Every file under `dir` but the socket, with its bytes and mtime.
    private func snapshot(_ dir: URL) throws -> [String: String] {
        var out: [String: String] = [:]
        let fm = FileManager.default
        for name in try fm.contentsOfDirectory(atPath: dir.path) where name != "agent-office.sock" {
            let path = dir.appendingPathComponent(name).path
            let attrs = try fm.attributesOfItem(atPath: path)
            let data = fm.contents(atPath: path) ?? Data()
            out[name] = "\(attrs[.modificationDate] ?? "") \(data.base64EncodedString())"
        }
        return out
    }
}
