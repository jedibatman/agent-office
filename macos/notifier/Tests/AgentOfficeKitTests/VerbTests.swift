import AgentOfficeKit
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
}
