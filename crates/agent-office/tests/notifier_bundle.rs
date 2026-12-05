//! The notifier helper bundle's app icon.

use std::path::PathBuf;

fn notifier_file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../macos/notifier")
        .join(name)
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
