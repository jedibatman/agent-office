//! Finds the built UI and stamps the version.
//!
//! With `web/dist/index.html` present the shell embeds `web/dist`
//! (`cfg(ao_ui)`); without it a debug build serves a notice page and a
//! release build fails.
//!
//! `AGENT_OFFICE_VERSION`, when set, must be valid semver and becomes the
//! build's version; otherwise the build is a dev build, `0.0.0-dev+<short
//! commit>` (or `0.0.0-dev` when git can't say). Either way it is exported
//! to the crate as `AO_VERSION`.
//!
//! `AGENT_OFFICE_REPO`, when set, must be a GitHub `owner/name` slug and
//! names the repo whose releases and update feed the build follows;
//! otherwise it is [`DEFAULT_REPO`]. It is exported as `AO_REPO`.

use std::path::Path;
use std::process::Command;

/// The repo the build follows when `AGENT_OFFICE_REPO` isn't set.
const DEFAULT_REPO: &str = "jedibatman/agent-office";

/// The version to stamp: the validated `AGENT_OFFICE_VERSION`, else the
/// dev version.
fn version() -> String {
    match std::env::var("AGENT_OFFICE_VERSION") {
        Ok(stamp) => {
            if let Err(e) = semver::Version::parse(&stamp) {
                panic!("AGENT_OFFICE_VERSION is not valid semver ({stamp:?}): {e}");
            }
            stamp
        }
        Err(std::env::VarError::NotUnicode(_)) => {
            panic!("AGENT_OFFICE_VERSION is not valid semver: it is not UTF-8")
        }
        Err(std::env::VarError::NotPresent) => match short_commit() {
            Some(sha) => format!("0.0.0-dev+{sha}"),
            None => "0.0.0-dev".to_owned(),
        },
    }
}

/// The validated `AGENT_OFFICE_REPO`, else [`DEFAULT_REPO`].
fn repo() -> String {
    match std::env::var("AGENT_OFFICE_REPO") {
        Ok(slug) => {
            let part_ok = |p: &str| {
                !p.is_empty()
                    && !p.starts_with('.')
                    && p.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            };
            match slug.split_once('/') {
                Some((owner, name)) if part_ok(owner) && part_ok(name) => slug,
                _ => panic!("AGENT_OFFICE_REPO is not an owner/name slug ({slug:?})"),
            }
        }
        Err(std::env::VarError::NotUnicode(_)) => {
            panic!("AGENT_OFFICE_REPO is not an owner/name slug: it is not UTF-8")
        }
        Err(std::env::VarError::NotPresent) => DEFAULT_REPO.to_owned(),
    }
}

/// `git rev-parse --short HEAD`, or `None` when git fails or says nothing
/// usable.
fn short_commit() -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let sha = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (!sha.is_empty() && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
}

fn main() {
    println!("cargo:rerun-if-env-changed=AGENT_OFFICE_VERSION");
    // The plugin is embedded, so a change to it must rebuild the crate.
    println!("cargo:rerun-if-changed=../../plugin");
    println!("cargo:rustc-env=AO_VERSION={}", version());
    println!("cargo:rerun-if-env-changed=AGENT_OFFICE_REPO");
    println!("cargo:rustc-env=AO_REPO={}", repo());
    println!("cargo:rustc-check-cfg=cfg(ao_ui)");
    println!("cargo:rerun-if-changed=../../web/dist");
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let index = Path::new(&manifest).join("../../web/dist/index.html");
    if index.is_file() {
        println!("cargo:rustc-cfg=ao_ui");
    } else if std::env::var("PROFILE").as_deref() == Ok("release") {
        panic!(
            "web/dist is missing: run pnpm --dir web install --frozen-lockfile && pnpm --dir web build"
        );
    }
}
