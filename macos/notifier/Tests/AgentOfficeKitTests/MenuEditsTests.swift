// Editing an open menu in place (status-menu, "An Open Menu Changes in
// Place"; keep-menu-open-on-check D7).
import AgentOfficeKit
import Foundation
import XCTest

final class MenuEditsTests: XCTestCase {
    /// States whose menus differ in their items.
    static let states: [MenuState] = {
        var states: [MenuState] = []
        for pages in [[], [("a", "A", 60.0)], [("b", "B", 10.0), ("a", "A", 60.0)], [("a", "A", 5.0), ("b", "B", 10.0), ("c", "C", 90.0)]] {
            for updates in [
                Fixture.updates(),
                Fixture.updates(latest: "0.2.0", available: true),
                Fixture.updates(lastError: ("fetch_failed", "timed out"), latest: "0.2.0", available: true, plistOutdated: true),
                Fixture.updates(latest: "0.2.0", available: true, installing: "0.2.0"),
            ] {
                states.append(Fixture.state(pages: Fixture.pages(pages), updates: updates))
            }
        }
        var refused = Fixture.state(updates: Fixture.updates(latest: "0.2.0", available: true))
        refused.finished(.installUpdate, .failure(.refused(status: 409, code: "run_open")))
        var failed = Fixture.state()
        failed.began(.checkUpdates)
        failed.finished(.checkUpdates, .failure(.timedOut))
        return states + [refused, failed]
    }()

    /// Applies the edits as the app does; what stayed keeps its lower-case
    /// mark, what went in is marked new.
    func apply(_ edits: [MenuEdit], to old: [String], new: [String]) -> [(id: String, isNew: Bool)] {
        var items = old.map { (id: $0, isNew: false) }
        for edit in edits {
            switch edit {
            case .remove(let index): items.remove(at: index)
            case .insert(let index): items.insert((id: new[index], isNew: true), at: index)
            }
        }
        return items
    }

    func testMenuEditsApplyInOrder() {
        let cases: [([String], [String])] = [
            ([], []), ([], ["a", "b"]), (["a", "b"], []), (["a", "b"], ["a", "b"]),
            (["a", "b", "c", "d"], ["x", "b", "y", "d", "z"]), (["a", "b", "c"], ["c", "a", "b"]),
            (["a", "a"], ["a"]),
        ]
        for (old, new) in cases {
            XCTAssertEqual(apply(menuEdits(from: old, to: new), to: old, new: new).map(\.id), new, "\(old) to \(new)")
        }
        XCTAssertEqual(menuEdits(from: ["a", "b", "c", "d"], to: ["a", "x", "d", "y"]), [
            .remove(at: 2), .remove(at: 1), .insert(at: 1), .insert(at: 3),
        ])
    }

    func testMenuEditsKeepSharedItems() {
        XCTAssertEqual(menuEdits(from: ["a", "b"], to: ["a", "b"]), [])
        let items = apply(menuEdits(from: ["a", "b", "c"], to: ["a", "n", "c"]), to: ["a", "b", "c"], new: ["a", "n", "c"])
        XCTAssertEqual(items.map(\.isNew), [false, true, false])
    }

    func testCheckNowIsNeverMoved() {
        let menus = Self.states.map { MenuModel.build($0, now: Fixture.now).map(\.id) }
        XCTAssertTrue(menus.allSatisfy { $0.contains("check") })
        for old in menus {
            for new in menus {
                let items = apply(menuEdits(from: old, to: new), to: old, new: new)
                XCTAssertEqual(items.map(\.id), new)
                for id in ["check", "mode", "channel", "unattended", "quit"] {
                    XCTAssertEqual(items.first { $0.id == id }?.isNew, false, id)
                }
            }
        }
    }
}
