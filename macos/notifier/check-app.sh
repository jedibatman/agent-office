#!/bin/sh
# Checks the layout of a built Agent Office.app (the path given, usually
# "target/app/Agent Office.app" after build.sh): its Info.plist names the id,
# name, executable and LSUIElement of the one app; both executables are in
# Contents/MacOS/; the icons are in Contents/Resources/; and both signatures
# verify, the inner binary's as local.agent-office. It only reads the app.
# Prints "ok" and exits 0, or names the first problem and exits 1.
set -eu
app=${1:?usage: check-app.sh <path to Agent Office.app>}
buddy=/usr/libexec/PlistBuddy

fail() {
    echo "check-app.sh: $*" >&2
    exit 1
}

[ -d "$app" ] || fail "$app is not a folder"
plist="$app/Contents/Info.plist"
[ -f "$plist" ] || fail "no Contents/Info.plist"

# expect <key> <value>: the Info.plist holds <value> for <key>.
expect() {
    got=$("$buddy" -c "Print :$1" "$plist" 2>/dev/null) || fail "Info.plist has no $1"
    [ "$got" = "$2" ] || fail "Info.plist $1 is '$got', not '$2'"
}
expect CFBundleIdentifier local.agent-office.notify
expect CFBundleName "Agent Office"
expect CFBundleExecutable "Agent Office"
expect CFBundlePackageType APPL
expect LSUIElement true

for exe in "Agent Office" agent-office; do
    [ -f "$app/Contents/MacOS/$exe" ] && [ -x "$app/Contents/MacOS/$exe" ] ||
        fail "Contents/MacOS/$exe is not an executable file"
done
for resource in AppIcon.icns MenuIcon.png MenuIcon@2x.png; do
    [ -f "$app/Contents/Resources/$resource" ] || fail "Contents/Resources/$resource is missing"
done

# identifier <path>: the identifier its signature carries.
identifier() {
    codesign --display --verbose=2 "$1" 2>&1 | sed -n 's/^Identifier=//p'
}
codesign --verify --strict "$app/Contents/MacOS/agent-office" || fail "the inner agent-office isn't validly signed"
[ "$(identifier "$app/Contents/MacOS/agent-office")" = local.agent-office ] ||
    fail "the inner agent-office isn't signed as local.agent-office"
codesign --verify --strict "$app" || fail "the app isn't validly signed"
[ "$(identifier "$app")" = local.agent-office.notify ] ||
    fail "the app isn't signed as local.agent-office.notify"
echo ok
