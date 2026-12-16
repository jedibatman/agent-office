// `GET /api/events` for the menu (D3, "Staying current"): the server-sent
// events parser, and the follower that keeps the menu's reads current. The
// service sends each envelope as one `data:` line (`{boot, seq, event}`, the
// event tagged by `type`), a `resync` envelope to a subscriber that fell
// behind, and an empty comment every 15 s as a keep-alive.
import Foundation

/// An event's position and kind. The menu reads everything again on any
/// event, so only the `type` of the event is kept.
public struct Envelope: Equatable, Sendable, Decodable {
    public let boot: String
    public let seq: UInt64
    public let type: String

    public init(boot: String, seq: UInt64, type: String) {
        self.boot = boot
        self.seq = seq
        self.type = type
    }

    /// The subscriber fell behind: read a fresh snapshot.
    public var isResync: Bool { type == "resync" }

    private enum Keys: String, CodingKey { case boot, seq, event, type }

    public init(from decoder: Decoder) throws {
        let outer = try decoder.container(keyedBy: Keys.self)
        boot = try outer.decode(String.self, forKey: .boot)
        seq = try outer.decode(UInt64.self, forKey: .seq)
        type = try outer.nestedContainer(keyedBy: Keys.self, forKey: .event).decode(String.self, forKey: .type)
    }
}

/// Server-sent events, fed in chunks as they arrive. Lines end in LF or
/// CRLF; comment lines and fields other than `data` are ignored; a blank
/// line ends an event, whose data (its `data` lines joined by LF) is
/// decoded as an envelope. Data that isn't one is dropped. A line or an
/// event longer than `maxEventBytes` is a bad reply, so a stream can't grow
/// the menu's memory without bound.
public struct EventStreamParser: Sendable {
    /// The longest line or event: 1 MiB.
    public static let maxEventBytes = 1 << 20

    private var pending = Data()
    private var dataLines: [String] = []
    private var eventBytes = 0

    public init() {}

    public mutating func feed(_ chunk: Data) throws -> [Envelope] {
        pending.append(chunk)
        var out: [Envelope] = []
        while let newline = pending.firstIndex(of: UInt8(ascii: "\n")) {
            var line = pending[pending.startIndex..<newline]
            if line.last == UInt8(ascii: "\r") { line = line.dropLast() }
            let text = String(decoding: line, as: UTF8.self)
            pending = Data(pending[pending.index(after: newline)...])
            if text.isEmpty {
                if !dataLines.isEmpty,
                   let envelope = try? JSONDecoder().decode(Envelope.self, from: Data(dataLines.joined(separator: "\n").utf8)) {
                    out.append(envelope)
                }
                dataLines = []
                eventBytes = 0
            } else if text.hasPrefix(":") {
                continue
            } else if text == "data" || text.hasPrefix("data:") {
                var value = text.dropFirst(min(5, text.count))
                if value.first == " " { value = value.dropFirst() }
                eventBytes += value.utf8.count + 1
                guard eventBytes <= Self.maxEventBytes else { throw ClientError.badReply }
                dataLines.append(String(value))
            }
        }
        guard pending.count <= Self.maxEventBytes else { throw ClientError.badReply }
        return out
    }
}

/// The three reads, as the service answered them. Decoding them is the
/// menu model's job.
public struct Snapshot: Sendable, Equatable {
    public let pages: Data
    public let settings: Data
    public let updates: Data
}

/// What the follower reports, in order.
public enum FollowerEvent: Sendable {
    /// The event stream answered: the service is running.
    case streamOpened
    /// The stream ended or couldn't be opened; it is tried again later.
    case streamEnded(ClientError)
    /// A fresh read of all three.
    case snapshot(Snapshot)
    /// One of the three reads failed; the next event or reopen reads again.
    case readFailed(ClientError)
}

/// How often the follower reads and reconnects.
public struct FollowerTiming: Sendable {
    /// Reads happen at most this often.
    public var minReadInterval: Duration = .milliseconds(500)
    /// The first wait before reopening a stream that ended.
    public var firstReconnect: Duration = .seconds(1)
    /// The longest wait; each failed open doubles the wait up to it.
    public var maxReconnect: Duration = .seconds(5)
    /// The wait after a stream refused as `unauthorized` even after a fresh
    /// pairing: each reconnect pairs again, adding a browser session, so it
    /// isn't tried every 5 s.
    public var unauthorizedReconnect: Duration = .seconds(60)

    public init() {}
    public static let standard = FollowerTiming()
}

/// Keeps the menu current (status-menu, "The Menu Stays Current From the
/// Event Stream"): opens `GET /api/events` first; once it answers, reads
/// pages, settings and updates, and reads all three again on every event
/// (`resync` included), at most once every 500 ms. When the stream ends it
/// waits 1 s, backing off to 5 s, then reopens and reads everything again;
/// after a stream refused as `unauthorized` it waits 60 s.
public struct Follower: Sendable {
    public let client: OwnerClient
    public let timing: FollowerTiming

    public init(client: OwnerClient, timing: FollowerTiming = .standard) {
        self.client = client
        self.timing = timing
    }

    /// Runs until the calling task is cancelled.
    public func run(_ handler: @escaping @Sendable (FollowerEvent) async -> Void) async {
        var wait = timing.firstReconnect
        while !Task.isCancelled {
            do {
                let events = try await client.events()
                wait = timing.firstReconnect
                Log.event(.streamOpened)
                await handler(.streamOpened)
                try await follow(events, handler)
                if Task.isCancelled { return }
                Log.event(.streamEnded)
                await handler(.streamEnded(.streamClosed))
            } catch {
                if Task.isCancelled { return }
                let failure = ClientError.from(error)
                Log.event(.streamEnded, code: failure.logCode, status: failure.status)
                await handler(.streamEnded(failure))
                if failure == .unauthorized {
                    try? await Task.sleep(for: timing.unauthorizedReconnect)
                    continue
                }
            }
            try? await Task.sleep(for: wait)
            wait = min(wait * 2, timing.maxReconnect)
        }
    }

    /// Reads once now, then again after events, until the stream ends.
    private func follow(
        _ events: AsyncThrowingStream<Envelope, Error>,
        _ handler: @escaping @Sendable (FollowerEvent) async -> Void
    ) async throws {
        let trigger = ReadTrigger()
        trigger.fire()
        try await withThrowingTaskGroup(of: Void.self) { group in
            group.addTask {
                for try await _ in events { trigger.fire() }
            }
            group.addTask {
                var last: ContinuousClock.Instant?
                for await _ in trigger.wakes {
                    guard trigger.isSet else { continue }
                    // Wait out the interval, then clear and read: events
                    // that arrive while waiting are covered by this read;
                    // those after it starts set the flag for one more.
                    if let last {
                        let next = last + timing.minReadInterval
                        if next > .now { try await Task.sleep(until: next, clock: .continuous) }
                    }
                    trigger.clear()
                    last = .now
                    await read(handler)
                }
            }
            // Whichever ends first (the stream, normally) ends both.
            try await group.next()
            group.cancelAll()
        }
    }

    private func read(_ handler: @escaping @Sendable (FollowerEvent) async -> Void) async {
        do {
            async let pages = client.get(.pages)
            async let settings = client.get(.settings)
            async let updates = client.get(.updates)
            let snapshot = try await Snapshot(pages: pages, settings: settings, updates: updates)
            await handler(.snapshot(snapshot))
        } catch {
            if Task.isCancelled { return }
            let failure = ClientError.from(error)
            Log.event(.readFailed, code: failure.logCode, status: failure.status)
            await handler(.readFailed(failure))
        }
    }
}

/// A "read needed" flag and a wake-up stream that coalesces: any number of
/// events while a read waits or runs leave one more read at most.
private final class ReadTrigger: @unchecked Sendable {
    private let lock = NSLock()
    private var dirty = false
    let wakes: AsyncStream<Void>
    private let continuation: AsyncStream<Void>.Continuation

    init() {
        (wakes, continuation) = AsyncStream.makeStream(bufferingPolicy: .bufferingNewest(1))
    }

    deinit { continuation.finish() }

    func fire() {
        lock.lock()
        dirty = true
        lock.unlock()
        continuation.yield()
    }

    /// Whether a read is needed.
    var isSet: Bool {
        lock.lock()
        defer { lock.unlock() }
        return dirty
    }

    func clear() {
        lock.lock()
        dirty = false
        lock.unlock()
    }
}
