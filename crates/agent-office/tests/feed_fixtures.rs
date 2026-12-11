//! The committed update feed fixtures, which the e2e suite serves.
//!
//! `regenerate_feed_fixtures` (ignored; run it by hand with `cargo test
//! --test feed_fixtures -- --ignored`) writes them, and the test key pair
//! too when it is missing. `feed_fixtures_verify_with_test_key` fails when
//! they drift from the test key.

mod common;

use std::fs;
use std::path::Path;

use agent_office::update::manifest::{self, Manifest, TrustedKeys};
use ao_core::updates::UpdateChannel;
use common::{feed_fixtures, sha256_hex, test_key_pub, write_signed_manifest};

/// The version the `available` fixture offers.
const AVAILABLE: &str = "0.1.1-pre.2";

fn test_keys() -> TrustedKeys {
    TrustedKeys::parse(&fs::read_to_string(test_key_pub()).unwrap()).unwrap()
}

fn read_feed(fixture: &str) -> (Vec<u8>, Vec<u8>) {
    let dir = feed_fixtures().join(fixture).join("update-feed");
    (
        fs::read(dir.join("prerelease.json")).unwrap(),
        fs::read(dir.join("prerelease.json.minisig")).unwrap(),
    )
}

#[test]
fn feed_fixtures_verify_with_test_key() {
    let keys = test_keys();
    assert_eq!(keys.ids().len(), 1);

    let (bytes, signature) = read_feed("available");
    let m: Manifest = manifest::read(&keys, &bytes, &signature, UpdateChannel::Prerelease).unwrap();
    assert_eq!(m.version, AVAILABLE);
    let archive = fs::read(
        feed_fixtures()
            .join("available")
            .join(&m.tag)
            .join(&m.asset),
    )
    .unwrap();
    assert_eq!(m.sha256, sha256_hex(&archive));
    assert_eq!(m.size, archive.len() as u64);

    let (bytes, signature) = read_feed("bad");
    assert!(keys.verify(&bytes, &signature));
    assert!(serde_json::from_slice::<serde_json::Value>(&bytes).is_err());

    let (bytes, signature) = read_feed("bad-signature");
    assert!(!keys.verify(&bytes, &signature));

    assert!(!feed_fixtures().join("none/update-feed").exists());
}

#[test]
#[ignore = "rewrites the committed feed fixtures; run by hand"]
fn regenerate_feed_fixtures() {
    let root = feed_fixtures();
    ensure_test_key(&root);

    let available = root.join("available");
    let _ = fs::remove_dir_all(&available);
    common::fake_release(&available, AVAILABLE, 0);

    let none = root.join("none");
    let _ = fs::remove_dir_all(&none);
    fs::create_dir_all(&none).unwrap();
    fs::write(
        none.join("README"),
        "An update feed with nothing published on it.\n",
    )
    .unwrap();

    let bad = root.join("bad");
    let _ = fs::remove_dir_all(&bad);
    write_signed_manifest(&bad, "prerelease", b"validly signed, but not a manifest\n");

    let bad_signature = root.join("bad-signature");
    let _ = fs::remove_dir_all(&bad_signature);
    let dir = bad_signature.join("update-feed");
    fs::create_dir_all(&dir).unwrap();
    let bytes = fs::read(available.join("update-feed/prerelease.json")).unwrap();
    let stranger =
        minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
    let signature = minisign::sign(None, &stranger.sk, &bytes[..], None, None).unwrap();
    fs::write(dir.join("prerelease.json"), &bytes).unwrap();
    fs::write(dir.join("prerelease.json.minisig"), signature.to_string()).unwrap();
}

/// Writes the test key pair when it is missing; an existing pair is kept,
/// so regenerating the fixtures doesn't change the key.
fn ensure_test_key(root: &Path) {
    let public = root.join("test-key.pub");
    let secret = root.join("test-key.key");
    if public.exists() && secret.exists() {
        return;
    }
    fs::create_dir_all(root).unwrap();
    let pair =
        minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
    let comment = "agent-office test key; release builds never trust it";
    fs::write(
        &public,
        format!("untrusted comment: {comment}\n{}\n", pair.pk.to_base64()),
    )
    .unwrap();
    fs::write(&secret, pair.sk.to_box(Some(comment)).unwrap().to_string()).unwrap();
}
