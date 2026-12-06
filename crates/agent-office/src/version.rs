//! The version this build carries, stamped by `build.rs`.

/// Semver: the build's `AGENT_OFFICE_VERSION`, or `0.0.0-dev+<commit>` for
/// a dev build.
pub const VERSION: &str = env!("AO_VERSION");
