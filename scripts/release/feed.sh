#!/bin/sh
# Rebuilds the signed update feed from the published releases and uploads
# what changed to the `update-feed` release (design D11 of add-self-update).
# stable.json names the newest stable release, prerelease.json the newest of
# either kind; a manifest whose bytes match the published one, under a
# signature that still verifies, is left alone, so a re-run with nothing new
# signs and uploads nothing.
# Inputs (environment):
#   GITHUB_REPOSITORY            owner/name of the repo this runs in
#   AGENT_OFFICE_REPO            the repo the build follows; must equal
#                                GITHUB_REPOSITORY
#   RUNNER_TEMP                  where the secret key file is written (as
#                                agent-office-update.key, mode 600) and
#                                removed on exit
#   UPDATE_SIGNING_KEY           the minisign secret key file's contents
#   UPDATE_SIGNING_KEY_PASSWORD  its password, given to minisign on stdin
#   UPDATE_KEYS_FILE             (optional, for tests) the public key file;
#                                default macos/signing/update-keys.pub
#   GH_TOKEN                     for `gh`
# Needs `gh`, `jq`, `minisign` and `shasum`.
set -eu

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
if [ "${AGENT_OFFICE_REPO:-}" != "$GITHUB_REPOSITORY" ]; then
    echo "this runs in $GITHUB_REPOSITORY, but AGENT_OFFICE_REPO is '${AGENT_OFFICE_REPO:-}'; the feed is only built for the repo the build follows" >&2
    exit 1
fi
: "${RUNNER_TEMP:?RUNNER_TEMP is not set}"

here=$(cd "$(dirname "$0")" && pwd)
keys_file=${UPDATE_KEYS_FILE:-$here/../../macos/signing/update-keys.pub}
repo=$GITHUB_REPOSITORY
feed_tag=update-feed
arch=aarch64-apple-darwin
keyfile=$RUNNER_TEMP/agent-office-update.key
work=$(mktemp -d "$RUNNER_TEMP/feed.XXXXXX")
trap 'rm -rf "$work" "$keyfile"' EXIT
trap 'exit 1' HUP INT TERM

# The public keys, one base64 line each; comments and blank lines skipped.
keys=$(tr -d '\r' < "$keys_file" | grep -v -e '^untrusted comment:' -e '^[[:space:]]*$' || true)
if [ -z "$keys" ]; then
    echo "no public key in $keys_file" >&2
    exit 1
fi

# prehashed <file>: <file>.minisig is a prehashed Ed25519 signature (`ED`),
# the only kind the updater accepts; `minisign -V` also takes legacy `Ed`.
prehashed() {
    [ "$(sed -n 2p "$1.minisig" | base64 --decode 2> /dev/null | head -c 2)" = ED ]
}

# verifies <file>: <file>.minisig verifies against a listed key.
verifies() {
    for key in $keys; do
        if minisign -V -P "$key" -m "$1" -x "$1.minisig" -q > /dev/null 2>&1; then
            return 0
        fi
    done
    return 1
}

# The newest published release of a channel, as "<tag> <published at>".
# Only tags of GitVersion's shapes, vX.Y.Z and vX.Y.Z-pre.N, count, compared
# by semver: numbers as numbers, and a release above its own prereleases.
releases=$(gh release list --repo "$repo" --limit 1000 --json tagName,isDraft,publishedAt)
newest() {
    printf '%s' "$releases" | jq -r --arg channel "$1" '
        [.[]
         | select(.isDraft | not)
         | . as $r
         | (.tagName | capture("^v(?<ma>0|[1-9][0-9]*)\\.(?<mi>0|[1-9][0-9]*)\\.(?<pa>0|[1-9][0-9]*)(-pre\\.(?<pre>0|[1-9][0-9]*))?$"))
         | select($channel == "prerelease" or .pre == null)
         | {tag: $r.tagName, at: $r.publishedAt,
            order: [(.ma | tonumber), (.mi | tonumber), (.pa | tonumber),
                    (if .pre == null then 1 else 0 end), ((.pre // "0") | tonumber)]}]
        | max_by(.order) // empty
        | "\(.tag) \(.at)"'
}

# What is published now; nothing when the feed release doesn't exist yet.
mkdir "$work/published" "$work/new" "$work/assets"
gh release download "$feed_tag" --repo "$repo" --dir "$work/published" > /dev/null 2>&1 || true

changed=
for channel in stable prerelease; do
    picked=$(newest "$channel")
    if [ -z "$picked" ]; then
        echo "$channel: no release yet, so no $channel.json"
        continue
    fi
    tag=${picked%% *}
    published_at=${picked#* }
    version=${tag#v}
    asset=agent-office-$version-$arch.tar.gz
    tarball=$work/assets/$asset
    if [ ! -f "$tarball" ]; then
        gh release download "$tag" --repo "$repo" --pattern "$asset" --dir "$work/assets"
    fi
    size=$(wc -c < "$tarball" | tr -d ' ')
    if [ "$size" -le 0 ] || [ "$size" -gt 268435456 ]; then
        echo "$asset is $size bytes; the updater takes 1 byte to 256 MiB" >&2
        exit 1
    fi
    sha256=$(shasum -a 256 < "$tarball" | cut -c1-64)
    manifest=$work/new/$channel.json
    jq -n -c -S \
        --arg channel "$channel" --arg version "$version" --arg tag "$tag" \
        --arg asset "$asset" --arg sha256 "$sha256" --argjson size "$size" \
        --arg url "https://github.com/$repo/releases/download/$tag/$asset" \
        --arg at "$published_at" '
        {schema: 1, channel: $channel, version: $version, tag: $tag, url: $url,
         asset: $asset, sha256: $sha256, size: $size,
         published_ms: (($at | sub("\\.[0-9]+Z$"; "Z") | fromdateiso8601) * 1000)}' \
        > "$manifest"
    old=$work/published/$channel.json
    if [ -f "$old" ] && [ -f "$old.minisig" ] && cmp -s "$manifest" "$old" && verifies "$old" && prehashed "$old"; then
        echo "$channel: $version, unchanged"
    else
        echo "$channel: $version, to be signed"
        changed="$changed $channel"
    fi
done

if [ -z "$changed" ]; then
    echo "the feed is current; nothing to sign or upload"
    exit 0
fi

# Sign what changed, then verify every new signature before uploading any.
: "${UPDATE_SIGNING_KEY:?UPDATE_SIGNING_KEY is not set}"
: "${UPDATE_SIGNING_KEY_PASSWORD:?UPDATE_SIGNING_KEY_PASSWORD is not set}"
rm -f "$keyfile"
(umask 077 && printf '%s\n' "$UPDATE_SIGNING_KEY" > "$keyfile")
chmod 600 "$keyfile"
for channel in $changed; do
    manifest=$work/new/$channel.json
    printf '%s\n' "$UPDATE_SIGNING_KEY_PASSWORD" |
        minisign -S -s "$keyfile" -m "$manifest" -x "$manifest.minisig" > /dev/null
done
rm -f "$keyfile"

uploads=
for channel in $changed; do
    if ! verifies "$work/new/$channel.json"; then
        echo "the new $channel.json signature verifies against no key in $keys_file; nothing uploaded" >&2
        exit 1
    fi
    if ! prehashed "$work/new/$channel.json"; then
        echo "the new $channel.json signature isn't prehashed Ed25519; nothing uploaded" >&2
        exit 1
    fi
    uploads="$uploads $channel.json $channel.json.minisig"
done

if ! gh release view "$feed_tag" --repo "$repo" > /dev/null 2>&1; then
    gh release create "$feed_tag" --repo "$repo" --prerelease --latest=false \
        --title "Update feed" \
        --notes "Signed update manifests that installed Agent Office builds read. Never delete this release."
fi
# shellcheck disable=SC2086 # $uploads is a list of plain file names
(cd "$work/new" && gh release upload "$feed_tag" $uploads --repo "$repo" --clobber)
echo "uploaded:$changed"
