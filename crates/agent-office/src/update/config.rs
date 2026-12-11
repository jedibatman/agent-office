//! The update code's timings, limits and test hooks.

use std::path::PathBuf;
use std::time::Duration;

use super::download_prefix;

/// The first timed check, after the service starts.
pub const FIRST_CHECK: Duration = Duration::from_secs(2 * 60);
/// Timed checks after the first.
pub const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How often a deferred automatic install looks again.
pub const RELOOK: Duration = Duration::from_secs(5 * 60);
/// The time limit for the manifest, and separately for its signature.
pub const FETCH_LIMIT: Duration = Duration::from_secs(30);
/// The time limit for the release archive.
pub const DOWNLOAD_LIMIT: Duration = Duration::from_secs(120);
/// The most a manifest or its signature may hold.
pub const MANIFEST_CAP: u64 = 64 * 1024;
/// The largest archive a manifest may name.
pub const MAX_ARCHIVE_SIZE: u64 = 256 * 1024 * 1024;

/// Where update fetches go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Feed {
    /// The real feed on GitHub, over HTTPS. The only one without test hooks.
    Release,
    /// A local test feed, `AGENT_OFFICE_TEST_FEED_URL`: its base replaces
    /// [`download_prefix`] in every fetched URL.
    Test(String),
    /// Test hooks are on and no test feed is set: nothing is fetched.
    Unset,
}

/// The update code's settings. Only test hooks can change them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateConfig {
    pub test_hooks: bool,
    pub first_check: Duration,
    pub check_every: Duration,
    pub relook: Duration,
    pub fetch_limit: Duration,
    pub download_limit: Duration,
    pub feed: Feed,
    /// A public key file accepted beside the built-in keys.
    pub test_pubkey: Option<PathBuf>,
    /// The stand-in for `codesign`.
    pub codesign: Option<PathBuf>,
    /// The stand-in for both `launchctl` and `lsregister`.
    pub launchctl: Option<PathBuf>,
}

impl UpdateConfig {
    /// From the process environment, with test hooks as the service has
    /// them (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only).
    pub fn from_env() -> Self {
        Self::from_vars(|k| std::env::var(k).ok(), crate::service::hooks_requested())
    }

    /// The defaults, with the overrides `get` gives when `test_hooks` is
    /// on: the positive millisecond counts `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`,
    /// `_CHECK_MS`, `_RELOOK_MS`, `_FETCH_MS` and `_DOWNLOAD_MS`, the test
    /// feed `AGENT_OFFICE_TEST_FEED_URL`, the key file
    /// `AGENT_OFFICE_TEST_UPDATE_PUBKEY`, and the stand-ins
    /// `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL`. With
    /// test hooks off, nothing is read and the feed is the real one.
    pub fn from_vars(get: impl Fn(&str) -> Option<String>, test_hooks: bool) -> Self {
        let ms = |var: &str, default: Duration| -> Duration {
            if !test_hooks {
                return default;
            }
            get(var)
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|n| *n > 0)
                .map_or(default, Duration::from_millis)
        };
        let set = |var: &str| -> Option<String> {
            if test_hooks {
                get(var).filter(|v| !v.is_empty())
            } else {
                None
            }
        };
        let feed = if !test_hooks {
            Feed::Release
        } else {
            match set("AGENT_OFFICE_TEST_FEED_URL") {
                Some(base) if base.ends_with('/') => Feed::Test(base),
                Some(base) => Feed::Test(format!("{base}/")),
                None => Feed::Unset,
            }
        };
        Self {
            test_hooks,
            first_check: ms("AGENT_OFFICE_UPDATE_FIRST_CHECK_MS", FIRST_CHECK),
            check_every: ms("AGENT_OFFICE_UPDATE_CHECK_MS", CHECK_EVERY),
            relook: ms("AGENT_OFFICE_UPDATE_RELOOK_MS", RELOOK),
            fetch_limit: ms("AGENT_OFFICE_UPDATE_FETCH_MS", FETCH_LIMIT),
            download_limit: ms("AGENT_OFFICE_UPDATE_DOWNLOAD_MS", DOWNLOAD_LIMIT),
            feed,
            test_pubkey: set("AGENT_OFFICE_TEST_UPDATE_PUBKEY").map(PathBuf::from),
            codesign: set("AGENT_OFFICE_TEST_CODESIGN").map(PathBuf::from),
            launchctl: set("AGENT_OFFICE_TEST_LAUNCHCTL").map(PathBuf::from),
        }
    }

    /// The URL to fetch for `url`, a URL under [`download_prefix`] that has
    /// already passed the manifest rules. The real feed fetches it as is;
    /// a test feed swaps the prefix for its base. `None` means fetch
    /// nothing: test hooks are on without a test feed (or the URL isn't
    /// under the prefix, which the rules never let through).
    pub fn fetch_url(&self, url: &str) -> Option<String> {
        match &self.feed {
            Feed::Release => Some(url.to_owned()),
            Feed::Test(base) => url
                .strip_prefix(&download_prefix())
                .map(|rest| format!("{base}{rest}")),
            Feed::Unset => None,
        }
    }

    /// Whether the HTTP client may fetch over plain HTTP: only for a test
    /// feed, which is also fetched with no proxy.
    pub fn test_feed(&self) -> bool {
        matches!(self.feed, Feed::Test(_))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn update_overrides_need_test_hooks() {
        let vars: HashMap<&str, &str> = [
            ("AGENT_OFFICE_UPDATE_CHECK_MS", "1"),
            ("AGENT_OFFICE_UPDATE_FETCH_MS", "5"),
            ("AGENT_OFFICE_TEST_FEED_URL", "http://127.0.0.1:9/"),
            ("AGENT_OFFICE_TEST_UPDATE_PUBKEY", "/elsewhere/test-key.pub"),
            ("AGENT_OFFICE_TEST_CODESIGN", "/elsewhere/codesign"),
            ("AGENT_OFFICE_TEST_LAUNCHCTL", "/elsewhere/launchctl"),
        ]
        .into();
        let get = |k: &str| vars.get(k).map(|v| (*v).to_owned());
        let real = format!("{}update-feed/stable.json", download_prefix());

        let plain = UpdateConfig::from_vars(get, false);
        assert_eq!(plain.check_every, Duration::from_secs(6 * 60 * 60));
        assert_eq!(plain.fetch_limit, Duration::from_secs(30));
        assert_eq!(plain.feed, Feed::Release);
        assert!(!plain.test_feed());
        assert!(real.starts_with("https://github.com/"));
        assert_eq!(plain.fetch_url(&real).as_deref(), Some(real.as_str()));
        assert_eq!(plain.test_pubkey, None);
        assert_eq!(plain.codesign, None);
        assert_eq!(plain.launchctl, None);

        let hooked = UpdateConfig::from_vars(get, true);
        assert_eq!(hooked.check_every, Duration::from_millis(1));
        assert_eq!(hooked.fetch_limit, Duration::from_millis(5));
        assert_eq!(hooked.feed, Feed::Test("http://127.0.0.1:9/".into()));
        assert!(hooked.test_feed());
        assert_eq!(
            hooked.fetch_url(&real).as_deref(),
            Some("http://127.0.0.1:9/update-feed/stable.json")
        );
        assert_eq!(
            hooked.test_pubkey,
            Some(PathBuf::from("/elsewhere/test-key.pub"))
        );
        assert_eq!(hooked.codesign, Some(PathBuf::from("/elsewhere/codesign")));
        assert_eq!(
            hooked.launchctl,
            Some(PathBuf::from("/elsewhere/launchctl"))
        );
        // Unset overrides keep their defaults.
        assert_eq!(hooked.first_check, Duration::from_secs(120));
        assert_eq!(hooked.download_limit, Duration::from_secs(120));
    }

    #[test]
    fn test_hooks_without_a_feed_fetch_nothing() {
        let config = UpdateConfig::from_vars(|_| None, true);
        assert_eq!(config.feed, Feed::Unset);
        let real = format!("{}update-feed/stable.json", download_prefix());
        assert_eq!(config.fetch_url(&real), None);
        // A test feed only ever stands in for the real prefix.
        let test = UpdateConfig::from_vars(
            |k| (k == "AGENT_OFFICE_TEST_FEED_URL").then(|| "http://127.0.0.1:9".into()),
            true,
        );
        assert_eq!(test.fetch_url("https://example.com/x"), None);
    }
}
