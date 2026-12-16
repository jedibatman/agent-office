#!/bin/sh
# Renders the app icon masters to an iconset and writes
# macos/notifier/AppIcon.icns (committed; build.sh copies it into the bundle),
# on the macOS app icon grid (--mac-grid) at every size. The small master
# draws the 16 and 32 px images, the full master the rest. It also renders the
# one-colour menu bar icon, web/src/assets/menu-icon.svg, to
# macos/notifier/MenuIcon.png (18 px) and MenuIcon@2x.png (36 px), committed
# too. Re-run it whenever a master changes. Needs the web dependencies
# installed (pnpm --dir web install) and their Playwright Chromium.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
assets="$root/web/src/assets"
render="$root/web/scripts/render-icon.mjs"

tmp=$(mktemp -d "${TMPDIR:-/tmp}/make-icon.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
iconset="$tmp/AppIcon.iconset"
mkdir "$iconset"

# Apple's iconset names: icon_<pt>x<pt>.png at 1x, icon_<pt>x<pt>@2x.png at 2x.
node "$render" --mac-grid "$assets/app-icon-small.svg" \
    "16:$iconset/icon_16x16.png" \
    "32:$iconset/icon_16x16@2x.png" \
    "32:$iconset/icon_32x32.png"
node "$render" --mac-grid "$assets/app-icon.svg" \
    "64:$iconset/icon_32x32@2x.png" \
    "128:$iconset/icon_128x128.png" \
    "256:$iconset/icon_128x128@2x.png" \
    "256:$iconset/icon_256x256.png" \
    "512:$iconset/icon_256x256@2x.png" \
    "512:$iconset/icon_512x512.png" \
    "1024:$iconset/icon_512x512@2x.png"

iconutil -c icns -o "$here/AppIcon.icns" "$iconset"
echo "$here/AppIcon.icns"

# The menu bar icon fills its canvas, as a template image does.
node "$render" "$assets/menu-icon.svg" \
    "18:$here/MenuIcon.png" \
    "36:$here/MenuIcon@2x.png"
