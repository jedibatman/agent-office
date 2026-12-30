//! The notifier helper bundle: its verbs, its app icon and its version
//! stamp.

use std::path::PathBuf;

fn notifier_file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../macos/notifier")
        .join(name)
}

/// The update verb, `post-update <title> <body>`, posts with no `page`
/// entry, so a click on it opens the menu (`ClickRouter`) rather than a
/// page.
#[test]
fn notifier_handles_post_update_verb() {
    let read = |name: &str| {
        std::fs::read_to_string(notifier_file(name))
            .unwrap_or_else(|e| panic!("can't read {name}: {e}"))
    };
    // The verbs are parsed in AgentOfficeKit; the executable posts.
    let verbs = read("Sources/AgentOfficeKit/Verb.swift");
    let source = read("Sources/agent-office-notifier/main.swift");
    assert!(
        verbs.contains("agent-office-notifier post-update <title> <body>"),
        "the usage names the update verb"
    );
    assert!(
        verbs.contains(r#"case "post-update""#) && source.contains("case .postUpdate("),
        "the update verb is handled"
    );
    let post_update = source
        .split_once("func postUpdate(")
        .map(|(_, rest)| rest)
        .expect("main.swift has postUpdate");
    let post_update = post_update
        .split_once("\n    func ")
        .map_or(post_update, |(body, _)| body);
    assert!(
        post_update.contains("content.title = title") && post_update.contains("content.body"),
        "it posts the given title and body"
    );
    assert!(
        !post_update.contains("userInfo"),
        "an update notice carries no page"
    );
    // A click opens a page only when the notification names one.
    assert!(source.contains(r#"userInfo["page"] as? String"#));
}

/// The notifier's app id. It moved from `local.agent-office.notifier` on
/// 12/7/2026: Notification Center had kept a blank icon for the old id since
/// before the bundle had one, and macOS gives no way to clear that entry.
#[test]
fn notifier_bundle_id_is_notify() {
    let plist = std::fs::read_to_string(notifier_file("Info.plist"))
        .unwrap_or_else(|e| panic!("can't read Info.plist: {e}"));
    let after_key = plist
        .split_once("<key>CFBundleIdentifier</key>")
        .map(|(_, rest)| rest.trim_start())
        .expect("Info.plist has a CFBundleIdentifier key");
    assert!(
        after_key.starts_with("<string>local.agent-office.notify</string>"),
        "the notifier's id is local.agent-office.notify"
    );
}

#[test]
fn notifier_plist_names_app_icon_and_icns_exists() {
    let plist = std::fs::read_to_string(notifier_file("Info.plist"))
        .unwrap_or_else(|e| panic!("can't read Info.plist: {e}"));
    let after_key = plist
        .split_once("<key>CFBundleIconFile</key>")
        .map(|(_, rest)| rest.trim_start())
        .expect("Info.plist has a CFBundleIconFile key");
    assert!(
        after_key.starts_with("<string>AppIcon</string>"),
        "CFBundleIconFile names AppIcon"
    );

    let icns = std::fs::read(notifier_file("AppIcon.icns"))
        .unwrap_or_else(|e| panic!("can't read AppIcon.icns: {e}"));
    assert!(icns.starts_with(b"icns"), "AppIcon.icns is an icns file");
    let declared = u32::from_be_bytes(icns[4..8].try_into().expect("icns header has a length"));
    assert_eq!(
        usize::try_from(declared).expect("length fits"),
        icns.len(),
        "AppIcon.icns is whole: its header length matches the file"
    );
}

/// The menu bar icon, rendered by `make-icon.sh` from
/// `web/src/assets/menu-icon.svg`: a PNG at 18 px and its 2x at 36 px.
#[test]
fn menu_icon_pngs_exist_at_18_and_36_px() {
    for (name, size) in [("MenuIcon.png", 18), ("MenuIcon@2x.png", 36)] {
        let png =
            std::fs::read(notifier_file(name)).unwrap_or_else(|e| panic!("can't read {name}: {e}"));
        assert!(
            png.starts_with(b"\x89PNG\r\n\x1a\n") && png.get(12..16) == Some(&b"IHDR"[..]),
            "{name} is a PNG"
        );
        let dimension =
            |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().expect("4 bytes"));
        assert_eq!(
            (dimension(16), dimension(20)),
            (size, size),
            "{name} is {size} x {size} px"
        );
    }
}

/// Runs `stamp-version.sh` on a copy of the source Info.plist and returns it.
fn stamped_plist(version: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let plist = dir.path().join("Info.plist");
    std::fs::copy(notifier_file("Info.plist"), &plist).expect("copy Info.plist");
    let mut cmd = std::process::Command::new("sh");
    cmd.arg(notifier_file("stamp-version.sh")).arg(&plist);
    match version {
        Some(v) => cmd.env("AGENT_OFFICE_VERSION", v),
        None => cmd.env_remove("AGENT_OFFICE_VERSION"),
    };
    let out = cmd.output().expect("run stamp-version.sh");
    assert!(
        out.status.success(),
        "stamp-version.sh failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    (dir, plist)
}

fn plist_value(plist: &std::path::Path, key: &str) -> String {
    let out = std::process::Command::new("/usr/libexec/PlistBuddy")
        .arg("-c")
        .arg(format!("Print :{key}"))
        .arg(plist)
        .output()
        .expect("run PlistBuddy");
    assert!(out.status.success(), "{key} is missing");
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .trim()
        .to_owned()
}

fn commit_count() -> String {
    let out = std::process::Command::new("git")
        .args(["rev-list", "--count", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run git");
    assert!(out.status.success(), "git rev-list failed");
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .trim()
        .to_owned()
}

/// Notification Center keeps an app's icon until it sees a higher bundle
/// version, so every build must carry a build number that only grows.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's PlistBuddy")]
fn stamped_notifier_bundle_version_is_the_commit_count() {
    let (_dir, plist) = stamped_plist(Some("0.1.0-pre.7"));
    let count = commit_count();
    assert_eq!(plist_value(&plist, "CFBundleVersion"), count);
    assert!(
        count.parse::<u64>().expect("a number") > 1,
        "above the old build number 1"
    );
    assert_eq!(plist_value(&plist, "CFBundleShortVersionString"), "0.1.0");
    assert_eq!(plist_value(&plist, "AgentOfficeVersion"), "0.1.0-pre.7");
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's PlistBuddy")]
fn unstamped_notifier_bundle_version_is_the_commit_count() {
    let (_dir, plist) = stamped_plist(None);
    let count = commit_count();
    assert_eq!(plist_value(&plist, "CFBundleVersion"), count);
    assert!(
        count.parse::<u64>().expect("a number") > 1,
        "above the plist's own 1"
    );
}

/// Outside a clone of this repo the commits can't be counted: a stamped
/// build fails, and a source build keeps the plist's own version.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs macOS's PlistBuddy")]
fn notifier_stamp_outside_the_repo_fails_only_when_stamped() {
    let dir = tempfile::tempdir().expect("temp dir");
    let here = dir.path().join("macos/notifier");
    std::fs::create_dir_all(&here).expect("make folders");
    let script = here.join("stamp-version.sh");
    std::fs::copy(notifier_file("stamp-version.sh"), &script).expect("copy script");
    let plist = here.join("Info.plist");
    let run = |version: Option<&str>| {
        std::fs::copy(notifier_file("Info.plist"), &plist).expect("copy Info.plist");
        let mut cmd = std::process::Command::new("sh");
        cmd.arg(&script)
            .arg(&plist)
            .env("GIT_CEILING_DIRECTORIES", dir.path());
        match version {
            Some(v) => cmd.env("AGENT_OFFICE_VERSION", v),
            None => cmd.env_remove("AGENT_OFFICE_VERSION"),
        };
        cmd.output().expect("run stamp-version.sh")
    };

    let stamped = run(Some("0.1.0-pre.7"));
    assert!(!stamped.status.success(), "a stamped build must fail");

    let source = run(None);
    assert!(source.status.success(), "a source build goes on");
    assert_eq!(plist_value(&plist, "CFBundleVersion"), "1");
}
