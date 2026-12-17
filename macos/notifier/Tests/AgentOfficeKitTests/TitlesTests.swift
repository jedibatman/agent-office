// Page titles in the menu (status-menu, "Page Titles Are Cleaned"): agent-
// written text, so whitespace runs become one space, control characters and
// the bidi controls go, and the result is trimmed and cut at 50 characters.
import AgentOfficeKit
import XCTest

final class TitlesTests: XCTestCase {
    func testCleanTitleRemovesControlsAndBidiAndCuts() {
        let long = "Release\nnotes\tfor\u{202E} the\u{0007} next build " + String(repeating: "x", count: 80)
        let cleaned = cleanTitle(long)
        XCTAssertEqual(cleaned.count, 50)
        XCTAssertTrue(cleaned.hasSuffix("…"))
        XCTAssertTrue(cleaned.hasPrefix("Release notes for the next build xxx"))
        for banned in ["\n", "\t", "\u{202E}", "\u{0007}"] {
            XCTAssertFalse(cleaned.contains(banned), banned.debugDescription)
        }

        // Every bidi control named in D8 goes, and every control character.
        let bidi: [Unicode.Scalar] = [0x200E, 0x200F, 0x202A, 0x202B, 0x202C, 0x202D, 0x202E, 0x2066, 0x2067, 0x2068, 0x2069]
            .map { Unicode.Scalar($0)! }
        let controls: [Unicode.Scalar] = [0x00, 0x1B, 0x7F, 0x85, 0x9F].map { Unicode.Scalar($0)! }
        for scalar in bidi + controls {
            XCTAssertEqual(cleanTitle("a\(Character(scalar))b"), scalar.properties.isWhitespace ? "a b" : "ab", String(scalar.value, radix: 16))
        }

        // Runs of whitespace of any kind are one space; the ends are trimmed.
        XCTAssertEqual(cleanTitle("  one \r\n\t two\u{2028}three\u{00A0}four  "), "one two three four")
        // Short titles are kept whole; exactly 50 is not cut.
        XCTAssertEqual(cleanTitle("Pick a name"), "Pick a name")
        let fifty = String(repeating: "y", count: 50)
        XCTAssertEqual(cleanTitle(fifty), fifty)
        XCTAssertEqual(cleanTitle(fifty + "z"), String(repeating: "y", count: 49) + "…")
        // Characters, not bytes: an emoji counts once.
        XCTAssertEqual(cleanTitle(String(repeating: "👍", count: 60)).count, 50)
        // Nothing left: empty.
        XCTAssertEqual(cleanTitle("\u{202E}\n\u{0007}"), "")
        // Markup is plain text, kept as written.
        XCTAssertEqual(cleanTitle("<b>bold</b> & *x*"), "<b>bold</b> & *x*")
        XCTAssertEqual(titleLimit, 50)
        // Another limit, for other text.
        XCTAssertEqual(cleanTitle(String(repeating: "d", count: 81), limit: 80), String(repeating: "d", count: 79) + "…")
        XCTAssertEqual(cleanTitle(String(repeating: "d", count: 80), limit: 80).count, 80)
    }
}
