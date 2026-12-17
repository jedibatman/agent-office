// The menu's log (status-menu, "Menu Logs Hold No Page Text"): a line is an
// event name, an optional code and an optional status number, and the API
// has no way to pass free text.
@testable import AgentOfficeKit
import Foundation
import XCTest

final class LogTests: XCTestCase {
    override func tearDown() {
        Log.setSink(nil)
    }

    func testLogLinesTakeCodesOnly() throws {
        // A code is 1 to 40 of `a`–`z` and `_`, and nothing else.
        for good in ["unauthorized", "run_open", "a", String(repeating: "x", count: 40)] {
            XCTAssertEqual(LogCode(good)?.rawValue, good)
        }
        for bad in [
            "", String(repeating: "x", count: 41), "Unauthorized", "has space", "a-b", "a1",
            "line\nbreak", "caf\u{e9}", "Fix the release notes", secret("a"),
        ] {
            XCTAssertNil(LogCode(bad), bad)
        }
        // Every event name has the same shape.
        for event in LogEvent.allCases {
            XCTAssertNotNil(LogCode(event.rawValue), event.rawValue)
        }

        let lines = Box<[String]>([])
        Log.setSink { line in lines.update { $0.append(line) } }
        Log.event(.paired)
        Log.event(.requestFailed, code: LogCode("unauthorized"), status: 401)
        Log.event(.streamEnded, code: .timedOut)
        let logged = lines.get()
        XCTAssertEqual(logged.count, 3)
        let shape = try NSRegularExpression(pattern: "^\\S+ event=[a-z_]+( code=[a-z_]{1,40})?( status=[0-9]+)?$")
        for line in logged {
            let range = NSRange(line.startIndex..., in: line)
            XCTAssertNotNil(shape.firstMatch(in: line, range: range), line)
        }
        XCTAssertTrue(logged[0].hasSuffix(" event=paired"), logged[0])
        XCTAssertTrue(logged[1].hasSuffix(" event=request_failed code=unauthorized status=401"), logged[1])
        XCTAssertTrue(logged[2].hasSuffix(" event=stream_ended code=timed_out"), logged[2])
    }
}
