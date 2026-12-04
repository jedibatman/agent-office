#!/bin/sh
# Builds the notifier helper into <target>/notifier/AgentOfficeNotifier.app,
# signed ad hoc, where <target> is $CARGO_TARGET_DIR or the repo's target/
# (as for cargo, so `service install` finds it beside the binary). Run from
# anywhere; `service install` copies the result.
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
mkdir -p "$work/AgentOfficeNotifier.app/Contents/MacOS"
swiftc -O -o "$work/AgentOfficeNotifier.app/Contents/MacOS/agent-office-notifier" "$here/main.swift"
cp "$here/Info.plist" "$work/AgentOfficeNotifier.app/Contents/Info.plist"
codesign --force --sign - "$work/AgentOfficeNotifier.app"
rm -rf "$out"
mv "$work/AgentOfficeNotifier.app" "$out"
rmdir "$work"
echo "$out"
