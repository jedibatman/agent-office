import AgentOfficeKit
import Foundation
import XCTest

final class CliPathTests: XCTestCase {
    /// The app runs the `agent-office` beside its own executable
    /// (`Contents/MacOS/agent-office` in the one app), else the one on the
    /// owner's `~/.local/bin`.
    func testCliPathBesideExecutable() throws {
        let fm = FileManager.default
        let dir = fm.temporaryDirectory.appendingPathComponent("cli-path-\(UUID().uuidString)")
        defer { try? fm.removeItem(at: dir) }
        let macos = dir.appendingPathComponent("Agent Office.app/Contents/MacOS")
        try fm.createDirectory(at: macos, withIntermediateDirectories: true)
        let executable = macos.appendingPathComponent("Agent Office")
        let home = dir.appendingPathComponent("user")
        let fallback = home.appendingPathComponent(".local/bin/agent-office").path

        // Nothing beside it: the owner's link.
        XCTAssertEqual(cliPath(executableURL: executable, userHome: home), fallback)

        // A file beside it that can't run: still the link.
        let beside = macos.appendingPathComponent("agent-office")
        try Data("#!/bin/sh\n".utf8).write(to: beside)
        try fm.setAttributes([.posixPermissions: 0o644], ofItemAtPath: beside.path)
        XCTAssertEqual(cliPath(executableURL: executable, userHome: home), fallback)

        // The CLI beside the executable wins.
        try fm.setAttributes([.posixPermissions: 0o755], ofItemAtPath: beside.path)
        XCTAssertEqual(cliPath(executableURL: executable, userHome: home), beside.path)
    }
}
