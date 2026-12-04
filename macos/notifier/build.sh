#!/bin/sh
# Builds the notifier helper into target/notifier/AgentOfficeNotifier.app,
# signed ad hoc. Run from anywhere; `service install` copies the result.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work="$root/target/notifier/build"
out="$root/target/notifier/AgentOfficeNotifier.app"
rm -rf "$work"
mkdir -p "$work/AgentOfficeNotifier.app/Contents/MacOS"
swiftc -O -o "$work/AgentOfficeNotifier.app/Contents/MacOS/agent-office-notifier" "$here/main.swift"
cp "$here/Info.plist" "$work/AgentOfficeNotifier.app/Contents/Info.plist"
codesign --force --sign - "$work/AgentOfficeNotifier.app"
rm -rf "$out"
mv "$work/AgentOfficeNotifier.app" "$out"
rmdir "$work"
echo "$out"
