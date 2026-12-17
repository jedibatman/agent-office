import XCTest
@testable import AgentOfficeKit

final class ReopenFilterTests: XCTestCase {
    func testReopenWithoutClickOpensMenu() {
        XCTAssertTrue(ReopenFilter().reopenOpensMenu(at: Date(timeIntervalSince1970: 100)))
    }

    func testReopenRightAfterClickIsItsEcho() {
        let f = ReopenFilter()
        let t = Date(timeIntervalSince1970: 100)
        f.noteClick(at: t)
        XCTAssertFalse(f.reopenOpensMenu(at: t.addingTimeInterval(0.02)))
        // The echo is used up: the owner's next open still works.
        XCTAssertTrue(f.reopenOpensMenu(at: t.addingTimeInterval(0.5)))
    }

    func testReopenLaterThanTheWindowOpensMenu() {
        let f = ReopenFilter()
        let t = Date(timeIntervalSince1970: 100)
        f.noteClick(at: t)
        XCTAssertTrue(f.reopenOpensMenu(at: t.addingTimeInterval(ReopenFilter.window)))
    }
}
