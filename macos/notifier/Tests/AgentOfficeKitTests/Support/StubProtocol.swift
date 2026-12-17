// A URLProtocol that answers every request in the test process from a
// script and records what was sent, so the Owner Channel client's tests
// never reach the network, a real service or its port.
import Foundation

/// One request as the stub saw it.
struct StubRequest: Sendable {
    let method: String
    let url: URL
    let headers: [String: String]
    let body: Data
    /// The request's own limit (`URLRequest.timeoutInterval`).
    let timeout: TimeInterval

    var path: String { url.path }
    func header(_ name: String) -> String? {
        headers.first { $0.key.caseInsensitiveCompare(name) == .orderedSame }?.value
    }
    var bodyText: String { String(decoding: body, as: UTF8.self) }
}

/// What the stub answers with.
enum StubReply: Sendable {
    case respond(status: Int, headers: [String: String] = [:], body: Data = Data())
    /// A reply head now, then body chunks pushed through the stream.
    case stream(StubStream)
    /// No reply: the connection fails with this error.
    case fail(URLError.Code)

    static func json(_ text: String, status: Int = 200, headers: [String: String] = [:]) -> StubReply {
        var all = headers
        all["Content-Type"] = "application/json"
        return .respond(status: status, headers: all, body: Data(text.utf8))
    }
}

/// An open reply body the test pushes chunks into.
final class StubStream: @unchecked Sendable {
    private let lock = NSLock()
    private var deliver: (@Sendable (Data?) -> Void)?
    private var pending: [Data?] = []

    func send(_ text: String) { push(Data(text.utf8)) }
    func finish() { push(nil) }

    private func push(_ chunk: Data?) {
        lock.lock()
        if let deliver {
            lock.unlock()
            deliver(chunk)
        } else {
            pending.append(chunk)
            lock.unlock()
        }
    }

    fileprivate func attach(_ deliver: @escaping @Sendable (Data?) -> Void) {
        lock.lock()
        self.deliver = deliver
        let queued = pending
        pending = []
        lock.unlock()
        queued.forEach(deliver)
    }

    fileprivate func detach() {
        lock.lock()
        deliver = nil
        lock.unlock()
    }
}

final class StubProtocol: URLProtocol, @unchecked Sendable {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var handler: (@Sendable (StubRequest) -> StubReply)?
    nonisolated(unsafe) private static var recorded: [StubRequest] = []
    nonisolated(unsafe) private static var stops: [String] = []

    /// Starts a test: forgets what was recorded and answers from `handler`.
    static func reset(_ handler: @escaping @Sendable (StubRequest) -> StubReply) {
        lock.lock()
        defer { lock.unlock() }
        self.handler = handler
        recorded = []
        stops = []
    }

    /// How many loads of `path` were stopped (finished or closed by the
    /// client) so far.
    static func stopped(_ path: String) -> Int {
        lock.lock()
        defer { lock.unlock() }
        return stops.filter { $0 == path }.count
    }

    /// Every request so far, in the order the stub got them.
    static var requests: [StubRequest] {
        lock.lock()
        defer { lock.unlock() }
        return recorded
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    private var stream: StubStream?

    override func startLoading() {
        let request = Self.record(self.request)
        Self.lock.lock()
        let handler = Self.handler
        Self.lock.unlock()
        let reply = handler?(request) ?? .respond(status: 599)
        let url = self.request.url!
        switch reply {
        case .respond(let status, let headers, let body):
            let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers)!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            if !body.isEmpty { client?.urlProtocol(self, didLoad: body) }
            client?.urlProtocolDidFinishLoading(self)
        case .fail(let code):
            client?.urlProtocol(self, didFailWithError: URLError(code))
        case .stream(let stream):
            let response = HTTPURLResponse(
                url: url, statusCode: 200, httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": "text/event-stream"])!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            self.stream = stream
            // Chunks are handed to the client on the thread that started
            // the load, as URLProtocol expects.
            nonisolated(unsafe) let loop = CFRunLoopGetCurrent()
            let me = self
            stream.attach { chunk in
                CFRunLoopPerformBlock(loop, CFRunLoopMode.commonModes.rawValue) {
                    guard let client = me.client else { return }
                    if let chunk {
                        client.urlProtocol(me, didLoad: chunk)
                    } else {
                        client.urlProtocolDidFinishLoading(me)
                    }
                }
                CFRunLoopWakeUp(loop)
            }
        }
    }

    override func stopLoading() {
        Self.lock.lock()
        Self.stops.append(request.url?.path ?? "")
        Self.lock.unlock()
        stream?.detach()
        stream = nil
    }

    private static func record(_ request: URLRequest) -> StubRequest {
        var body = request.httpBody ?? Data()
        if body.isEmpty, let input = request.httpBodyStream {
            input.open()
            var buffer = [UInt8](repeating: 0, count: 4096)
            while true {
                let n = input.read(&buffer, maxLength: buffer.count)
                if n <= 0 { break }
                body.append(buffer, count: n)
            }
            input.close()
        }
        let seen = StubRequest(
            method: request.httpMethod ?? "GET",
            url: request.url!,
            headers: request.allHTTPHeaderFields ?? [:],
            body: body,
            timeout: request.timeoutInterval)
        lock.lock()
        recorded.append(seen)
        lock.unlock()
        return seen
    }
}
