// The menu's two calls on the agent socket (D3): `POST /pair-codes` with the
// socket token, for a pairing code it redeems at once on the Owner Channel,
// and `GET /ping`, which proves the owner's service is up before the session
// token is sent to the loopback port (the socket sits in the owner-only
// home; the port can be taken by anyone while the service is down).
// Foundation can't speak HTTP over a Unix socket, so this writes one
// HTTP/1.1 request by hand, as the CLI's client does. The code is returned to
// the caller only; it is never logged or written anywhere.
import Foundation

public enum SocketClient {
    /// The longest reply read.
    static let maxReplyBytes = 64 * 1024

    /// A fresh one-use pairing code. The token file is read afresh for each
    /// try; a 401 is tried once more with it read again, since the service
    /// may have restarted with a new token between the read and the request.
    /// Each try must finish within `limit` seconds.
    public static func pairCode(home: Home, limit: TimeInterval = 10) async throws -> String {
        let reply = try await callRetrying(home: home, method: "POST", path: "/pair-codes", limit: limit)
        struct PairCode: Decodable { let code: String }
        guard let code = try? JSONDecoder().decode(PairCode.self, from: reply.body).code, isSecret(code) else {
            throw ClientError.badReply
        }
        return code
    }

    /// Whether the service on `home`'s socket answers `GET /ping`: returns
    /// when it does, throws otherwise. Same token rules as `pairCode`.
    public static func ping(home: Home, limit: TimeInterval = 10) async throws {
        _ = try await callRetrying(home: home, method: "GET", path: "/ping", limit: limit)
    }

    struct Reply {
        let status: Int
        let body: Data
    }

    /// One call, tried once more with the token read again after a 401.
    private static func callRetrying(home: Home, method: String, path: String, limit: TimeInterval) async throws -> Reply {
        do {
            return try await call(home: home, method: method, path: path, limit: limit)
        } catch ClientError.unauthorized {
            return try await call(home: home, method: method, path: path, limit: limit)
        }
    }

    /// One `<method> <path>` with an empty body. 2xx is returned, 401 is
    /// `unauthorized`, anything else `refused` with the reply's code.
    static func call(home: Home, method: String, path: String, limit: TimeInterval) async throws -> Reply {
        let socket = home.socketPath
        guard socket.utf8.count <= Home.socketPathMax else { throw ClientError.unreachable }
        let token = try home.readSocketToken()
        // The token is checked for a header-safe shape, so it can't break
        // the request it rides in.
        guard !token.isEmpty, token.utf8.allSatisfy({ $0 > 0x20 && $0 < 0x7f }) else { throw ClientError.unreachable }
        let request = "\(method) \(path) HTTP/1.1\r\nHost: localhost\r\nX-Agent-Office-Token: \(token)\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        let reply = try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Reply, Error>) in
            DispatchQueue.global().async {
                continuation.resume(with: Result { try exchange(socket: socket, request: Data(request.utf8), limit: limit) })
            }
        }
        switch reply.status {
        case 200..<300: return reply
        case 401: throw ClientError.unauthorized
        default: throw ClientError.refused(status: reply.status, code: errorCode(reply.body))
        }
    }

    /// Connects, writes `request`, and reads the reply until the socket
    /// closes or the body is whole, within `limit` seconds in all.
    private static func exchange(socket path: String, request: Data, limit: TimeInterval) throws -> Reply {
        let deadline = Date().addingTimeInterval(limit)
        let fd = Darwin.socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else { throw ClientError.unreachable }
        defer { close(fd) }
        var on: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        setTimeouts(fd, seconds: limit)

        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let bytes = Array(path.utf8)
        guard bytes.count < MemoryLayout.size(ofValue: addr.sun_path) else { throw ClientError.unreachable }
        withUnsafeMutableBytes(of: &addr.sun_path) { raw in
            raw.copyBytes(from: bytes)
            raw[bytes.count] = 0
        }
        let size = socklen_t(MemoryLayout<sockaddr_un>.size)
        let connected = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(fd, $0, size) }
        }
        guard connected == 0 else { throw ClientError.unreachable }

        var sent = 0
        while sent < request.count {
            let n = request.withUnsafeBytes { write(fd, $0.baseAddress! + sent, request.count - sent) }
            if n <= 0 { throw Date() >= deadline ? ClientError.timedOut : ClientError.unreachable }
            sent += n
        }

        var data = Data()
        var buffer = [UInt8](repeating: 0, count: 4096)
        while true {
            if let reply = try parse(data) { return reply }
            let remaining = deadline.timeIntervalSinceNow
            guard remaining > 0 else { throw ClientError.timedOut }
            setTimeouts(fd, seconds: remaining)
            let n = read(fd, &buffer, buffer.count)
            if n < 0 { throw errno == EAGAIN || errno == EWOULDBLOCK ? ClientError.timedOut : ClientError.unreachable }
            if n == 0 {
                guard let reply = try parse(data, closed: true) else { throw ClientError.badReply }
                return reply
            }
            data.append(buffer, count: n)
            guard data.count <= maxReplyBytes else { throw ClientError.badReply }
        }
    }

    private static func setTimeouts(_ fd: Int32, seconds: TimeInterval) {
        let whole = max(seconds, 0.001)
        var tv = timeval(tv_sec: Int(whole), tv_usec: Int32((whole - Double(Int(whole))) * 1_000_000))
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
    }

    /// The reply in `data` once it is whole: by `Content-Length`, by the
    /// last chunk, or, when the server has closed, whatever came.
    static func parse(_ data: Data, closed: Bool = false) throws -> Reply? {
        guard let split = data.range(of: Data("\r\n\r\n".utf8)) else {
            if closed { throw ClientError.badReply }
            return nil
        }
        let lines = String(decoding: data[..<split.lowerBound], as: UTF8.self).components(separatedBy: "\r\n")
        let statusParts = lines[0].split(separator: " ")
        guard statusParts.count >= 2, statusParts[0].hasPrefix("HTTP/1."), let status = Int(statusParts[1]) else {
            throw ClientError.badReply
        }
        var length: Int?
        var chunked = false
        for line in lines.dropFirst() {
            guard let colon = line.firstIndex(of: ":") else { continue }
            let name = line[..<colon].lowercased()
            let value = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
            if name == "content-length" {
                guard let n = Int(value), (0...maxReplyBytes).contains(n) else { throw ClientError.badReply }
                length = n
            }
            if name == "transfer-encoding", value.lowercased().contains("chunked") { chunked = true }
        }
        let body = data[split.upperBound...]
        if chunked {
            guard let decoded = try dechunk(Data(body)) else {
                if closed { throw ClientError.badReply }
                return nil
            }
            return Reply(status: status, body: decoded)
        }
        if let length {
            guard body.count >= length else {
                if closed { throw ClientError.badReply }
                return nil
            }
            return Reply(status: status, body: Data(body.prefix(length)))
        }
        return closed ? Reply(status: status, body: Data(body)) : nil
    }

    /// A chunked body, or `nil` until its last chunk has arrived.
    private static func dechunk(_ data: Data) throws -> Data? {
        var out = Data()
        var at = data.startIndex
        let crlf = Data("\r\n".utf8)
        while true {
            guard let lineEnd = data.range(of: crlf, in: at..<data.endIndex) else { return nil }
            let sizeText = String(decoding: data[at..<lineEnd.lowerBound], as: UTF8.self)
                .split(separator: ";").first.map(String.init) ?? ""
            guard let size = Int(sizeText.trimmingCharacters(in: .whitespaces), radix: 16),
                  (0...maxReplyBytes).contains(size), out.count + size <= maxReplyBytes
            else { throw ClientError.badReply }
            let start = lineEnd.upperBound
            if size == 0 { return out }
            guard data.distance(from: start, to: data.endIndex) >= size + 2 else { return nil }
            let end = data.index(start, offsetBy: size)
            out.append(data[start..<end])
            at = data.index(end, offsetBy: 2)
        }
    }

    /// The `code` of a `{code, detail}` reply, when it is one.
    static func errorCode(_ body: Data) -> String? {
        struct Refusal: Decodable { let code: String }
        return try? JSONDecoder().decode(Refusal.self, from: body).code
    }
}

/// Whether `s` has the shape of the service's secrets (pairing codes and
/// session tokens): 43 characters of unpadded base64url.
func isSecret(_ s: String) -> Bool {
    s.utf8.count == 43 && s.utf8.allSatisfy {
        ($0 >= UInt8(ascii: "a") && $0 <= UInt8(ascii: "z")) || ($0 >= UInt8(ascii: "A") && $0 <= UInt8(ascii: "Z"))
            || ($0 >= UInt8(ascii: "0") && $0 <= UInt8(ascii: "9")) || $0 == UInt8(ascii: "-") || $0 == UInt8(ascii: "_")
    }
}
