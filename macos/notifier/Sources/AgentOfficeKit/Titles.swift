// Page titles in the menu (D8): agent-written text, so it is made one plain
// line before it becomes a menu item title, which is never parsed as markup.
import Foundation

/// The longest title the menu shows, in characters, "…" included.
public let titleLimit = 50

/// `title` as one line: each run of whitespace (newlines and tabs included)
/// one space, control characters and the Unicode bidi controls removed,
/// trimmed, and cut to `limit` characters ending in "…".
public func cleanTitle(_ title: String, limit: Int = titleLimit) -> String {
    let line = cleanLine(title)
    guard line.count > limit else { return line }
    return String(line.prefix(max(0, limit - 1))).trimmingCharacters(in: .whitespaces) + "…"
}

/// `text` as one plain line, as `cleanTitle` makes it, but not cut. For
/// other short text from a reply shown in the menu, such as a version.
public func cleanLine(_ text: String) -> String {
    var out = String.UnicodeScalarView()
    var space = false
    for scalar in text.unicodeScalars {
        if scalar.properties.isWhitespace {
            space = !out.isEmpty
        } else if scalar.properties.generalCategory == .control || isBidiControl(scalar) {
            continue
        } else {
            if space { out.append(" ") }
            space = false
            out.append(scalar)
        }
    }
    return String(out)
}

/// U+200E, U+200F, U+202A–U+202E and U+2066–U+2069, which can reorder the
/// text around them.
private func isBidiControl(_ scalar: Unicode.Scalar) -> Bool {
    switch scalar.value {
    case 0x200E, 0x200F, 0x202A...0x202E, 0x2066...0x2069: return true
    default: return false
    }
}
