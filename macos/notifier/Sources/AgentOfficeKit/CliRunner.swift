// Runs the `agent-office` CLI for the app (D3 "Opening the browser", D9):
// one program and its arguments as separate argv items, never a shell; the
// environment passed through, so `AGENT_OFFICE_HOME` reaches the CLI;
// standard input from /dev/null; and the command's own time limit, after
// which it is stopped (SIGTERM, then SIGKILL after a grace).
//
// Output is read once the CLI has exited. The commands the app runs print
// one short JSON line, far below a pipe's buffer; one that printed more
// would block until its limit and be reported as timed out.
import Foundation

/// How a CLI run ended.
public struct CliOutcome: Equatable, Sendable {
    /// The exit status, or nil when it couldn't be started or was stopped
    /// by a signal.
    public let status: Int32?
    public let stdout: Data
    public let stderr: Data
    /// It ran past its limit and was stopped.
    public let timedOut: Bool

    public init(status: Int32?, stdout: Data = Data(), stderr: Data = Data(), timedOut: Bool = false) {
        self.status = status
        self.stdout = stdout
        self.stderr = stderr
        self.timedOut = timedOut
    }

    public var succeeded: Bool { status == 0 && !timedOut }

    /// Plain words for an alert when `command` failed: the CLI's own error
    /// `detail` (or `message`) from its last JSON error line on standard
    /// error, else its last other line, else the exit status. Cleaned to one
    /// line and cut at 300 characters. Shown to the owner, never logged.
    public func failureDetail(_ command: CliCommand) -> String {
        let name = (["agent-office"] + command.arguments).joined(separator: " ")
        if timedOut { return "\(name) didn't finish within \(Int(command.limit)) s." }
        guard let status else { return "\(name) couldn't be run." }
        let lines = String(decoding: stderr, as: UTF8.self).split(whereSeparator: \.isNewline).reversed()
        for line in lines {
            let text = String(line)
            if let object = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any] {
                // `{"warning": <code>}` lines are about the menu job, not the failure.
                if let detail = (object["detail"] ?? object["message"]) as? String, !detail.isEmpty {
                    return cleanTitle(detail, limit: 300)
                }
                continue
            }
            let plain = cleanTitle(text, limit: 300)
            if !plain.isEmpty { return plain }
        }
        return "\(name) exited with status \(status)."
    }
}

public enum CliRunner {
    /// How long a stopped command gets after SIGTERM before SIGKILL.
    public static let killGrace: TimeInterval = 2

    /// Runs `program` with `command`'s arguments and limit.
    public static func run(_ command: CliCommand, program: String) async -> CliOutcome {
        await withCheckedContinuation { continuation in
            let run = Run(continuation)
            let process = run.process
            process.executableURL = URL(fileURLWithPath: program)
            process.arguments = command.arguments
            process.standardInput = FileHandle.nullDevice
            process.standardOutput = run.out
            process.standardError = run.err
            process.terminationHandler = { _ in run.finish() }
            do {
                try process.run()
            } catch {
                run.finish(CliOutcome(status: nil))
                return
            }
            DispatchQueue.global().asyncAfter(deadline: .now() + command.limit) { run.stop() }
        }
    }
}

extension CliCommand {
    /// The command's words before any flag or `--`, joined by `_`
    /// (`service_start`, `open`): for log lines, so a page id never reaches
    /// one.
    public var logCode: LogCode {
        let words = arguments.prefix { word in !word.isEmpty && word.utf8.allSatisfy { $0 >= 97 && $0 <= 122 } }
        return LogCode(words.joined(separator: "_")) ?? .refused
    }
}

/// One run: the process, its pipes and the continuation, resumed once.
private final class Run: @unchecked Sendable {
    let process = Process()
    let out = Pipe()
    let err = Pipe()
    private let lock = NSLock()
    private var continuation: CheckedContinuation<CliOutcome, Never>?
    private var timedOut = false

    init(_ continuation: CheckedContinuation<CliOutcome, Never>) {
        self.continuation = continuation
    }

    /// The process exited: read what it wrote and resume.
    func finish() {
        let status = process.terminationReason == .exit ? process.terminationStatus : nil
        let stdout = drain(out.fileHandleForReading)
        let stderr = drain(err.fileHandleForReading)
        // Both read ends, or every run would leave two descriptors open.
        try? out.fileHandleForReading.close()
        try? err.fileHandleForReading.close()
        lock.lock()
        let timedOut = self.timedOut
        lock.unlock()
        finish(CliOutcome(status: timedOut ? nil : status, stdout: stdout, stderr: stderr, timedOut: timedOut))
    }

    func finish(_ outcome: CliOutcome) {
        lock.lock()
        let continuation = self.continuation
        self.continuation = nil
        lock.unlock()
        continuation?.resume(returning: outcome)
    }

    /// The limit passed: stop it if it still runs.
    func stop() {
        guard process.isRunning else { return }
        lock.lock()
        timedOut = true
        lock.unlock()
        process.terminate()
        let pid = process.processIdentifier
        DispatchQueue.global().asyncAfter(deadline: .now() + CliRunner.killGrace) { [self] in
            if process.isRunning { kill(pid, SIGKILL) }
        }
    }
}

/// What is left in a pipe, without waiting: a child the CLI started may
/// still hold the write end open.
private func drain(_ handle: FileHandle, limit: Int = 1 << 20) -> Data {
    let fd = handle.fileDescriptor
    _ = fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK)
    var data = Data()
    var buffer = [UInt8](repeating: 0, count: 4096)
    while data.count < limit {
        let n = read(fd, &buffer, buffer.count)
        guard n > 0 else { break }
        data.append(buffer, count: n)
    }
    return data
}
