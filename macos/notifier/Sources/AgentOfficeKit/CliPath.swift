// Where the app finds the `agent-office` CLI it runs.
import Foundation

/// The `agent-office` CLI for the app whose main executable is
/// `executableURL`: the one beside it (`Contents/MacOS/agent-office`, in the
/// one app) when that is executable, else `~/.local/bin/agent-office` under
/// `userHome`. The CLI finds its own home (`AGENT_OFFICE_HOME`, else the
/// default), so none is passed.
public func cliPath(
    executableURL: URL,
    userHome: URL,
    isExecutable: (String) -> Bool = { FileManager.default.isExecutableFile(atPath: $0) }
) -> String {
    let beside = executableURL.deletingLastPathComponent().appendingPathComponent("agent-office").path
    if isExecutable(beside) { return beside }
    return userHome.appendingPathComponent(".local/bin/agent-office").path
}
