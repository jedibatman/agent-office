#!/bin/sh
# Builds the notifier helper into <target>/notifier/AgentOfficeNotifier.app,
# signed ad hoc (or with $CODESIGN_IDENTITY, in $CODESIGN_KEYCHAIN when set),
# where <target> is $CARGO_TARGET_DIR or the repo's target/
# (as for cargo, so `service install` finds it beside the binary). Run from
# anywhere; `service install` copies the result. The executable is the Swift
# package's product (Package.swift), built by `swift build` into
# <target>/notifier/swiftpm. stamp-version.sh sets the bundle's versions (a
# build number that only grows).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
target="${CARGO_TARGET_DIR:-$root/target}"
case "$target" in
    /*) ;;
    *) target="$PWD/$target" ;;
esac
work="$target/notifier/build"
out="$target/notifier/AgentOfficeNotifier.app"
rm -rf "$work"
mkdir -p "$work/AgentOfficeNotifier.app/Contents/MacOS" "$work/AgentOfficeNotifier.app/Contents/Resources"
# No --arch: one native product, whose folder varies by toolchain and build
# system, so ask --show-bin-path. The host is Apple silicon, as the release
# runner is.
swift build -c release --package-path "$here" --scratch-path "$target/notifier/swiftpm"
bin=$(swift build -c release --package-path "$here" --scratch-path "$target/notifier/swiftpm" --show-bin-path)
cp "$bin/agent-office-notifier" "$work/AgentOfficeNotifier.app/Contents/MacOS/agent-office-notifier"
cp "$here/Info.plist" "$work/AgentOfficeNotifier.app/Contents/Info.plist"
sh "$here/stamp-version.sh" "$work/AgentOfficeNotifier.app/Contents/Info.plist"
# The app icon (made by make-icon.sh), copied before signing so the seal covers it.
cp "$here/AppIcon.icns" "$work/AgentOfficeNotifier.app/Contents/Resources/AppIcon.icns"
# The menu bar icon (also made by make-icon.sh), 1x and 2x, likewise.
cp "$here/MenuIcon.png" "$here/MenuIcon@2x.png" "$work/AgentOfficeNotifier.app/Contents/Resources/"
if [ -n "${CODESIGN_KEYCHAIN:-}" ]; then
    codesign --force --sign "${CODESIGN_IDENTITY:--}" --keychain "$CODESIGN_KEYCHAIN" --timestamp=none "$work/AgentOfficeNotifier.app"
else
    codesign --force --sign "${CODESIGN_IDENTITY:--}" --timestamp=none "$work/AgentOfficeNotifier.app"
fi
rm -rf "$out"
mv "$work/AgentOfficeNotifier.app" "$out"
rmdir "$work"
echo "$out"
