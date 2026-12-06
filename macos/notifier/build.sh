#!/bin/sh
# Builds the notifier helper into <target>/notifier/AgentOfficeNotifier.app,
# signed ad hoc (or with $CODESIGN_IDENTITY, in $CODESIGN_KEYCHAIN when set),
# where <target> is $CARGO_TARGET_DIR or the repo's target/
# (as for cargo, so `service install` finds it beside the binary). Run from
# anywhere; `service install` copies the result. When $AGENT_OFFICE_VERSION is
# set, its MAJOR.MINOR.PATCH becomes the bundle's version and the whole
# string goes in the custom key AgentOfficeVersion.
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
swiftc -O -o "$work/AgentOfficeNotifier.app/Contents/MacOS/agent-office-notifier" "$here/main.swift"
cp "$here/Info.plist" "$work/AgentOfficeNotifier.app/Contents/Info.plist"
if [ -n "${AGENT_OFFICE_VERSION:-}" ]; then
    plist="$work/AgentOfficeNotifier.app/Contents/Info.plist"
    core=${AGENT_OFFICE_VERSION%%[-+]*}
    for key in CFBundleShortVersionString CFBundleVersion; do
        /usr/libexec/PlistBuddy -c "Set :$key $core" "$plist"
    done
    /usr/libexec/PlistBuddy -c "Add :AgentOfficeVersion string $AGENT_OFFICE_VERSION" "$plist"
fi
# The app icon (made by make-icon.sh), copied before signing so the seal covers it.
cp "$here/AppIcon.icns" "$work/AgentOfficeNotifier.app/Contents/Resources/AppIcon.icns"
if [ -n "${CODESIGN_KEYCHAIN:-}" ]; then
    codesign --force --sign "${CODESIGN_IDENTITY:--}" --keychain "$CODESIGN_KEYCHAIN" --timestamp=none "$work/AgentOfficeNotifier.app"
else
    codesign --force --sign "${CODESIGN_IDENTITY:--}" --timestamp=none "$work/AgentOfficeNotifier.app"
fi
rm -rf "$out"
mv "$work/AgentOfficeNotifier.app" "$out"
rmdir "$work"
echo "$out"
