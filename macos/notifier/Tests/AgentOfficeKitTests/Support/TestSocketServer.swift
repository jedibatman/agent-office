// A stand-in for the service's agent socket: an AF_UNIX listener in a temp
// folder, on its own thread, that records each HTTP/1.1 request and answers
// from a script. Tests never touch the real service's socket.
import Foundation

/// One request as the test server read it.
struct SocketRequest: Sendable {
    let method: String
    let path: String
    let headers: [String: String]
    let body: Data

    func header(_ name: String) -> String? {
        headers.first { $0.key.caseInsensitiveCompare(name) == .orderedSame }?.value
    }
}

final class TestSocketServer: @unchecked Sendable {
    let path: String
    private let fd: Int32
    private let lock = NSLock()
    private var recorded: [SocketRequest] = []
    private var stopped = false
    private let reply: @Sendable (SocketRequest) -> (status: Int, body: String)
    private let rawReply: (@Sendable (SocketRequest) -> [Data])?
    private let done = DispatchSemaphore(value: 0)

    /// Listens on `path` and answers each request with `reply`.
    /// With `rawReply`, the reply is its pieces written as given, 30 ms
    /// apart, in place of `reply`'s.
    init(
        path: String,
        reply: @escaping @Sendable (SocketRequest) -> (status: Int, body: String) = { _ in (404, "{}") },
        rawReply: (@Sendable (SocketRequest) -> [Data])? = nil
    ) throws {
        self.path = path
        self.reply = reply
        self.rawReply = rawReply
        unlink(path)
        fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else { throw POSIXError(.EIO) }
        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let bytes = Array(path.utf8)
        guard bytes.count < MemoryLayout.size(ofValue: addr.sun_path) else {
            close(fd)
            throw POSIXError(.ENAMETOOLONG)
        }
        withUnsafeMutableBytes(of: &addr.sun_path) { raw in
            raw.copyBytes(from: bytes)
            raw[bytes.count] = 0
        }
        let size = socklen_t(MemoryLayout<sockaddr_un>.size)
        let listening = fd
        let bound = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(listening, $0, size) }
        }
        guard bound == 0, listen(fd, 8) == 0 else {
            close(fd)
            throw POSIXError(.EADDRINUSE)
        }
        let thread = Thread { [self] in serve() }
        thread.start()
    }

    /// Every request so far, in order.
    var requests: [SocketRequest] {
        lock.lock()
        defer { lock.unlock() }
        return recorded
    }

    func stop() {
        lock.lock()
        let already = stopped
        stopped = true
        lock.unlock()
        if already { return }
        done.wait()
        close(fd)
        unlink(path)
    }

    private var isStopped: Bool {
        lock.lock()
        defer { lock.unlock() }
        return stopped
    }

    private func serve() {
        defer { done.signal() }
        while !isStopped {
            var poller = pollfd(fd: fd, events: Int16(POLLIN), revents: 0)
            guard poll(&poller, 1, 50) > 0 else { continue }
            let conn = accept(fd, nil, nil)
            guard conn >= 0 else { continue }
            handle(conn)
            close(conn)
        }
    }

    private func handle(_ conn: Int32) {
        var timeout = timeval(tv_sec: 5, tv_usec: 0)
        setsockopt(conn, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
        var data = Data()
        var buffer = [UInt8](repeating: 0, count: 4096)
        let separator = Data("\r\n\r\n".utf8)
        var head: [String] = []
        var bodyStart = 0
        var length = 0
        while true {
            let n = read(conn, &buffer, buffer.count)
            if n <= 0 { return }
            data.append(buffer, count: n)
            if head.isEmpty, let range = data.range(of: separator) {
                head = String(decoding: data[..<range.lowerBound], as: UTF8.self)
                    .components(separatedBy: "\r\n")
                bodyStart = range.upperBound
                for line in head.dropFirst() where line.lowercased().hasPrefix("content-length:") {
                    length = Int(line.dropFirst("content-length:".count).trimmingCharacters(in: .whitespaces)) ?? 0
                }
            }
            if !head.isEmpty, data.count - bodyStart >= length { break }
        }
        let start = head[0].split(separator: " ")
        var headers: [String: String] = [:]
        for line in head.dropFirst() {
            guard let colon = line.firstIndex(of: ":") else { continue }
            headers[String(line[..<colon])] = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
        }
        let request = SocketRequest(
            method: start.count > 0 ? String(start[0]) : "",
            path: start.count > 1 ? String(start[1]) : "",
            headers: headers,
            body: data.subdata(in: bodyStart..<(bodyStart + length)))
        lock.lock()
        recorded.append(request)
        lock.unlock()
        if let rawReply {
            for (i, piece) in rawReply(request).enumerated() {
                if i > 0 { usleep(30_000) }
                _ = piece.withUnsafeBytes { write(conn, $0.baseAddress, $0.count) }
            }
            return
        }
        let (status, body) = reply(request)
        let bodyBytes = Array(body.utf8)
        let text = "HTTP/1.1 \(status) X\r\ncontent-type: application/json\r\ncontent-length: \(bodyBytes.count)\r\nconnection: close\r\n\r\n"
        let out = Array(text.utf8) + bodyBytes
        _ = out.withUnsafeBytes { write(conn, $0.baseAddress, $0.count) }
    }
}
