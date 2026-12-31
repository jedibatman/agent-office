@testable import AgentOfficeKit
import XCTest

final class VerbTests: XCTestCase {
    /// The verbs the app's executable takes (status-menu, "Menu App Runs
    /// Under Its Own LaunchAgent"): anything else is a usage error, exit 2.
    func testVerbParsing() {
        XCTAssertEqual(Verb.parse(["menu"]), .success(.menu))
        XCTAssertEqual(Verb.parse(["post", "p", "t"]), .success(.post(page: "p", title: "t")))
        XCTAssertEqual(Verb.parse(["post-update", "t", "b"]), .success(.postUpdate(title: "t", body: "b")))
        XCTAssertEqual(Verb.parse([]), .success(.open))
        XCTAssertEqual(Verb.parse(["-psn_0_1"]), .success(.open))
        XCTAssertEqual(Verb.parse(["bogus"]), .failure(UsageError()))
        XCTAssertEqual(UsageError.exitCode, 2)

        // Each verb takes exactly its own arguments.
        XCTAssertEqual(Verb.parse(["menu", "x"]), .failure(UsageError()))
        XCTAssertEqual(Verb.parse(["post", "p"]), .failure(UsageError()))
        XCTAssertEqual(Verb.parse(["post", "p", "t", "x"]), .failure(UsageError()))
        XCTAssertEqual(Verb.parse(["post-update", "t"]), .failure(UsageError()))
        // A post needs a page id; an update notice needs a title.
        XCTAssertEqual(Verb.parse(["post", "Not A Page", "t"]), .failure(UsageError()))
        XCTAssertEqual(Verb.parse(["post", "", "t"]), .failure(UsageError()))
        XCTAssertEqual(Verb.parse(["post", String(repeating: "a", count: 65), "t"]), .failure(UsageError()))
        XCTAssertEqual(Verb.parse(["post-update", "", "b"]), .failure(UsageError()))
        XCTAssertEqual(Verb.parse(["post-update", "t", ""]), .success(.postUpdate(title: "t", body: "")))
        // The usage names every verb.
        for verb in ["post <page-id> <title>", "post-update <title> <body>", "menu"] {
            XCTAssertTrue(UsageError.text.contains("agent-office-notifier \(verb)"), verb)
        }
    }

    /// Choosing Keep Questions on Pages (status-menu, "Menu Switches Keep
    /// Questions on Pages") posts the other state, with the standard limit and
    /// no dialog to wait on, and the item shows the reply's state.
    func testKeepQuestionsPostsTheOtherState() async throws {
        let fixture = try ClientFixture()
        defer { fixture.tearDown() }
        StubProtocol.reset { request in
            switch request.path {
            case "/api/pair": return pairReply(token: secret("a"))
            case "/api/settings/ask-on-pages": return .json(request.bodyText)
            default: return .respond(status: 599)
            }
        }
        let client = fixture.client()
        var state = Fixture.state(askOnPages: false)
        func item() -> MenuEntry? { MenuModel.build(state, now: Fixture.now).entry("Keep Questions on Pages") }

        for on in [true, false] {
            XCTAssertEqual(item()?.isChecked, !on)
            let write = try XCTUnwrap(item()?.action?.write)
            state.began(write)
            // It never reads "Confirm on Your Mac…", and keeps its state until the reply.
            XCTAssertEqual(item()?.isEnabled, true)
            XCTAssertEqual(item()?.isChecked, !on)
            state.finished(write, .success(try await client.post(write)))
            XCTAssertEqual(item()?.isChecked, on)
        }
        let sent = StubProtocol.requests.filter { $0.path != "/api/pair" }
        XCTAssertEqual(sent.map { "\($0.method) \($0.path) \($0.bodyText) \(Int($0.timeout))" }, [
            "POST /api/settings/ask-on-pages {\"on\":true} 30",
            "POST /api/settings/ask-on-pages {\"on\":false} 30",
        ])

        // The reply's state is shown, whatever was asked for; a failed write changes nothing.
        let write = OwnerWrite.askOnPages(on: true)
        state.finished(write, .success(OwnerReply(status: 200, body: Data(#"{"on":false}"#.utf8))))
        XCTAssertEqual(item()?.isChecked, false)
        state.finished(write, .failure(.timedOut))
        XCTAssertEqual(item()?.isChecked, false)
    }
}
