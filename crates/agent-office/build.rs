//! Finds the built UI. With `web/dist/index.html` present the shell embeds
//! `web/dist` (`cfg(ao_ui)`); without it a debug build serves a notice
//! page and a release build fails.

use std::path::Path;

fn main() {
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
