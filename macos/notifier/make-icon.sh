#!/bin/sh
# Renders the app icon masters to an iconset and writes macos/notifier/AppIcon.icns
# (committed; build.sh copies it into the bundle), on the macOS app icon grid
# (--mac-grid) at every size. The small master draws the 16 and 32 px images,
# the full master the rest. Needs the web dependencies
# installed (pnpm --dir web install) and their Playwright Chromium.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
assets="$root/web/src/assets"
render="$root/web/scripts/render-icon.mjs"

tmp=$(mktemp -d "${TMPDIR:-/tmp}/make-icon.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
set="$tmp/AppIcon.iconset"
mkdir "$set"

# Apple's iconset names: icon_<pt>x<pt>.png at 1x, icon_<pt>x<pt>@2x.png at 2x.
node "$render" --mac-grid "$assets/app-icon-small.svg" \
    "16:$set/icon_16x16.png" \
    "32:$set/icon_16x16@2x.png" \
    "32:$set/icon_32x32.png"
node "$render" --mac-grid "$assets/app-icon.svg" \
    "64:$set/icon_32x32@2x.png" \
    "128:$set/icon_128x128.png" \
    "256:$set/icon_128x128@2x.png" \
    "256:$set/icon_256x256.png" \
    "512:$set/icon_256x256@2x.png" \
    "512:$set/icon_512x512.png" \
    "1024:$set/icon_512x512@2x.png"

iconutil -c icns -o "$here/AppIcon.icns" "$set"
echo "$here/AppIcon.icns"
