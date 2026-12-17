// Following a self-update (D12): the new app is swapped in on disk before
// the service restarts on it, so the menu restarts from the new bundle only
// once the service runs the version on disk.

/// The menu's exit code when its LaunchAgent should start it again from the
/// new bundle.
public let relaunchExitCode: Int32 = 75

/// Whether the menu should exit with `relaunchExitCode`, after a successful
/// read of `GET /api/updates`: `running` is the bundle's `AgentOfficeVersion`
/// at launch, `onDisk` the one in the bundle's `Info.plist` read afresh, and
/// `service` the service's `version`. Only when all three are set, the one
/// on disk is the service's, and the running one isn't; so an app on disk
/// that doesn't match the service never starts a restart loop, and a source
/// build with no version never relaunches.
public func shouldRelaunch(running: String?, onDisk: String?, service: String?) -> Bool {
    guard let running, let onDisk, let service, !running.isEmpty, !onDisk.isEmpty, !service.isEmpty else {
        return false
    }
    return onDisk == service && running != onDisk
}
