#!/bin/sh
# Stamps the notifier's Info.plist (the path given) with its versions.
#
# CFBundleVersion is the repo's commit count, a build number that only grows.
# Notification Center keeps an app's icon until it sees a higher bundle
# version, so a version that never rises leaves an old (or blank) icon in
# place. When $AGENT_OFFICE_VERSION is set, its MAJOR.MINOR.PATCH becomes
# CFBundleShortVersionString and the whole string goes in the custom key
# AgentOfficeVersion; a stamped build fails when it can't count the commits.
set -eu
plist=$1
here=$(cd "$(dirname "$0")" && pwd)
buddy=/usr/libexec/PlistBuddy

root=$(cd "$here/../.." && pwd -P)

# Count only in this repo's own full clone: not a shallow one, and not some
# other repo that happens to hold an unpacked source folder.
count=""
if [ "$(git -C "$here" rev-parse --show-toplevel 2>/dev/null)" = "$root" ] &&
    [ "$(git -C "$here" rev-parse --is-shallow-repository 2>/dev/null)" = false ]; then
    count=$(git -C "$here" rev-list --count HEAD 2>/dev/null || true)
fi
if [ -n "$count" ]; then
    "$buddy" -c "Set :CFBundleVersion $count" "$plist"
elif [ -n "${AGENT_OFFICE_VERSION:-}" ]; then
    echo "stamp-version.sh: can't count the commits (not a full clone of this repo)" >&2
    exit 1
else
    echo "stamp-version.sh: can't count the commits; the bundle keeps its Info.plist version" >&2
fi

if [ -n "${AGENT_OFFICE_VERSION:-}" ]; then
    core=${AGENT_OFFICE_VERSION%%[-+]*}
    "$buddy" -c "Set :CFBundleShortVersionString $core" "$plist"
    "$buddy" -c "Add :AgentOfficeVersion string $AGENT_OFFICE_VERSION" "$plist"
fi
