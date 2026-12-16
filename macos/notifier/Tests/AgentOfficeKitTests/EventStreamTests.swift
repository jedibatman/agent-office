// The parser for `GET /api/events` (status-menu, "The Menu Stays Current
// From the Event Stream"). The service sends each envelope as one `data:`
// line with its `seq` as the SSE id, a `resync` envelope with no id, and an
// empty comment as a keep-alive every 15 s.
import AgentOfficeKit
import Foundation
import XCTest

final class EventStreamTests: XCTestCase {
    func testEventStreamParsesEnvelopesAndResync() throws {
        var parser = EventStreamParser()
        let changed = "{\"boot\":\"01JBOOT\",\"seq\":7,\"event\":{\"type\":\"page_changed\",\"page\":\"p\",\"version\":1,\"revision\":2,\"session\":\"s\"}}"
        let event = "id: 7\ndata: \(changed)\n\n"
        let cut = event.index(event.startIndex, offsetBy: 30)

        // A keep-alive comment yields nothing.
        XCTAssertEqual(try parser.feed(Data(":\n\n".utf8)), [])
        XCTAssertEqual(try parser.feed(Data(": keep-alive\n\n".utf8)), [])
        // An event split across two chunks yields once, when it is whole.
        XCTAssertEqual(try parser.feed(Data(event[..<cut].utf8)), [])
        let first = try parser.feed(Data(event[cut...].utf8))
        XCTAssertEqual(first, [Envelope(boot: "01JBOOT", seq: 7, type: "page_changed")])
        XCTAssertEqual(first.first?.isResync, false)
        // Then the resync envelope, which carries no SSE id.
        let resync = try parser.feed(Data("data: {\"boot\":\"01JBOOT\",\"seq\":7,\"event\":{\"type\":\"resync\"}}\n\n".utf8))
        XCTAssertEqual(resync, [Envelope(boot: "01JBOOT", seq: 7, type: "resync")])
        XCTAssertEqual(resync.first?.isResync, true)

        // CRLF line ends, a split between CR and LF, and two events in one
        // chunk.
        let twice = "data: {\"boot\":\"b\",\"seq\":8,\"event\":{\"type\":\"update_changed\"}}\r\n\r\ndata: {\"boot\":\"b\",\"seq\":9,\"event\":{\"type\":\"setting_changed\",\"unattended\":true}}\r"
        XCTAssertEqual(try parser.feed(Data(twice.utf8)), [Envelope(boot: "b", seq: 8, type: "update_changed")])
        XCTAssertEqual(try parser.feed(Data("\n\r\n".utf8)), [Envelope(boot: "b", seq: 9, type: "setting_changed")])

        // A type the menu doesn't know still counts as an event; data that
        // isn't an envelope is dropped.
        XCTAssertEqual(
            try parser.feed(Data("data: {\"boot\":\"b\",\"seq\":10,\"event\":{\"type\":\"something_new\"}}\n\n".utf8)),
            [Envelope(boot: "b", seq: 10, type: "something_new")])
        XCTAssertEqual(try parser.feed(Data("data: not json\n\nevent: x\n\n".utf8)), [])
    }

    /// A line or an event longer than 1 MiB ends the stream as a bad reply,
    /// so a stream can't grow the menu's memory without bound.
    func testEventStreamCapsLinesAndEvents() throws {
        XCTAssertEqual(EventStreamParser.maxEventBytes, 1 << 20)
        var parser = EventStreamParser()
        let long = Data(repeating: UInt8(ascii: "a"), count: EventStreamParser.maxEventBytes)
        XCTAssertEqual(try parser.feed(Data("data: ".utf8) + long.prefix(1000)), [])
        XCTAssertThrowsError(try parser.feed(long)) { XCTAssertEqual($0 as? ClientError, .badReply) }

        // Many short data lines that add up past the cap, with no blank line.
        var lines = EventStreamParser()
        let line = Data(("data: " + String(repeating: "b", count: 1000) + "\n").utf8)
        var chunk = Data()
        for _ in 0..<1100 { chunk.append(line) }
        XCTAssertThrowsError(try lines.feed(chunk)) { XCTAssertEqual($0 as? ClientError, .badReply) }
    }
}
