//! Self-update: finding a newer release on the signed update feed and
//! installing it.
//!
//! The feed is one GitHub release, `update-feed`, holding a minisign-signed
//! manifest per channel. [`check`] fetches the channel's manifest and its
//! signature over HTTPS ([`http`]), verifies the signature against the
//! built-in keys before parsing anything ([`manifest`]), and records what
//! it found in the store. [`install`] verifies a release and checks it
//! against a copy of the database before anything is replaced, stopping
//! with an [`error::UpdateError`]. [`config`] holds the timings and the
//! test hooks.

pub mod check;
pub mod config;
pub mod error;
pub mod http;
pub mod install;
pub mod manifest;

use crate::version::VERSION;

/// The GitHub repo whose releases and update feed this build follows,
/// stamped by `build.rs` from `AGENT_OFFICE_REPO`.
pub const REPO: &str = env!("AO_REPO");

/// The one architecture releases are built for.
pub const ARCH: &str = "aarch64-apple-darwin";

/// The tag of the release that holds the manifests.
pub const FEED_TAG: &str = "update-feed";

/// `https://github.com/<repo>/releases/download/`: every URL the update
/// code fetches starts with this.
pub fn download_prefix() -> String {
    format!("https://github.com/{REPO}/releases/download/")
}

/// The release page for `tag`, built from the repo constant, never taken
/// from a manifest.
pub fn release_page(tag: &str) -> String {
    format!("https://github.com/{REPO}/releases/tag/{tag}")
}

/// Whether `version` has a prerelease part (a prerelease or a dev build).
/// A version that isn't semver counts as one, so it never reads as stable.
pub fn is_prerelease(version: &str) -> bool {
    semver::Version::parse(version).map_or(true, |v| !v.pre.is_empty())
}

/// Whether the running build is a prerelease or dev build, which decides
/// the channel until the owner picks one.
pub fn prerelease_build() -> bool {
    is_prerelease(VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_and_prerelease_builds_read_as_prerelease() {
        assert!(is_prerelease("0.0.0-dev+abc1234"));
        assert!(is_prerelease("0.0.0-dev"));
        assert!(is_prerelease("0.1.0-pre.3"));
        assert!(!is_prerelease("0.1.0"));
        assert!(is_prerelease("not a version"));
    }
}
