// swift-tools-version: 6.0
// The Agent Office app's Swift code: the logic in AgentOfficeKit (unit-tested
// with `swift test --package-path macos/notifier`) and the executable that
// build.sh puts in the bundle.
import PackageDescription

let package = Package(
    name: "agent-office-notifier",
    platforms: [.macOS(.v13)],
    products: [
        .executable(name: "agent-office-notifier", targets: ["agent-office-notifier"])
    ],
    targets: [
        .target(name: "AgentOfficeKit"),
        .executableTarget(name: "agent-office-notifier", dependencies: ["AgentOfficeKit"]),
        .testTarget(name: "AgentOfficeKitTests", dependencies: ["AgentOfficeKit"]),
    ]
)
