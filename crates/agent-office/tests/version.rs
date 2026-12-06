//! The build's version stamp: the `--version` flag, the dev-build version
//! and the build script's handling of `AGENT_OFFICE_VERSION`.

use std::path::PathBuf;
use std::process::Command;

use agent_office::version::VERSION;
use semver::Version;

const BIN: &str = env!("CARGO_BIN_EXE_agent-office");

#[test]
fn version_flag_prints_version() {
    let out = Command::new(BIN).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("agent-office {VERSION}\n")
    );
}

#[test]
fn dev_build_version_sorts_below_releases() {
    // A stamped build (a release build, or a test run with the variable
    // set) has nothing to check here.
    if std::env::var_os("AGENT_OFFICE_VERSION").is_some() {
        return;
    }
    assert!(VERSION.starts_with("0.0.0-dev"), "{VERSION}");
    let dev = Version::parse(VERSION).expect("a dev version is valid semver");
    assert!(dev < Version::parse("0.1.0-pre.1").unwrap(), "{VERSION}");
}

/// `cargo build` of this package into a target folder of its own (kept
/// between runs, so only the first run compiles everything), with
/// `AGENT_OFFICE_VERSION` set to `stamp`.
fn nested_build(stamp: &str) -> (std::process::Output, PathBuf) {
    let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stamped-build");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args(["build", "--quiet", "--locked", "-p", "agent-office"])
        .arg("--target-dir")
        .arg(&target)
        .env("AGENT_OFFICE_VERSION", stamp)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    let binary = target.join("debug/agent-office");
    (out, binary)
}

#[test]
fn build_uses_stamped_version() {
    let (out, binary) = nested_build("0.1.0-pre.3");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(binary).arg("--version").output().unwrap();
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        "agent-office 0.1.0-pre.3\n"
    );
}

#[test]
fn build_refuses_invalid_version() {
    let (out, _) = nested_build("not-a-version");
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("AGENT_OFFICE_VERSION"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
