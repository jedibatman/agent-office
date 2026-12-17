// The app's CLI runner: argv items with no shell, the environment passed
// through, the limit enforced, and failure text for an alert. It runs
// harmless system programs in place of `agent-office`.
@testable import AgentOfficeKit
import Foundation
import XCTest

final class CliRunnerTests: XCTestCase {
    func testRunPassesArgvItemsWithoutShell() async {
        let command = CliCommand(arguments: ["%s|", "a b", "$HOME", "-- x"], limit: 10)
        let outcome = await CliRunner.run(command, program: "/usr/bin/printf")
        XCTAssertTrue(outcome.succeeded)
        XCTAssertEqual(String(decoding: outcome.stdout, as: UTF8.self), "a b|$HOME|-- x|")
    }

    func testEnvironmentPassesThrough() async {
        let previous = getenv("AGENT_OFFICE_HOME").map { String(cString: $0) }
        setenv("AGENT_OFFICE_HOME", "/tmp/aok-env-check", 1)
        defer {
            if let previous { setenv("AGENT_OFFICE_HOME", previous, 1) } else { unsetenv("AGENT_OFFICE_HOME") }
        }
        let outcome = await CliRunner.run(CliCommand(arguments: [], limit: 10), program: "/usr/bin/env")
        XCTAssertTrue(String(decoding: outcome.stdout, as: UTF8.self).contains("AGENT_OFFICE_HOME=/tmp/aok-env-check\n"))
    }

    func testStopsACommandPastItsLimit() async {
        let started = Date()
        let outcome = await CliRunner.run(CliCommand(arguments: ["30"], limit: 0.3), program: "/bin/sleep")
        XCTAssertTrue(outcome.timedOut)
        XCTAssertNil(outcome.status)
        XCTAssertFalse(outcome.succeeded)
        XCTAssertLessThan(Date().timeIntervalSince(started), 5)
        XCTAssertEqual(
            outcome.failureDetail(CliCommand(arguments: ["service", "stop"], limit: 10)),
            "agent-office service stop didn't finish within 10 s.")
    }

    func testRunsLeaveNoOpenDescriptors() async {
        func openDescriptors() -> Int {
            (try? FileManager.default.contentsOfDirectory(atPath: "/dev/fd").count) ?? -1
        }
        // One run first, so lazily opened files (/dev/null) are counted.
        _ = await CliRunner.run(CliCommand(arguments: ["x"], limit: 10), program: "/bin/echo")
        let before = openDescriptors()
        for _ in 0..<50 {
            _ = await CliRunner.run(CliCommand(arguments: ["x"], limit: 10), program: "/bin/echo")
        }
        XCTAssertLessThanOrEqual(openDescriptors(), before + 2)
    }

    func testMissingProgramFails() async {
        let outcome = await CliRunner.run(.serviceStatus, program: "/nonexistent/agent-office")
        XCTAssertNil(outcome.status)
        XCTAssertFalse(outcome.succeeded)
        XCTAssertEqual(outcome.failureDetail(.serviceStatus), "agent-office service status couldn't be run.")
    }

    func testFailureDetailPrefersTheCliError() {
        let stderr = """
            {"code":"not_installed","detail":"run agent-office service install"}
            {"warning":"menu_bootstrap_failed"}

            """
        XCTAssertEqual(
            CliOutcome(status: 1, stderr: Data(stderr.utf8)).failureDetail(.serviceStart),
            "run agent-office service install")
        XCTAssertEqual(
            CliOutcome(status: 2, stderr: Data("error: bad\targs\n".utf8)).failureDetail(.serviceStart), "error: bad args")
        XCTAssertEqual(
            CliOutcome(status: 4).failureDetail(.serviceStart), "agent-office service start exited with status 4.")
    }

    func testLogCodeNamesOnlyTheCommand() {
        XCTAssertEqual(CliCommand.serviceStart.logCode.rawValue, "service_start")
        XCTAssertEqual(MenuAction.openPage("secret-page").command?.logCode.rawValue, "open")
        XCTAssertEqual(MenuAction.openWaiting.command?.logCode.rawValue, "open")
    }
}
