//! The signed manifest: the keys that may sign it, the signature check
//! that runs before any parsing, and the rules a manifest must meet.

use std::sync::LazyLock;

use ao_core::updates::UpdateChannel;
use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};

use super::config::{MAX_ARCHIVE_SIZE, UpdateConfig};
use super::{ARCH, download_prefix};

/// The built-in public keys, one Ed25519 minisign public key per line (two
/// only while rotating). Lines starting `untrusted comment:` and blank
/// lines aren't keys, so a file holding only a comment trusts no manifest.
pub const KEYS_FILE: &str = include_str!("../../../../macos/signing/update-keys.pub");

/// The prefix minisign gives comment lines.
const COMMENT: &str = "untrusted comment:";

/// One public key and its key id.
#[derive(Debug, Clone)]
pub struct TrustedKey {
    pub id: [u8; 8],
    key: PublicKey,
}

/// The keys a manifest's signature is checked against; a signature is good
/// when any of them verifies it.
#[derive(Debug, Clone, Default)]
pub struct TrustedKeys(Vec<TrustedKey>);

static EMBEDDED: LazyLock<TrustedKeys> = LazyLock::new(|| match TrustedKeys::parse(KEYS_FILE) {
    Ok(keys) => keys,
    Err(e) => {
        // Fail closed: a key file that doesn't parse trusts nothing.
        tracing::error!(error = %e, "the built-in update keys don't parse");
        TrustedKeys::default()
    }
});

impl TrustedKeys {
    /// Parses a key file: each line is a base64 Ed25519 minisign public
    /// key, a comment or blank. Any other line, a key of another algorithm
    /// included, is an error.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut keys = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(COMMENT) {
                continue;
            }
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(line)
                .map_err(|_| format!("line {} isn't a public key", n + 1))?;
            let key = PublicKey::from_base64(line)
                .map_err(|_| format!("line {} isn't a public key", n + 1))?;
            if bytes[..2] != *b"Ed" {
                return Err(format!("line {} isn't an Ed25519 public key", n + 1));
            }
            let mut id = [0u8; 8];
            id.copy_from_slice(&bytes[2..10]);
            keys.push(TrustedKey { id, key });
        }
        Ok(Self(keys))
    }

    /// The keys built into this binary.
    pub fn embedded() -> Self {
        EMBEDDED.clone()
    }

    /// The built-in keys, plus the test key file under test hooks. A test
    /// key file that can't be read or parsed adds nothing.
    pub fn for_config(config: &UpdateConfig) -> Self {
        let mut keys = Self::embedded();
        if config.test_hooks
            && let Some(path) = &config.test_pubkey
        {
            match std::fs::read_to_string(path)
                .map_err(|e| e.kind().to_string())
                .and_then(|text| Self::parse(&text))
            {
                Ok(test) => keys.0.extend(test.0),
                Err(e) => tracing::warn!(error = %e, "the test update key wasn't loaded"),
            }
        }
        keys
    }

    /// The key ids, in file order.
    pub fn ids(&self) -> Vec<[u8; 8]> {
        self.0.iter().map(|k| k.id).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether any key verifies `signature` (a `.minisig` file's text) over
    /// `bytes`. Only prehashed signatures, minisign's default, are taken.
    pub fn verify(&self, bytes: &[u8], signature: &[u8]) -> bool {
        let Ok(text) = std::str::from_utf8(signature) else {
            return false;
        };
        let Ok(signature) = Signature::decode(text) else {
            return false;
        };
        self.0
            .iter()
            .any(|k| k.key.verify(bytes, &signature, false).is_ok())
    }
}

/// A channel's manifest, as signed by CI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub channel: String,
    pub version: String,
    pub tag: String,
    pub url: String,
    pub asset: String,
    pub sha256: String,
    pub size: u64,
    pub published_ms: i64,
}

/// Why a manifest was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// No trusted key verifies the signature (or it is unreadable).
    BadSignature,
    /// The signed bytes aren't a valid manifest; the text says which rule.
    BadResponse(String),
}

/// The archive name for `version`.
pub fn asset_name(version: &str) -> String {
    format!("agent-office-{version}-{ARCH}.tar.gz")
}

/// Verifies `signature` over `bytes` with `keys`, and only then parses the
/// bytes and checks them against the rules for `channel`.
pub fn read(
    keys: &TrustedKeys,
    bytes: &[u8],
    signature: &[u8],
    channel: UpdateChannel,
) -> Result<Manifest, ManifestError> {
    if !keys.verify(bytes, signature) {
        return Err(ManifestError::BadSignature);
    }
    // The detail names where parsing failed, never the bytes themselves.
    let manifest: Manifest = serde_json::from_slice(bytes).map_err(|e| {
        ManifestError::BadResponse(format!(
            "not a manifest ({:?} error at line {} column {})",
            e.classify(),
            e.line(),
            e.column()
        ))
    })?;
    check_rules(&manifest, channel).map_err(ManifestError::BadResponse)?;
    Ok(manifest)
}

/// The rules a manifest for `channel` must meet; the error names the first
/// one broken.
pub fn check_rules(m: &Manifest, channel: UpdateChannel) -> Result<(), String> {
    if m.schema != 1 {
        return Err(format!("schema {} isn't 1", m.schema));
    }
    if m.channel != channel.as_str() {
        return Err(format!(
            "it is the {} manifest, not {}",
            one_word(&m.channel),
            channel.as_str()
        ));
    }
    let version =
        semver::Version::parse(&m.version).map_err(|_| "the version isn't semver".to_owned())?;
    if channel == UpdateChannel::Stable && !version.pre.is_empty() {
        return Err("a stable manifest names a prerelease".to_owned());
    }
    if m.tag != format!("v{}", m.version) {
        return Err("the tag doesn't match the version".to_owned());
    }
    if m.asset != asset_name(&m.version) {
        return Err("the asset doesn't match the version".to_owned());
    }
    if m.url != format!("{}{}/{}", download_prefix(), m.tag, m.asset) {
        return Err("the url isn't this release's download link".to_owned());
    }
    if m.sha256.len() != 64 || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("the sha256 isn't 64 hex digits".to_owned());
    }
    if m.size == 0 || m.size > MAX_ARCHIVE_SIZE {
        return Err("the size is out of range".to_owned());
    }
    Ok(())
}

/// Whether `latest` is an update for the build running `running`: above it
/// by semver, and not set aside in `skipped`.
pub fn available(latest: &str, running: &str, skipped: &[String]) -> bool {
    let (Ok(latest_v), Ok(running_v)) = (
        semver::Version::parse(latest),
        semver::Version::parse(running),
    ) else {
        return false;
    };
    // Build metadata doesn't make a release newer.
    latest_v.cmp_precedence(&running_v) == std::cmp::Ordering::Greater
        && !skipped.iter().any(|s| s == latest)
}

/// `text` if it is one short word, else a stand-in, so a detail never
/// echoes a long or odd value.
fn one_word(text: &str) -> &str {
    if !text.is_empty()
        && text.len() <= 20
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        text
    } else {
        "another"
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use minisign::{KeyAlgorithm, KeyPair};

    use super::*;

    /// A throwaway Ed25519 key pair and its key-file line.
    pub(crate) struct TestKey {
        pair: KeyPair,
    }

    impl TestKey {
        pub(crate) fn new() -> Self {
            Self {
                pair: KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(),
            }
        }

        pub(crate) fn line(&self) -> String {
            self.pair.pk.to_base64()
        }

        pub(crate) fn keys(&self) -> TrustedKeys {
            TrustedKeys::parse(&self.line()).unwrap()
        }

        pub(crate) fn sign(&self, bytes: &[u8]) -> Vec<u8> {
            minisign::sign(Some(&self.pair.pk), &self.pair.sk, bytes, None, None)
                .unwrap()
                .to_string()
                .into_bytes()
        }
    }

    /// A valid manifest for `version` on `channel`.
    pub(crate) fn manifest(version: &str, channel: UpdateChannel) -> Manifest {
        let tag = format!("v{version}");
        let asset = asset_name(version);
        Manifest {
            schema: 1,
            channel: channel.as_str().to_owned(),
            version: version.to_owned(),
            url: format!("{}{tag}/{asset}", download_prefix()),
            tag,
            asset,
            sha256: "ab".repeat(32),
            size: 1234,
            published_ms: 1_765_000_000_000,
        }
    }

    pub(crate) fn bytes(m: &Manifest) -> Vec<u8> {
        serde_json::to_vec(m).unwrap()
    }

    fn the_test_key_line() -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/feed/test-key.pub"
        );
        std::fs::read_to_string(path).unwrap()
    }

    fn bad_response(result: Result<Manifest, ManifestError>) -> String {
        match result {
            Err(ManifestError::BadResponse(why)) => why,
            other => panic!("expected bad_response, got {other:?}"),
        }
    }

    #[test]
    fn embedded_keys_accept_either_key() {
        let first = TestKey::new();
        let second = TestKey::new();
        let file = format!(
            "untrusted comment: first key\n{}\n\nuntrusted comment: second key\n{}\n",
            first.line(),
            second.line()
        );
        let keys = TrustedKeys::parse(&file).unwrap();
        assert_eq!(keys.ids().len(), 2);
        let m = manifest("0.2.0", UpdateChannel::Stable);
        let signed = bytes(&m);
        let read_back = read(&keys, &signed, &second.sign(&signed), UpdateChannel::Stable);
        assert_eq!(read_back, Ok(m.clone()));
        assert!(read(&keys, &signed, &first.sign(&signed), UpdateChannel::Stable).is_ok());
        // A key not in the file verifies nothing.
        let other = TestKey::new();
        assert_eq!(
            read(&keys, &signed, &other.sign(&signed), UpdateChannel::Stable),
            Err(ManifestError::BadSignature)
        );
    }

    #[test]
    fn embedded_key_file_parses() {
        // Every line of the committed file is a key, a comment or blank.
        assert!(TrustedKeys::parse(KEYS_FILE).is_ok());
        assert_eq!(
            TrustedKeys::embedded().ids(),
            TrustedKeys::parse(KEYS_FILE).unwrap().ids()
        );
        assert!(TrustedKeys::parse("not a key\n").is_err());
    }

    #[test]
    fn embedded_keys_must_be_ed25519() {
        // The committed file holds Ed25519 keys only.
        assert!(TrustedKeys::parse(KEYS_FILE).is_ok());
        // A key of another algorithm (minisign's post-quantum default) is
        // refused, even beside a good one.
        let other = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::SlhDsa).unwrap();
        let good = TestKey::new();
        let file = format!("{}\n{}\n", good.line(), other.pk.to_base64());
        let err = TrustedKeys::parse(&file).unwrap_err();
        assert!(err.contains("Ed25519"), "{err}");
        assert!(TrustedKeys::parse(&good.line()).is_ok());
    }

    #[test]
    fn no_embedded_keys_trust_nothing() {
        // A key file holding only a comment, as before the real key exists.
        let keys =
            TrustedKeys::parse("untrusted comment: no update signing key yet; task 0.3 adds it\n")
                .unwrap();
        assert!(keys.is_empty());
        let key = TestKey::new();
        let m = manifest("9.9.9", UpdateChannel::Stable);
        let signed = bytes(&m);
        assert_eq!(
            read(&keys, &signed, &key.sign(&signed), UpdateChannel::Stable),
            Err(ManifestError::BadSignature)
        );
        assert!(!keys.verify(b"", b""));
    }

    #[test]
    fn release_keys_exclude_test_key() {
        let test = TrustedKeys::parse(&the_test_key_line()).unwrap();
        assert_eq!(test.ids().len(), 1);
        let embedded = TrustedKeys::embedded().ids();
        assert!(!embedded.contains(&test.ids()[0]));
        // Without test hooks the test key file is never read.
        let config = UpdateConfig::from_vars(
            |k| {
                (k == "AGENT_OFFICE_TEST_UPDATE_PUBKEY").then(|| {
                    concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/tests/fixtures/feed/test-key.pub"
                    )
                    .into()
                })
            },
            false,
        );
        assert_eq!(TrustedKeys::for_config(&config).ids(), embedded);
    }

    #[test]
    fn test_key_needs_test_hooks() {
        let dir = tempfile::tempdir().unwrap();
        let key = TestKey::new();
        let path = dir.path().join("test-key.pub");
        std::fs::write(
            &path,
            format!("untrusted comment: test key\n{}\n", key.line()),
        )
        .unwrap();
        let get =
            |k: &str| (k == "AGENT_OFFICE_TEST_UPDATE_PUBKEY").then(|| path.display().to_string());
        let m = manifest("0.2.0-pre.4", UpdateChannel::Prerelease);
        let signed = bytes(&m);
        let signature = key.sign(&signed);

        let plain = TrustedKeys::for_config(&UpdateConfig::from_vars_in(get, false, true));
        assert_eq!(
            read(&plain, &signed, &signature, UpdateChannel::Prerelease),
            Err(ManifestError::BadSignature)
        );
        let hooked = TrustedKeys::for_config(&UpdateConfig::from_vars_in(get, true, true));
        assert_eq!(
            read(&hooked, &signed, &signature, UpdateChannel::Prerelease),
            Ok(m)
        );
    }

    #[test]
    fn manifest_rejects_channel_mismatch() {
        let key = TestKey::new();
        let m = manifest("0.2.0", UpdateChannel::Prerelease);
        let signed = bytes(&m);
        let why = bad_response(read(
            &key.keys(),
            &signed,
            &key.sign(&signed),
            UpdateChannel::Stable,
        ));
        assert!(why.contains("prerelease"), "{why}");
    }

    #[test]
    fn manifest_stable_refuses_prerelease_version() {
        let key = TestKey::new();
        let m = manifest("0.2.0-pre.4", UpdateChannel::Stable);
        let signed = bytes(&m);
        let why = bad_response(read(
            &key.keys(),
            &signed,
            &key.sign(&signed),
            UpdateChannel::Stable,
        ));
        assert!(why.contains("prerelease"), "{why}");
        // The same version is fine on Prerelease.
        let m = manifest("0.2.0-pre.4", UpdateChannel::Prerelease);
        assert_eq!(check_rules(&m, UpdateChannel::Prerelease), Ok(()));
    }

    #[test]
    fn manifest_rejects_foreign_url() {
        let key = TestKey::new();
        let base = manifest("0.2.0", UpdateChannel::Stable);
        let foreign = [
            format!("https://example.com/{}/{}", base.tag, base.asset),
            format!(
                "http://github.com/{}/releases/download/{}/{}",
                super::super::REPO,
                base.tag,
                base.asset
            ),
            format!(
                "https://github.com/someone-else/agent-office/releases/download/{}/{}",
                base.tag, base.asset
            ),
            format!("{}{}/{}?x=1", download_prefix(), base.tag, base.asset),
            format!("{}v0.1.0/{}", download_prefix(), base.asset),
        ];
        for url in foreign {
            let m = Manifest {
                url: url.clone(),
                ..base.clone()
            };
            let signed = bytes(&m);
            let why = bad_response(read(
                &key.keys(),
                &signed,
                &key.sign(&signed),
                UpdateChannel::Stable,
            ));
            assert!(why.contains("url"), "{url}: {why}");
        }
    }

    #[test]
    fn manifest_rejects_mismatched_tag_or_asset() {
        let base = manifest("0.2.0", UpdateChannel::Stable);
        let wrong_tag = Manifest {
            tag: "v0.1.9".into(),
            ..base.clone()
        };
        let wrong_asset = Manifest {
            asset: "agent-office-0.2.0-x86_64-apple-darwin.tar.gz".into(),
            ..base.clone()
        };
        let other_version_asset = Manifest {
            asset: asset_name("0.1.0"),
            ..base.clone()
        };
        for m in [wrong_tag, wrong_asset, other_version_asset] {
            let why = check_rules(&m, UpdateChannel::Stable).unwrap_err();
            assert!(why.contains("tag") || why.contains("asset"), "{why}");
        }
        // The other rules.
        let bad_sha = Manifest {
            sha256: "xyz".into(),
            ..base.clone()
        };
        assert!(check_rules(&bad_sha, UpdateChannel::Stable).is_err());
        let too_big = Manifest {
            size: MAX_ARCHIVE_SIZE + 1,
            ..base.clone()
        };
        assert!(check_rules(&too_big, UpdateChannel::Stable).is_err());
        let empty = Manifest {
            size: 0,
            ..base.clone()
        };
        assert!(check_rules(&empty, UpdateChannel::Stable).is_err());
        let schema = Manifest {
            schema: 2,
            ..base.clone()
        };
        assert!(check_rules(&schema, UpdateChannel::Stable).is_err());
        assert_eq!(check_rules(&base, UpdateChannel::Stable), Ok(()));
    }

    #[test]
    fn manifest_offers_release_over_dev_build() {
        assert!(available("0.1.0", "0.0.0-dev+abc1234", &[]));
        assert!(available("0.1.0-pre.1", "0.0.0-dev", &[]));
    }

    #[test]
    fn manifest_not_available_at_or_below_running() {
        assert!(!available("0.2.0", "0.2.0", &[]));
        assert!(!available("0.1.9", "0.2.0", &[]));
        assert!(!available("0.2.0-pre.4", "0.2.0", &[]));
        assert!(!available("0.2.0-pre.4", "0.2.0-pre.5", &[]));
        assert!(available("0.2.0-pre.5", "0.2.0-pre.4", &[]));
        assert!(!available("0.2.0+b", "0.2.0+a", &[]));
    }

    #[test]
    fn manifest_ignores_skipped_version() {
        let skipped = vec!["0.2.0-pre.4".to_owned()];
        assert!(!available("0.2.0-pre.4", "0.2.0-pre.3", &skipped));
        assert!(available("0.2.0-pre.5", "0.2.0-pre.3", &skipped));
    }
}
