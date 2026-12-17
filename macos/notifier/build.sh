#!/bin/sh
# Builds the one app, <target>/app/Agent Office.app, where <target> is
# $CARGO_TARGET_DIR or the repo's target/ (as for cargo). Run from anywhere,
# after `cargo build --release`; `Agent Office.app/Contents/MacOS/agent-office
# service install` installs the result.
#
# Contents/MacOS/Agent Office is the Swift package's product (Package.swift),
# built by `swift build` into <target>/notifier/swiftpm: the notifier, and the
# menu bar app. Contents/MacOS/agent-office is the service and CLI binary,
# copied from $AGENT_OFFICE_BIN (default <target>/release/agent-office, which
# must exist). stamp-version.sh sets the bundle's versions (a build number
# that only grows). The inner binary is signed first, as local.agent-office,
# then the bundle: ad hoc, or with $CODESIGN_IDENTITY (in $CODESIGN_KEYCHAIN
# when set).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
target="${CARGO_TARGET_DIR:-$root/target}"
case "$target" in
    /*) ;;
    *) target="$PWD/$target" ;;
esac
binary="${AGENT_OFFICE_BIN:-$target/release/agent-office}"
case "$binary" in
    /*) ;;
    *) binary="$PWD/$binary" ;;
esac
if [ ! -f "$binary" ]; then
    echo "build.sh: $binary is missing; run cargo build --release first, or set AGENT_OFFICE_BIN" >&2
    exit 1
fi
name="Agent Office.app"
work="$target/app/build"
out="$target/app/$name"
app="$work/$name"
rm -rf "$work"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# No --arch: one native product, whose folder varies by toolchain and build
# system, so ask --show-bin-path. The host is Apple silicon, as the release
# runner is.
swift build -c release --package-path "$here" --scratch-path "$target/notifier/swiftpm"
bin=$(swift build -c release --package-path "$here" --scratch-path "$target/notifier/swiftpm" --show-bin-path)
cp "$bin/agent-office-notifier" "$app/Contents/MacOS/Agent Office"
cp "$binary" "$app/Contents/MacOS/agent-office"
chmod 755 "$app/Contents/MacOS/Agent Office" "$app/Contents/MacOS/agent-office"
cp "$here/Info.plist" "$app/Contents/Info.plist"
sh "$here/stamp-version.sh" "$app/Contents/Info.plist"
# The app icon (made by make-icon.sh), copied before signing so the seal covers it.
cp "$here/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
# The menu bar icon (also made by make-icon.sh), 1x and 2x, likewise.
cp "$here/MenuIcon.png" "$here/MenuIcon@2x.png" "$app/Contents/Resources/"

# sign [codesign options...] <path>: signs with the identity and keychain given.
sign() {
    if [ -n "${CODESIGN_KEYCHAIN:-}" ]; then
        codesign --force --sign "${CODESIGN_IDENTITY:--}" --keychain "$CODESIGN_KEYCHAIN" --timestamp=none "$@"
    else
        codesign --force --sign "${CODESIGN_IDENTITY:--}" --timestamp=none "$@"
    fi
}
# Nested code is signed before the bundle that seals it.
sign --identifier local.agent-office "$app/Contents/MacOS/agent-office"
sign "$app"
rm -rf "$out"
mv "$app" "$out"
rmdir "$work"
echo "$out"
