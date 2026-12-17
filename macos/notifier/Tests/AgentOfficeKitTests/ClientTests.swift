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
        let lines = Box<[String]>([])
        Log.setSink { line in lines.update { $0.append(line) } }
        let client = fixture.client()
        try await client.pair()
        do {
            _ = try await client.get(.pages)
            XCTFail("a second 401 must be reported")
        } catch let error as ClientError {
            XCTAssertEqual(error, .unauthorized)
        }
        // The failure is logged by its code only.
        XCTAssertTrue(lines.get().contains { $0.hasSuffix(" event=request_failed code=unauthorized") }, "\(lines.get())")
        // One pairing at the start and exactly one more after the 401.
        XCTAssertEqual(fixture.socketRequests("/pair-codes").count, 2)
        XCTAssertEqual(StubProtocol.requests.filter { $0.path == "/api/pair" }.count, 2)
        let pages = apiRequests()
        XCTAssertEqual(pages.count, 2)
        XCTAssertEqual(pages.map { $0.header("Cookie") }, ["ao_session=\(secret("a"))", "ao_session=\(secret("b"))"])

        // The token is dropped: a request sends nothing and pairs no more;
        // only the stream's reconnect pairs again.
        do {
            _ = try await client.get(.settings)
            XCTFail("no token after a second 401")
        } catch let error as ClientError {
            XCTAssertEqual(error, .unauthorized)
        }
        XCTAssertEqual(apiRequests().count, 2)
        XCTAssertEqual(fixture.socketRequests("/pair-codes").count, 2)
    }

    func testEventsRepairOnceOn401() async throws {
        let pairs = Box(0), opens = Box(0)
        let first = StubStream(), second = StubStream()
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair":
                let n = pairs.update { $0 += 1; return $0 }
                return pairReply(token: secret(Character(UnicodeScalar(UInt8(ascii: "a") + UInt8(n - 1)))))
            case "/api/events":
                switch opens.update({ $0 += 1; return $0 }) {
                case 2: return .stream(first)
                case 5: return .stream(second)
                default: return .json("{\"code\":\"unauthorized\",\"detail\":\"unauthorized\"}", status: 401)
                }
            default: return .json("{}")
            }
        }
        let client = fixture.client()

        // 401, then one new pairing and the stream with the new token.
        let events = try await client.events()
        first.finish()
        for try await _ in events {}
        XCTAssertEqual(fixture.socketRequests("/pair-codes").count, 2)
        let opened = StubProtocol.requests.filter { $0.path == "/api/events" }
        XCTAssertEqual(opened.map { $0.header("Cookie") }, ["ao_session=\(secret("a"))", "ao_session=\(secret("b"))"])

        // 401 again after one new pairing: unauthorized, and the token is
        // dropped, so a read sends nothing.
        do {
            _ = try await client.events()
            XCTFail("a second 401 must be reported")
        } catch let error as ClientError {
            XCTAssertEqual(error, .unauthorized)
        }
        XCTAssertEqual(fixture.socketRequests("/pair-codes").count, 3)
        let sent = StubProtocol.requests.count
        do {
            _ = try await client.get(.pages)
            XCTFail("no token after a second 401")
        } catch let error as ClientError {
            XCTAssertEqual(error, .unauthorized)
        }
        XCTAssertEqual(StubProtocol.requests.count, sent)

        // The stream's reconnect pairs again.
        let again = try await client.events()
        second.finish()
        for try await _ in again {}
        XCTAssertEqual(fixture.socketRequests("/pair-codes").count, 4)
        XCTAssertEqual(StubProtocol.requests.filter { $0.path == "/api/events" }.count, 5)
    }

    func testTokenNeverSentWhenSocketPingFails() async throws {
        let token = secret("a")
        let pagesReplies = Box(0)
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: token)
            case "/api/pages":
                return pagesReplies.update { $0 += 1; return $0 } == 2 ? .fail(.cannotConnectToHost) : .json("{}")
            default: return .json("{}")
            }
        }
        let client = fixture.client()
        try await client.pair()
        _ = try await client.get(.pages)
        // The service stops answering on its port.
        do {
            _ = try await client.get(.pages)
            XCTFail("unreachable")
        } catch let error as ClientError {
            XCTAssertEqual(error, .unreachable)
        }
        XCTAssertEqual(fixture.socketRequests("/ping").count, 0, "no check needed right after pairing")

        // While the socket doesn't answer, the token goes nowhere: whatever
        // holds the port now never sees it.
        fixture.pingFails.update { $0 = true }
        let before = StubProtocol.requests.count
        for _ in 0..<2 {
            do {
                _ = try await client.get(.pages)
                XCTFail("the socket ping failed")
            } catch {}
        }
        do {
            _ = try await client.events()
            XCTFail("the socket ping failed")
        } catch {}
        XCTAssertEqual(StubProtocol.requests.count, before, "no request went out with the token")
        XCTAssertEqual(fixture.socketRequests("/ping").count, 3)
        let ping = try XCTUnwrap(fixture.socketRequests("/ping").first)
        XCTAssertEqual(ping.method, "GET")
        XCTAssertEqual(ping.header("X-Agent-Office-Token"), "T")

        // Once the socket answers, the token goes out again.
        fixture.pingFails.update { $0 = false }
        _ = try await client.get(.pages)
        XCTAssertEqual(apiRequests().last?.header("Cookie"), "ao_session=\(token)")
        XCTAssertEqual(fixture.socketRequests("/ping").count, 4)
        // Checked once: the next request goes straight out.
        _ = try await client.get(.pages)
        XCTAssertEqual(fixture.socketRequests("/ping").count, 4)
    }

    func testPortChangePickedUpAfterUnreachable() async throws {
        let replies = Box(0)
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/pages":
                return replies.update { $0 += 1; return $0 } == 2 ? .fail(.cannotConnectToHost) : .json("{}")
            default: return .json("{}")
            }
        }
        let client = fixture.client()
        _ = try await client.get(.pages)
        do {
            _ = try await client.get(.pages)
            XCTFail("unreachable")
        } catch {}
        // The service came back on another port.
        try fixture.movePort(to: 47_902)
        _ = try await client.get(.pages)
        _ = try await client.post(.checkUpdates)
        let last = Array(apiRequests().suffix(2))
        XCTAssertEqual(last.map { $0.url.port }, [47_902, 47_902])
        XCTAssertEqual(last[1].header("Origin"), "http://127.0.0.1:47902")
    }

    func testStreamEndChecksBeforeNextRequest() async throws {
        let stream = StubStream()
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/events": return .stream(stream)
            default: return .json("{}")
            }
        }
        let client = fixture.client()
        let events = try await client.events()
        stream.finish()
        for try await _ in events {}
        // The stream ended: whatever answers the port next isn't trusted
        // until the socket says the service is up.
        fixture.pingFails.update { $0 = true }
        do {
            _ = try await client.get(.pages)
            XCTFail("the socket ping failed")
        } catch {}
        XCTAssertEqual(apiRequests().map(\.path), ["/api/events"], "nothing went out with the token")
        XCTAssertEqual(fixture.socketRequests("/ping").count, 1)
    }

    func testTimeoutChecksBeforeNextRequest() async throws {
        let replies = Box(0)
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/pages":
                return replies.update { $0 += 1; return $0 } == 2 ? .fail(.timedOut) : .json("{}")
            default: return .json("{}")
            }
        }
        let client = fixture.client()
        _ = try await client.get(.pages)
        do {
            _ = try await client.get(.pages)
            XCTFail("timed out")
        } catch let error as ClientError {
            XCTAssertEqual(error, .timedOut)
        }
        XCTAssertEqual(fixture.socketRequests("/ping").count, 0)
        _ = try await client.get(.pages)
        XCTAssertEqual(fixture.socketRequests("/ping").count, 1, "a timeout is checked over the socket first")
    }

    /// Requests that all find the port unchecked share one socket check,
    /// whether it passes or fails.
    func testConcurrentRequestsShareOneCheck() async throws {
        let stream = StubStream()
        let pagesFail = Box(false)
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/events": return .stream(stream)
            case "/api/pages": return pagesFail.get() ? .fail(.cannotConnectToHost) : .json("{}")
            default: return .json("{}")
            }
        }
        let client = fixture.client()
        let events = try await client.events()
        stream.finish()
        for try await _ in events {}
        fixture.pingDelay.update { $0 = 300_000 }

        // The stream ended: the follower's three reads check once.
        async let pages = client.get(.pages)
        async let settings = client.get(.settings)
        async let updates = client.get(.updates)
        _ = try await (pages, settings, updates)
        XCTAssertEqual(fixture.socketRequests("/ping").count, 1)

        // Unreachable, then a check that fails: all three see it, once.
        pagesFail.update { $0 = true }
        do {
            _ = try await client.get(.pages)
            XCTFail("unreachable")
        } catch {}
        fixture.pingFails.update { $0 = true }
        let sent = StubProtocol.requests.count
        async let a: Void = Self.expectFailure { _ = try await client.get(.pages) }
        async let b: Void = Self.expectFailure { _ = try await client.get(.settings) }
        async let c: Void = Self.expectFailure { _ = try await client.post(.checkUpdates) }
        _ = await (a, b, c)
        XCTAssertEqual(fixture.socketRequests("/ping").count, 2)
        XCTAssertEqual(StubProtocol.requests.count, sent, "no request went out with the token")
    }

    private static func expectFailure(_ body: () async throws -> Void) async {
        do {
            try await body()
            XCTFail("the socket check failed")
        } catch {}
    }

    func testPairUsesPortReadAfterCode() async throws {
        StubProtocol.reset { request in
            request.path == "/api/pair" ? pairReply(token: secret("a")) : .json("{}")
        }
        let fixture = self.fixture!
        // The service restarts on another port while the code is fetched:
        // the code goes to the port named after the socket answered.
        let client = OwnerClient(home: fixture.home, protocolClasses: [StubProtocol.self], pairCode: {
            try fixture.movePort(to: 47_903)
            return secret("p")
        })
        try await client.pair()
        let pair = try XCTUnwrap(StubProtocol.requests.first)
        XCTAssertEqual(pair.path, "/api/pair")
        XCTAssertEqual(pair.url.port, 47_903)
        XCTAssertEqual(pair.header("Origin"), "http://127.0.0.1:47903")
    }

    func testCancelledRequestIsNotLoggedButChecksAgain() async throws {
        let hang = StubStream()
        let replies = Box(0)
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/pages": return replies.update { $0 += 1; return $0 } == 2 ? .stream(hang) : .json("{}")
            default: return .json("{}")
            }
        }
        let lines = Box<[String]>([])
        Log.setSink { line in lines.update { $0.append(line) } }
        let client = fixture.client()
        _ = try await client.get(.pages)
        let read = Task { try await client.get(.pages) }
        try await Task.sleep(for: .milliseconds(200))
        read.cancel()
        _ = await read.result
        XCTAssertFalse(lines.get().contains { $0.contains("request_failed") }, "\(lines.get())")
        _ = try await client.get(.pages)
        XCTAssertEqual(fixture.socketRequests("/ping").count, 1, "a cancelled request is checked again")
    }

    func testCancellingEventsClosesConnection() async throws {
        let stream = StubStream()
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/events": return .stream(stream)
            default: return .json("{}")
            }
        }
        let events = try await fixture.client().events()
        let reader = Task { for try await _ in events {} }
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertEqual(StubProtocol.stopped("/api/events"), 0)
        reader.cancel()
        _ = await reader.result
        let deadline = Date().addingTimeInterval(3)
        while StubProtocol.stopped("/api/events") == 0, Date() < deadline { try await Task.sleep(for: .milliseconds(20)) }
        XCTAssertEqual(StubProtocol.stopped("/api/events"), 1, "the connection is closed")
    }

    func testReplyBodiesAreCapped() async throws {
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/pages": return .json(String(repeating: " ", count: 2000) + "{}")
            default: return .json(String(repeating: " ", count: 900) + "{}")
            }
        }
        XCTAssertEqual(OwnerClient.defaultMaxReplyBytes, 8 << 20)
        let client = OwnerClient(home: fixture.home, protocolClasses: [StubProtocol.self], maxReplyBytes: 1024)
        _ = try await client.get(.settings)
        do {
            _ = try await client.get(.pages)
            XCTFail("a reply over the cap is refused")
        } catch let error as ClientError {
            XCTAssertEqual(error, .badReply)
        }
    }

    /// Pairing codes and pings read over the socket whatever way the reply
    /// is cut: split across writes, chunked, or with sizes that make no
    /// sense (a bad reply, never a crash).
    func testSocketRepliesChunkedSplitAndMalformed() async throws {
        let code = secret("k")
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("aok-\(UUID().uuidString.prefix(8))")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        try Data("T".utf8).write(to: dir.appendingPathComponent("socket-token"))
        let body = "{\"code\":\"\(code)\",\"expires_ms\":1}"
        let chunked = Box(false)
        let server = try TestSocketServer(path: dir.appendingPathComponent("agent-office.sock").path, rawReply: { _ in
            if chunked.get() {
                let half = body.index(body.startIndex, offsetBy: 10)
                return [
                    Data("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n".utf8),
                    Data("\(String(10, radix: 16))\r\n\(body[..<half])\r\n".utf8),
                    Data("\(String(body.utf8.count - 10, radix: 16))\r\n\(body[half...])\r\n0\r\n\r\n".utf8),
                ]
            }
            let text = "HTTP/1.1 200 OK\r\ncontent-length: \(body.utf8.count)\r\n\r\n\(body)"
            let cut = text.index(text.startIndex, offsetBy: 30)
            return [Data(text[..<cut].utf8), Data(text[cut...].utf8)]
        })
        defer { server.stop() }
        let home = Home(url: dir)
        let split = try await SocketClient.pairCode(home: home)
        XCTAssertEqual(split, code)
        chunked.update { $0 = true }
        let viaChunks = try await SocketClient.pairCode(home: home)
        XCTAssertEqual(viaChunks, code)

        func head(_ headers: String) -> Data { Data("HTTP/1.1 200 OK\r\n\(headers)\r\n\r\n".utf8) }
        // Not whole yet.
        XCTAssertNil(try SocketClient.parse(head("content-length: 5") + Data("ab".utf8)))
        XCTAssertNil(try SocketClient.parse(head("transfer-encoding: chunked") + Data("5\r\nab".utf8)))
        XCTAssertEqual(try SocketClient.parse(head("content-length: 2") + Data("ok".utf8))?.body, Data("ok".utf8))
        // Cut off, or sizes out of range: bad replies.
        for bad: (Data, Bool) in [
            (head("content-length: 5") + Data("ab".utf8), true),
            (head("content-length: -1"), false),
            (head("content-length: \(SocketClient.maxReplyBytes + 1)"), false),
            (head("transfer-encoding: chunked") + Data("-5\r\nab\r\n".utf8), false),
            (head("transfer-encoding: chunked") + Data("FFFFFFFF\r\n".utf8), false),
            (head("transfer-encoding: chunked") + Data("zz\r\n".utf8), false),
            (Data("garbage\r\n\r\n".utf8), false),
        ] {
            XCTAssertThrowsError(try SocketClient.parse(bad.0, closed: bad.1)) {
                XCTAssertEqual($0 as? ClientError, .badReply)
            }
        }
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

        // The overall limit is enforced, not left to the idle timer: a reply
        // that starts but never finishes ends at the limit.
        let hang = StubStream()
        StubProtocol.reset { _ in .stream(hang) }
        let started = Date()
        do {
            _ = try await client.perform(
                URLRequest(url: URL(string: "http://127.0.0.1:\(ClientFixture.port)/api/pages")!),
                limit: RequestLimit(overall: 0.3, idle: 30))
            XCTFail("the overall limit must end the request")
        } catch let error as ClientError {
            XCTAssertEqual(error, .timedOut)
        }
        XCTAssertLessThan(Date().timeIntervalSince(started), 3)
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

    /// A stream refused even after a fresh pairing waits the long interval
    /// before pairing again, so the follower doesn't pair every 5 s.
    func testFollowerBacksOffAfterUnauthorized() async throws {
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/events": return .json("{\"code\":\"unauthorized\",\"detail\":\"unauthorized\"}", status: 401)
            default: return .json("{}")
            }
        }
        let ended = try await followBriefly()
        XCTAssertEqual(ended, [.unauthorized])
        XCTAssertEqual(StubProtocol.requests.filter { $0.path == "/api/events" }.count, 2)
        XCTAssertEqual(fixture.socketRequests("/pair-codes").count, 2)
        XCTAssertEqual(FollowerTiming.standard.unauthorizedReconnect, .seconds(60))
    }

    /// Other failures keep the short reconnect.
    func testFollowerRetriesOtherFailuresSoon() async throws {
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/events": return .json("{\"code\":\"unavailable\"}", status: 503)
            default: return .json("{}")
            }
        }
        let ended = try await followBriefly()
        XCTAssertGreaterThanOrEqual(ended.count, 3, "\(ended)")
        XCTAssert(ended.allSatisfy { $0 == .refused(status: 503, code: nil) }, "\(ended)")
    }

    /// Runs a follower for 800 ms with 10 ms reconnects and a 30 s wait
    /// after `unauthorized`; the errors its stream ended with.
    private func followBriefly() async throws -> [ClientError] {
        var timing = FollowerTiming()
        timing.firstReconnect = .milliseconds(10)
        timing.maxReconnect = .milliseconds(10)
        timing.unauthorizedReconnect = .seconds(30)
        let ended = Box<[ClientError]>([])
        let follower = Follower(client: fixture.client(), timing: timing)
        let run = Task {
            await follower.run { event in
                if case .streamEnded(let error) = event { ended.update { $0.append(error) } }
            }
        }
        try await Task.sleep(for: .milliseconds(800))
        run.cancel()
        await run.value
        return ended.get()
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
