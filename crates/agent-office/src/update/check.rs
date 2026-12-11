//! The update check: two GETs (the channel's manifest and its signature),
//! the signature checked before parsing, and the outcome recorded in the
//! store. The checker task runs one 2 minutes after start and then every
//! 6 hours unless the mode is Off; Check Now runs one whatever the mode.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use ao_core::Error;
use ao_core::updates::{
    CheckOutcome, LastError, LatestRelease, UpdateChannel, UpdateMode, UpdateState,
};

use super::config::{MANIFEST_CAP, UpdateConfig};
pub use super::config::{NO_DEBUG_FEED, NO_TEST_FEED};
use super::http::{Http, HttpError, ReqwestHttp};
use super::install::HeldBack;
use super::manifest::{self, Manifest, ManifestError, TrustedKeys};
use super::{FEED_TAG, download_prefix, release_page};
use crate::service::store_thread::{StoreHandle, now_ms};

/// The longest error detail stored.
const DETAIL_MAX: usize = 200;

/// The manifest URL for `channel`, on the real feed.
pub fn manifest_url(channel: UpdateChannel) -> String {
    format!("{}{FEED_TAG}/{}.json", download_prefix(), channel.as_str())
}

/// A failed check's error: `code` with `detail` cut to one line of at most
/// 200 characters.
fn failed(code: &str, detail: impl AsRef<str>) -> LastError {
    let line: String = detail
        .as_ref()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(DETAIL_MAX)
        .collect();
    LastError {
        code: code.to_owned(),
        detail: line,
    }
}

fn fetch_failed(what: &str, e: &HttpError) -> LastError {
    failed("fetch_failed", format!("{what}: {e}"))
}

/// Fetches and reads `channel`'s manifest. `Ok(None)` means the channel
/// has nothing published yet (the manifest answered 404). With no feed
/// (test hooks without a test feed, or a debug build without test hooks),
/// nothing is fetched and the check fails with `fetch_failed`.
pub async fn fetch_manifest<H: Http>(
    http: &H,
    config: &UpdateConfig,
    keys: &TrustedKeys,
    channel: UpdateChannel,
) -> Result<Option<Manifest>, LastError> {
    let url = manifest_url(channel);
    let (manifest_at, signature_at) = match (
        config.fetch_url(&url),
        config.fetch_url(&format!("{url}.minisig")),
    ) {
        (Ok(manifest_at), Ok(signature_at)) => (manifest_at, signature_at),
        (Err(why), _) | (_, Err(why)) => return Err(failed("fetch_failed", why)),
    };
    let bytes = match http
        .get(&manifest_at, MANIFEST_CAP, config.fetch_limit)
        .await
    {
        Ok(bytes) => bytes,
        Err(HttpError::Status(404)) => return Ok(None),
        Err(e) => return Err(fetch_failed("manifest", &e)),
    };
    let signature = match http
        .get(&signature_at, MANIFEST_CAP, config.fetch_limit)
        .await
    {
        Ok(signature) => signature,
        Err(HttpError::Status(404)) => {
            return Err(failed(
                "bad_signature",
                "the manifest's signature is missing",
            ));
        }
        Err(e) => return Err(fetch_failed("signature", &e)),
    };
    match manifest::read(keys, &bytes, &signature, channel) {
        Ok(manifest) => Ok(Some(manifest)),
        Err(ManifestError::BadSignature) => Err(failed(
            "bad_signature",
            "no built-in key verifies the manifest",
        )),
        Err(ManifestError::BadResponse(why)) => Err(failed("bad_response", why)),
    }
}

/// What a fetch means for the stored state.
pub fn outcome(fetched: Result<Option<Manifest>, LastError>) -> CheckOutcome {
    match fetched {
        Ok(Some(m)) => CheckOutcome::Found(LatestRelease {
            url: release_page(&m.tag),
            version: m.version,
            tag: m.tag,
        }),
        Ok(None) => CheckOutcome::NoRelease,
        Err(error) => CheckOutcome::Failed(error),
    }
}

/// Runs checks for the service: on its timer and on request.
pub struct Checker<H: Http> {
    store: StoreHandle,
    http: H,
    config: UpdateConfig,
    keys: TrustedKeys,
    prerelease_build: bool,
    /// Versions that failed a download check, held back from automatic
    /// installs until the next timed check.
    held_back: HeldBack,
    /// Held for a whole check, so checks run one at a time.
    running: tokio::sync::Mutex<()>,
}

impl<H: Http> Checker<H> {
    pub fn new(
        store: StoreHandle,
        http: H,
        config: UpdateConfig,
        keys: TrustedKeys,
        prerelease_build: bool,
    ) -> Self {
        Self {
            store,
            http,
            config,
            keys,
            prerelease_build,
            held_back: HeldBack::default(),
            running: tokio::sync::Mutex::new(()),
        }
    }

    pub fn config(&self) -> &UpdateConfig {
        &self.config
    }

    /// The client checks fetch with, which installs download with too.
    pub fn http(&self) -> &H {
        &self.http
    }

    pub fn store(&self) -> &StoreHandle {
        &self.store
    }

    /// Whether the running build is a prerelease or dev build.
    pub fn prerelease_build(&self) -> bool {
        self.prerelease_build
    }

    /// The versions held back until the next timed check.
    pub fn held_back(&self) -> &HeldBack {
        &self.held_back
    }

    /// Runs one check on the channel in force and records it, one check at
    /// a time. A failed check is recorded in `last_error`, not returned;
    /// only a store failure is an error. A release found on a channel that
    /// is no longer in force when the check is recorded is dropped.
    pub async fn check_now(&self) -> Result<UpdateState, Error> {
        Ok(self.check_and_record().await?.0)
    }

    /// [`Self::check_now`], also giving what the fetch found: the manifest
    /// an install takes its archive's URL, `sha256` and `size` from. A
    /// release dropped because the channel changed reads as `Ok(None)`.
    pub async fn check_and_record(
        &self,
    ) -> Result<(UpdateState, Result<Option<Manifest>, LastError>), Error> {
        let _running = self.running.lock().await;
        let prerelease_build = self.prerelease_build;
        let setting = self
            .store
            .run(move |s| s.update_setting(prerelease_build))
            .await?;
        let channel = setting.channel;
        let fetched = fetch_manifest(&self.http, &self.config, &self.keys, channel).await;
        match &fetched {
            Ok(Some(m)) => tracing::info!(version = %m.version, "update check found a release"),
            Ok(None) => tracing::info!("update check found nothing on the channel"),
            Err(e) => tracing::warn!(code = %e.code, "update check failed"),
        }
        let recorded = outcome(fetched.clone());
        let (state, dropped) = self
            .store
            .run(move |s| {
                let found = matches!(recorded, CheckOutcome::Found(_));
                if found && s.update_setting(prerelease_build)?.channel != channel {
                    return Ok((s.update_state()?, true));
                }
                Ok((s.record_check(recorded, now_ms())?, false))
            })
            .await?;
        Ok((state, if dropped { Ok(None) } else { fetched }))
    }
}

/// What the check timer drives: the mode, and a check.
pub trait Timed: Send + Sync + 'static {
    /// The mode in force, or `None` when it can't be read.
    fn mode(&self) -> impl Future<Output = Option<UpdateMode>> + Send;
    /// Runs one check.
    fn check(&self) -> impl Future<Output = ()> + Send;
}

impl<H: Http> Timed for Checker<H> {
    async fn mode(&self) -> Option<UpdateMode> {
        let prerelease_build = self.prerelease_build;
        match self
            .store
            .run(move |s| s.update_setting(prerelease_build))
            .await
        {
            Ok(setting) => Some(setting.mode),
            Err(e) => {
                tracing::error!(code = e.code(), "reading the update setting failed");
                None
            }
        }
    }

    /// A timed check also ends every hold-back.
    async fn check(&self) {
        self.held_back.clear();
        if let Err(e) = self.check_now().await {
            tracing::error!(code = e.code(), "recording the update check failed");
        }
    }
}

/// The check timer: waits `first`, then checks every `every` unless the
/// mode is Off (or can't be read). It never ends.
pub async fn run_timer<T: Timed>(target: Arc<T>, first: Duration, every: Duration) {
    tokio::time::sleep(first).await;
    loop {
        match target.mode().await {
            Some(UpdateMode::Off) | None => {}
            Some(_) => target.check().await,
        }
        tokio::time::sleep(every).await;
    }
}

/// Builds the service's checker from the environment and starts its timer.
pub fn spawn_checker(store: StoreHandle) -> Arc<Checker<ReqwestHttp>> {
    let config = UpdateConfig::from_env();
    let checker = Arc::new(Checker::new(
        store,
        ReqwestHttp::new(&config),
        config.clone(),
        TrustedKeys::for_config(&config),
        super::prerelease_build(),
    ));
    let (first, every) = (config.first_check, config.check_every);
    tokio::spawn(run_timer(Arc::clone(&checker), first, every));
    checker
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};

    use ao_core::Store;

    use super::super::manifest::tests::{TestKey, bytes, manifest};
    use super::*;

    /// A fake `Http`: answers from a map of URL to reply, 404 for anything
    /// else, and logs every URL asked for.
    #[derive(Default)]
    struct FakeHttp {
        replies: HashMap<String, Result<Vec<u8>, HttpError>>,
        calls: Mutex<Vec<String>>,
    }

    impl FakeHttp {
        fn reply(mut self, url: String, reply: Result<Vec<u8>, HttpError>) -> Self {
            self.replies.insert(url, reply);
            self
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Http for FakeHttp {
        async fn get(&self, url: &str, _cap: u64, _limit: Duration) -> Result<Vec<u8>, HttpError> {
            self.calls.lock().unwrap().push(url.to_owned());
            self.replies
                .get(url)
                .cloned()
                .unwrap_or(Err(HttpError::Status(404)))
        }

        async fn download(
            &self,
            url: &str,
            _to: &std::path::Path,
            _cap: u64,
            _limit: Duration,
        ) -> Result<u64, HttpError> {
            self.calls.lock().unwrap().push(url.to_owned());
            Err(HttpError::Status(404))
        }
    }

    /// The real feed, as a release build without test hooks has it.
    fn release_config() -> UpdateConfig {
        UpdateConfig::from_vars_in(|_| None, false, false)
    }

    /// A debug build with test hooks on, and the variables `get` gives.
    fn hooked(get: impl Fn(&str) -> Option<String>) -> UpdateConfig {
        UpdateConfig::from_vars_in(get, true, true)
    }

    /// A fake feed serving `m` signed by `key` on `channel`.
    fn signed_feed(key: &TestKey, m: &Manifest, channel: UpdateChannel) -> FakeHttp {
        let signed = bytes(m);
        let url = manifest_url(channel);
        FakeHttp::default()
            .reply(format!("{url}.minisig"), Ok(key.sign(&signed)))
            .reply(url, Ok(signed))
    }

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db.sqlite")).unwrap();
        (dir, store)
    }

    #[tokio::test]
    async fn check_records_fetch_failed() {
        let key = TestKey::new();
        let (_dir, store) = store();
        let m = manifest("0.2.0", UpdateChannel::Stable);
        let found = fetch_manifest(
            &signed_feed(&key, &m, UpdateChannel::Stable),
            &release_config(),
            &key.keys(),
            UpdateChannel::Stable,
        )
        .await;
        store.record_check(outcome(found), 1).unwrap();

        let http = FakeHttp::default().reply(
            manifest_url(UpdateChannel::Stable),
            Err(HttpError::Status(503)),
        );
        let fetched =
            fetch_manifest(&http, &release_config(), &key.keys(), UpdateChannel::Stable).await;
        let state = store.record_check(outcome(fetched), 2).unwrap();
        let error = state.last_error.unwrap();
        assert_eq!(error.code, "fetch_failed");
        assert!(error.detail.contains("503"), "{}", error.detail);
        assert!(!error.detail.contains("://"), "{}", error.detail);
        assert_eq!(state.latest.unwrap().version, "0.2.0");
        assert_eq!(state.last_check_ms, Some(2));
        // The signature isn't fetched after a failed manifest.
        assert_eq!(http.calls(), vec![manifest_url(UpdateChannel::Stable)]);
    }

    #[tokio::test]
    async fn check_verifies_before_parsing() {
        let stranger = TestKey::new();
        let trusted = TestKey::new();
        let junk = b"this is not json".to_vec();
        let url = manifest_url(UpdateChannel::Stable);
        let http = FakeHttp::default()
            .reply(format!("{url}.minisig"), Ok(stranger.sign(&junk)))
            .reply(url.clone(), Ok(junk));
        let fetched = fetch_manifest(
            &http,
            &release_config(),
            &trusted.keys(),
            UpdateChannel::Stable,
        )
        .await;
        assert_eq!(fetched.unwrap_err().code, "bad_signature");

        // A missing signature is a bad signature too.
        let http = FakeHttp::default().reply(url, Ok(b"{}".to_vec()));
        let fetched = fetch_manifest(
            &http,
            &release_config(),
            &trusted.keys(),
            UpdateChannel::Stable,
        )
        .await;
        assert_eq!(fetched.unwrap_err().code, "bad_signature");
    }

    #[tokio::test]
    async fn check_keeps_last_found_on_error() {
        let key = TestKey::new();
        let (_dir, store) = store();
        let m = manifest("0.2.0-pre.4", UpdateChannel::Prerelease);
        let fetched = fetch_manifest(
            &signed_feed(&key, &m, UpdateChannel::Prerelease),
            &release_config(),
            &key.keys(),
            UpdateChannel::Prerelease,
        )
        .await;
        let state = store.record_check(outcome(fetched), 1).unwrap();
        let latest = state.latest.unwrap();
        assert_eq!(latest.version, "0.2.0-pre.4");
        assert_eq!(latest.tag, "v0.2.0-pre.4");
        assert_eq!(latest.url, release_page("v0.2.0-pre.4"));

        let junk = b"validly signed, but not json".to_vec();
        let url = manifest_url(UpdateChannel::Prerelease);
        let http = FakeHttp::default()
            .reply(format!("{url}.minisig"), Ok(key.sign(&junk)))
            .reply(url, Ok(junk));
        let fetched = fetch_manifest(
            &http,
            &release_config(),
            &key.keys(),
            UpdateChannel::Prerelease,
        )
        .await;
        let state = store.record_check(outcome(fetched), 2).unwrap();
        assert_eq!(state.last_error.unwrap().code, "bad_response");
        assert_eq!(state.latest.unwrap().version, "0.2.0-pre.4");
    }

    #[tokio::test]
    async fn check_treats_missing_manifest_as_no_release() {
        let key = TestKey::new();
        let (_dir, store) = store();
        store
            .record_check(CheckOutcome::Failed(failed("fetch_failed", "HTTP 503")), 1)
            .unwrap();
        let http = FakeHttp::default();
        let fetched =
            fetch_manifest(&http, &release_config(), &key.keys(), UpdateChannel::Stable).await;
        assert_eq!(fetched, Ok(None));
        let state = store.record_check(outcome(fetched), 2).unwrap();
        assert_eq!(state.latest, None);
        assert_eq!(state.last_error, None);
        // Nothing past the manifest is fetched.
        assert_eq!(http.calls(), vec![manifest_url(UpdateChannel::Stable)]);
    }

    #[tokio::test]
    async fn test_hooks_without_feed_make_no_request() {
        let key = TestKey::new();
        let m = manifest("0.2.0", UpdateChannel::Stable);
        let http = signed_feed(&key, &m, UpdateChannel::Stable);
        let config = hooked(|_| None);
        let fetched = fetch_manifest(&http, &config, &key.keys(), UpdateChannel::Stable).await;
        assert_eq!(
            fetched,
            Err(LastError {
                code: "fetch_failed".into(),
                detail: NO_TEST_FEED.into(),
            })
        );
        assert!(http.calls().is_empty());
    }

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn debug_build_without_hooks_makes_no_request() {
        let key = TestKey::new();
        let m = manifest("0.2.0", UpdateChannel::Stable);
        let http = signed_feed(&key, &m, UpdateChannel::Stable);
        // As this debug build's service builds it with test hooks off.
        let config = UpdateConfig::from_vars(|_| None, false);
        let fetched = fetch_manifest(&http, &config, &key.keys(), UpdateChannel::Stable).await;
        assert_eq!(
            fetched,
            Err(LastError {
                code: "fetch_failed".into(),
                detail: NO_DEBUG_FEED.into(),
            })
        );
        assert!(http.calls().is_empty());
    }

    #[tokio::test]
    async fn test_feed_replaces_the_prefix_after_the_rules() {
        let key = TestKey::new();
        let m = manifest("0.2.0", UpdateChannel::Stable);
        let signed = bytes(&m);
        let http = FakeHttp::default()
            .reply(
                "http://127.0.0.1:9/update-feed/stable.json.minisig".into(),
                Ok(key.sign(&signed)),
            )
            .reply(
                "http://127.0.0.1:9/update-feed/stable.json".into(),
                Ok(signed),
            );
        let config =
            hooked(|k| (k == "AGENT_OFFICE_TEST_FEED_URL").then(|| "http://127.0.0.1:9/".into()));
        let fetched = fetch_manifest(&http, &config, &key.keys(), UpdateChannel::Stable).await;
        // The manifest keeps its real GitHub URL.
        assert_eq!(fetched, Ok(Some(m)));
    }

    #[test]
    fn details_are_one_short_line() {
        let long = format!("first\nsecond {}", "x".repeat(500));
        let error = failed("bad_response", long);
        assert_eq!(error.detail.chars().count(), DETAIL_MAX);
        assert!(!error.detail.contains('\n'));
    }

    /// A fake timer target: a mode to report and a count of checks.
    struct FakeTarget {
        mode: Mutex<UpdateMode>,
        checks: AtomicU32,
    }

    impl Timed for FakeTarget {
        async fn mode(&self) -> Option<UpdateMode> {
            Some(*self.mode.lock().unwrap())
        }

        async fn check(&self) {
            self.checks.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn check_timer_first_check_after_two_minutes() {
        let target = Arc::new(FakeTarget {
            mode: Mutex::new(UpdateMode::Notify),
            checks: AtomicU32::new(0),
        });
        tokio::spawn(run_timer(
            Arc::clone(&target),
            Duration::from_secs(120),
            Duration::from_secs(6 * 3600),
        ));
        tokio::time::sleep(Duration::from_secs(119)).await;
        assert_eq!(target.checks.load(Ordering::SeqCst), 0);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(target.checks.load(Ordering::SeqCst), 1);
    }

    /// A check whose channel changed while it was fetching records nothing
    /// it found.
    #[tokio::test]
    async fn check_drops_a_find_after_a_channel_change() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _bus) = crate::service::store_thread::start(
            dir.path().join("db.sqlite"),
            false,
            Duration::from_millis(10),
            crate::host::default_host(),
        )
        .await
        .unwrap();
        let key = TestKey::new();
        let m = manifest("0.2.0-pre.4", UpdateChannel::Prerelease);
        let http = ChannelSwitch {
            inner: signed_feed(&key, &m, UpdateChannel::Prerelease),
            store: store.clone(),
        };
        let checker = Checker::new(store, http, release_config(), key.keys(), true);
        let state = checker.check_now().await.unwrap();
        assert_eq!(state.latest, None);
        assert_eq!(state.last_check_ms, None);
    }

    /// A fake `Http` that picks the Stable channel during the first fetch.
    struct ChannelSwitch {
        inner: FakeHttp,
        store: StoreHandle,
    }

    impl Http for ChannelSwitch {
        async fn get(&self, url: &str, cap: u64, limit: Duration) -> Result<Vec<u8>, HttpError> {
            self.store
                .run(|s| s.set_update_setting(None, Some(UpdateChannel::Stable), 1, true))
                .await
                .unwrap();
            self.inner.get(url, cap, limit).await
        }

        async fn download(
            &self,
            url: &str,
            to: &std::path::Path,
            cap: u64,
            limit: Duration,
        ) -> Result<u64, HttpError> {
            self.inner.download(url, to, cap, limit).await
        }
    }

    #[tokio::test(start_paused = true)]
    async fn check_timer_stops_when_off() {
        let target = Arc::new(FakeTarget {
            mode: Mutex::new(UpdateMode::Off),
            checks: AtomicU32::new(0),
        });
        let first = Duration::from_secs(120);
        let every = Duration::from_secs(6 * 3600);
        tokio::spawn(run_timer(Arc::clone(&target), first, every));

        // Off: a day passes with no timed check.
        tokio::time::sleep(Duration::from_secs(24 * 3600)).await;
        assert_eq!(target.checks.load(Ordering::SeqCst), 0);

        // Back on: the next tick checks.
        *target.mode.lock().unwrap() = UpdateMode::Notify;
        tokio::time::sleep(every).await;
        assert_eq!(target.checks.load(Ordering::SeqCst), 1);

        // Check Now still runs a check with the mode Off.
        let dir = tempfile::tempdir().unwrap();
        let (store, _bus) = crate::service::store_thread::start(
            dir.path().join("db.sqlite"),
            false,
            Duration::from_millis(10),
            crate::host::default_host(),
        )
        .await
        .unwrap();
        store
            .run(|s| s.set_update_setting(Some(UpdateMode::Off), None, 1, true))
            .await
            .unwrap();
        let key = TestKey::new();
        let m = manifest("0.2.0-pre.4", UpdateChannel::Prerelease);
        let checker = Checker::new(
            store,
            signed_feed(&key, &m, UpdateChannel::Prerelease),
            release_config(),
            key.keys(),
            true,
        );
        let state = checker.check_now().await.unwrap();
        assert_eq!(state.latest.unwrap().version, "0.2.0-pre.4");
        assert_eq!(checker.http.calls().len(), 2);
    }
}
