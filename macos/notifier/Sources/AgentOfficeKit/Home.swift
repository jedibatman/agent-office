// The Agent Office home the menu talks to (D3): `AGENT_OFFICE_HOME` from the
// environment (the menu's LaunchAgent sets it), else
// `~/Library/Application Support/agent-office`, the same rules as the
// service and the CLI. The port comes from `<home>/service.json`.
import Foundation

public struct Home: Equatable, Sendable {
    /// The longest socket path macOS accepts, not counting the terminator.
    public static let socketPathMax = 103

    public let url: URL

    public init(url: URL) {
        self.url = url
    }

    /// The home for this process: a non-empty `AGENT_OFFICE_HOME`, which
    /// must be absolute, else the default under `userHome`.
    public static func resolve(
        environment: [String: String] = ProcessInfo.processInfo.environment,
        userHome: URL? = nil
    ) throws -> Home {
        if let set = environment["AGENT_OFFICE_HOME"], !set.isEmpty {
            guard set.hasPrefix("/") else { throw ClientError.noHome }
            return Home(url: URL(fileURLWithPath: set, isDirectory: true))
        }
        let user: URL
        if let userHome {
            user = userHome
        } else if let home = environment["HOME"], !home.isEmpty {
            user = URL(fileURLWithPath: home, isDirectory: true)
        } else {
            throw ClientError.noHome
        }
        return Home(url: user.appendingPathComponent("Library/Application Support/agent-office", isDirectory: true))
    }

    public var socketPath: String { url.appendingPathComponent("agent-office.sock").path }
    public var tokenURL: URL { url.appendingPathComponent("socket-token") }
    public var serviceJSONURL: URL { url.appendingPathComponent("service.json") }

    /// The bound port from `service.json`, read afresh: it changes when the
    /// service restarts on another port.
    public func readPort() throws -> UInt16 {
        struct ServiceInfo: Decodable { let port: UInt16 }
        guard let data = try? Data(contentsOf: serviceJSONURL),
              let info = try? JSONDecoder().decode(ServiceInfo.self, from: data),
              info.port != 0
        else { throw ClientError.noService }
        return info.port
    }

    /// `http://127.0.0.1:<port>`, the only place the menu talks to.
    public func baseURL() throws -> URL {
        URL(string: "http://127.0.0.1:\(try readPort())")!
    }

    /// The socket token written at this start, read afresh and trimmed.
    func readSocketToken() throws -> String {
        guard let data = try? Data(contentsOf: tokenURL) else { throw ClientError.unreachable }
        return String(decoding: data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
    }
}
