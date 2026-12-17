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

    func testEchoHeldWhileTheMenuWasOpenIsIgnored() {
        let f = ReopenFilter()
        let t = Date(timeIntervalSince1970: 100)
        f.noteClick(at: t)
        f.noteMenuClosed(at: t.addingTimeInterval(3))
        XCTAssertFalse(f.reopenOpensMenu(at: t.addingTimeInterval(3.01)))
    }

    func testMenuCloseWithNoEchoDueChangesNothing() {
        let f = ReopenFilter()
        let t = Date(timeIntervalSince1970: 100)
        f.noteClick(at: t)
        XCTAssertFalse(f.reopenOpensMenu(at: t.addingTimeInterval(0.02)))
        f.noteMenuClosed(at: t.addingTimeInterval(3))
        XCTAssertTrue(f.reopenOpensMenu(at: t.addingTimeInterval(3.01)))
    }

    func testOwnerOpenUsesUpAMissedEcho() {
        let f = ReopenFilter()
        let t = Date(timeIntervalSince1970: 100)
        f.noteClick(at: t)
        XCTAssertTrue(f.reopenOpensMenu(at: t.addingTimeInterval(5)))
        f.noteMenuClosed(at: t.addingTimeInterval(8))
        XCTAssertTrue(f.reopenOpensMenu(at: t.addingTimeInterval(8.5)))
    }

    func testReopenLaterThanTheWindowOpensMenu() {
        let f = ReopenFilter()
        let t = Date(timeIntervalSince1970: 100)
        f.noteClick(at: t)
        XCTAssertTrue(f.reopenOpensMenu(at: t.addingTimeInterval(ReopenFilter.window)))
    }
}
