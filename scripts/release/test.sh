#!/bin/sh
# Tests for the release scripts (guard.sh, publish.sh, prune.sh, feed.sh,
# notices.sh) and for the workflow's `paths` filter, tag version, notices
# check, packing and feed job, the test workflow a tag waits for, and the
# pull request check. A fake `gh`, `git`, `cargo`, `pnpm` and `minisign` on PATH
# record their arguments (one `gh|arg|arg` line per call) and serve
# fixtures; no network, no real repository, no real key. Run from anywhere:
# `sh scripts/release/test.sh`.
# Prints PASS or FAIL for each test and exits 1 when any failed.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
mkdir -p "$work/bin"
echo '[]' > "$work/none.json"

cat > "$work/bin/gh" <<'FAKE'
#!/bin/sh
{
    printf 'gh'
    for a in "$@"; do printf '|%s' "$a"; done
    printf '\n'
} >> "$FAKE_LOG"
# FAKE_ASSETS, when set, is a folder per release tag holding its assets:
# `release view` finds a release that has one, `create` makes one, `upload`
# copies into it and `download` copies out of it (failing, as gh does, when
# the release or the asset isn't there).
case "$1 $2" in
    "release view")
        [ "${FAKE_EXISTS:-no}" = yes ] ||
            { [ -n "${FAKE_ASSETS:-}" ] && [ -d "$FAKE_ASSETS/$3" ]; } ;;
    "release list") cat "$FAKE_RELEASES" ;;
    "release create")
        if [ -n "${FAKE_ASSETS:-}" ]; then mkdir -p "$FAKE_ASSETS/$3"; fi ;;
    "release upload")
        tag=$3
        shift 3
        for f in "$@"; do
            case "$f" in
                -*) break ;;
                *) cp "$f" "$FAKE_ASSETS/$tag/" || exit 1 ;;
            esac
        done ;;
    "release download")
        tag=$3
        shift 3
        pattern=
        dir=.
        while [ $# -gt 0 ]; do
            case "$1" in
                --pattern) pattern=$2; shift ;;
                --dir) dir=$2; shift ;;
            esac
            shift
        done
        [ -d "$FAKE_ASSETS/$tag" ] || { echo "release not found" >&2; exit 1; }
        if [ -n "$pattern" ]; then
            [ -f "$FAKE_ASSETS/$tag/$pattern" ] || { echo "no assets match" >&2; exit 1; }
            cp "$FAKE_ASSETS/$tag/$pattern" "$dir/"
        else
            [ -n "$(ls -A "$FAKE_ASSETS/$tag")" ] || { echo "no assets" >&2; exit 1; }
            cp "$FAKE_ASSETS/$tag/"* "$dir/"
        fi ;;
    *) : ;;
esac
FAKE
# The fake minisign stands in for `-S` (sign) and `-V` (verify). Signing
# needs the secret key file to hold FAKE_MINISIGN_SECRET and the password on
# standard input to be FAKE_MINISIGN_PASSWORD; it logs the key file's mode
# and writes a signature naming the file's hash and FAKE_MINISIGN_PUB (the
# public key of that secret), its second line the base64 of the algorithm
# (FAKE_MINISIGN_ALG, default `ED`, prehashed) and key bytes, as minisign's
# is. Verifying passes only for that public key and an unchanged file.
cat > "$work/bin/minisign" <<'FAKE'
#!/bin/sh
{
    printf 'minisign'
    for a in "$@"; do printf '|%s' "$a"; done
    printf '\n'
} >> "$FAKE_LOG"
mode=
key=
skey=
msg=
sig=
while [ $# -gt 0 ]; do
    case "$1" in
        -S | -V) mode=$1 ;;
        -P) key=$2; shift ;;
        -s) skey=$2; shift ;;
        -m) msg=$2; shift ;;
        -x) sig=$2; shift ;;
    esac
    shift
done
[ -n "$sig" ] || sig="$msg.minisig"
hash=$(shasum -a 256 < "$msg" | cut -c1-64)
case "$mode" in
    -S)
        IFS= read -r password || true
        [ "$password" = "$FAKE_MINISIGN_PASSWORD" ] || { echo "wrong password" >&2; exit 1; }
        [ "$(cat "$skey")" = "$FAKE_MINISIGN_SECRET" ] || { echo "not a secret key" >&2; exit 1; }
        echo "keymode|$(ls -l "$skey" | cut -c1-10)" >> "$FAKE_LOG"
        {
            printf 'untrusted comment: fake signature by %s of %s\n' "$FAKE_MINISIGN_PUB" "$hash"
            printf '%sfakekeyidfakesignaturebytes' "${FAKE_MINISIGN_ALG:-ED}" | base64
            printf 'trusted comment: fake\nZmFrZQ==\n'
        } > "$sig"
        ;;
    -V)
        [ -f "$sig" ] &&
            [ "$(sed -n 1p "$sig")" = "untrusted comment: fake signature by $key of $hash" ] ||
            { echo "Signature verification failed" >&2; exit 1; }
        ;;
    *) exit 2 ;;
esac
FAKE
cat > "$work/bin/git" <<'FAKE'
#!/bin/sh
printf 'git' >> "$FAKE_LOG"
for a in "$@"; do printf '|%s' "$a" >> "$FAKE_LOG"; done
printf '\n' >> "$FAKE_LOG"
case "$1" in
    rev-list) [ -n "${FAKE_TAG_SHA:-}" ] && echo "$FAKE_TAG_SHA" ;;
    merge-base) [ "${FAKE_NOT_ANCESTOR:-no}" != yes ] ;;
    tag)
        case " $* " in
            *" --no-merged "*)
                [ -z "${FAKE_TAG_LIST_FAILS:-}" ] || exit 1
                printf '%s\n' ${FAKE_NEWER_TAGS:-} ;;
            *) printf '%s\n' ${FAKE_TAGS_AT:-} ;;
        esac ;;
    *) : ;;
esac
FAKE
# The fake cargo and pnpm print FAKE_<TOOL>_OUT and exit with
# FAKE_<TOOL>_STATUS; without --prod, pnpm prints FAKE_PNPM_ALL_OUT.
for tool in cargo pnpm; do
    up=$(echo "$tool" | tr a-z A-Z)
    cat > "$work/bin/$tool" <<FAKE
#!/bin/sh
printf '$tool' >> "\$FAKE_LOG"
for a in "\$@"; do printf '|%s' "\$a" >> "\$FAKE_LOG"; done
printf '\n' >> "\$FAKE_LOG"
case " \$* " in
    *" --prod "*) cat "\$FAKE_${up}_OUT" ;;
    *) cat "\${FAKE_${up}_ALL_OUT:-\$FAKE_${up}_OUT}" ;;
esac
exit "\${FAKE_${up}_STATUS:-0}"
FAKE
done
chmod +x "$work/bin/gh" "$work/bin/git" "$work/bin/cargo" "$work/bin/pnpm" \
    "$work/bin/minisign"

jq_dir=$(dirname "$(command -v jq)")
failed=0
n=0

# run <script> [VAR=value ...]: runs scripts/release/<script> with a clean
# environment and the fakes first on PATH. Sets $rc, and leaves the output
# in $work/run_out, the fake calls in $work/log and $GITHUB_OUTPUT's lines in
# $work/gh_output.
run() {
    script=$1
    shift
    n=$((n + 1))
    : > "$work/log"
    : > "$work/gh_output"
    env -i PATH="$work/bin:$jq_dir:/usr/bin:/bin" HOME="$work" \
        FAKE_LOG="$work/log" GITHUB_OUTPUT="$work/gh_output" \
        FAKE_RELEASES="$work/none.json" \
        GITHUB_REPOSITORY=owner/repo GITHUB_SHA=aaaa1111 \
        "$@" sh "$here/$script" > "$work/run_out" 2>&1
    rc=$?
}

# report <name> <0 for pass>: prints the verdict.
report() {
    if [ "$2" -eq 0 ]; then
        echo "PASS $1"
    else
        echo "FAIL $1"
        failed=$((failed + 1))
        cat "$work/out" "$work/run_out" 2>/dev/null | sed 's/^/    /' | head -20
    fi
}

logged() { grep -F -q -- "$1" "$work/log"; }
output_is() { grep -x -q -- "$1" "$work/gh_output"; }

# --- guard ---------------------------------------------------------------

workflow_fails_on_tag_version_mismatch() {
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.1.5
    [ "$rc" -ne 0 ] || return 1
    grep -q 'does not match' "$work/run_out" || return 1
    ! output_is publish=true || return 1
    ! logged '|release|create' || return 1
}

workflow_skips_rerun_of_existing_release() {
    # A main run, then a tag run, whose release is already there on this
    # very commit.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.2 \
        FAKE_EXISTS=yes FAKE_TAG_SHA=aaaa1111
    [ "$rc" -eq 0 ] || return 1
    output_is publish=false || return 1
    logged 'git|rev-list|-n1|v0.1.1-pre.2' || return 1
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_EXISTS=yes FAKE_TAG_SHA=aaaa1111
    [ "$rc" -eq 0 ] || return 1
    output_is publish=false || return 1
    ! logged '|release|create' || return 1
}

workflow_fails_on_repeated_version() {
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.2 \
        FAKE_EXISTS=yes FAKE_TAG_SHA=bbbb2222
    [ "$rc" -ne 0 ] || return 1
    grep -q 'already exists' "$work/run_out" || return 1
    ! output_is publish=true || return 1
    # A release whose tag can't be found is no better.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.2 \
        FAKE_EXISTS=yes
    [ "$rc" -ne 0 ] || return 1
    grep -q 'already exists' "$work/run_out" || return 1
}

workflow_main_push_of_stable_version_defers_to_tag() {
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.2.0 \
        FAKE_TAGS_AT="v0.1.9 v0.2.0"
    [ "$rc" -eq 0 ] || return 1
    output_is publish=false || return 1
    # Nothing is out from this run, so the feed job doesn't run.
    output_is released=false || return 1
    ! logged '|release|create' || return 1
}

workflow_main_push_of_stable_version_without_tag_fails() {
    # A stable-looking version with no tag on the commit is a config drift,
    # not a push to defer.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.2.0 \
        FAKE_TAGS_AT="v0.1.9"
    [ "$rc" -ne 0 ] || return 1
    grep -q 'no tag v0.2.0' "$work/run_out" || return 1
    ! output_is publish=false || return 1
}

workflow_fails_on_leftover_draft() {
    echo '[{"tagName":"v0.2.0","isDraft":true,"isPrerelease":false,"createdAt":"2026-12-01T10:00:00Z"}]' > "$work/draft.json"
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_RELEASES="$work/draft.json" FAKE_TAG_SHA=aaaa1111
    [ "$rc" -ne 0 ] || return 1
    grep -q 'a draft v0.2.0 exists; delete it, then re-run' "$work/run_out" || return 1
    ! output_is publish=true || return 1
    ! output_is publish=false || return 1
}

workflow_tag_must_be_on_main() {
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_NOT_ANCESTOR=yes
    [ "$rc" -ne 0 ] || return 1
    grep -q 'not on main' "$work/run_out" || return 1
    logged 'git|merge-base|--is-ancestor|aaaa1111|origin/main' || return 1
    ! output_is publish=true || return 1
}

workflow_fails_on_unreleased_tag_elsewhere() {
    # No release, but the tag is already on another commit.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.2 \
        FAKE_TAG_SHA=bbbb2222
    [ "$rc" -ne 0 ] || return 1
    grep -q 'tag v0.1.1-pre.2 already points at' "$work/run_out" || return 1
    ! output_is publish=true || return 1
    # The same commit is fine.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.2 \
        FAKE_TAG_SHA=aaaa1111
    [ "$rc" -eq 0 ] || return 1
    output_is publish=true || return 1
}

guard_lets_a_new_version_through() {
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.3
    [ "$rc" -eq 0 ] || return 1
    output_is publish=true || return 1
    output_is released=true || return 1
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0
    [ "$rc" -eq 0 ] || return 1
    output_is publish=true || return 1
    output_is released=true || return 1
}

guard_reports_released_on_rerun() {
    # A re-run of a release already out on this commit publishes nothing
    # but lets the feed job run, so it can repair the feed.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.2 \
        FAKE_EXISTS=yes FAKE_TAG_SHA=aaaa1111
    [ "$rc" -eq 0 ] || return 1
    output_is publish=false || return 1
    output_is released=true || return 1
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_EXISTS=yes FAKE_TAG_SHA=aaaa1111
    [ "$rc" -eq 0 ] || return 1
    output_is publish=false || return 1
    output_is released=true || return 1
    # A refusal writes neither.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.2 \
        FAKE_EXISTS=yes FAKE_TAG_SHA=bbbb2222
    [ "$rc" -ne 0 ] || return 1
    ! grep -q released "$work/gh_output" || return 1
}

guard_refuses_a_stable_tag_behind_its_prerelease() {
    # 0.2.0 sorts above every 0.2.0-pre.N, so publishing it from a commit
    # older than one of them would put older code on the Macs that run it.
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_NEWER_TAGS="v0.2.0-pre.7 v0.2.0-pre.9"
    [ "$rc" -ne 0 ] || return 1
    logged 'git|tag|--list|v*-pre.*|--no-merged|aaaa1111' || return 1
    grep -q 'v0.2.0-pre.7 v0.2.0-pre.9' "$work/run_out" || return 1
    ! grep -q . "$work/gh_output" || return 1
    # main counts toward the next patch, so what precedes a minor or major
    # version has another number. Compared as numbers: 0.10.0 is above 0.9.1.
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.10.0 VERSION=0.10.0 \
        FAKE_NEWER_TAGS="v0.9.1-pre.10 v0.10.1-pre.1"
    [ "$rc" -ne 0 ] || return 1
    grep -q 'v0.9.1-pre.10' "$work/run_out" || return 1
    ! grep -q 'v0.10.1-pre.1' "$work/run_out" || return 1
    # A prerelease of a later version sorts above the tag, so it can stay.
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_NEWER_TAGS="v0.2.1-pre.1"
    [ "$rc" -eq 0 ] || return 1
    output_is publish=true || return 1
    # If git can't list the tags, nothing is published.
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_TAG_LIST_FAILS=yes
    [ "$rc" -ne 0 ] || return 1
    ! grep -q . "$work/gh_output" || return 1
    # A re-run of a release already out still repairs the feed.
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0 \
        FAKE_NEWER_TAGS="v0.2.0-pre.9" FAKE_EXISTS=yes FAKE_TAG_SHA=aaaa1111
    [ "$rc" -eq 0 ] || return 1
    output_is released=true || return 1
    # A prerelease isn't held to it.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.2.0-pre.8 \
        FAKE_NEWER_TAGS="v0.2.0-pre.9"
    [ "$rc" -eq 0 ] || return 1
    output_is publish=true || return 1
}

workflow_runs_by_hand_only_from_main() {
    # The workflow can be started by hand.
    grep -x -q '  workflow_dispatch:' "$root/.github/workflows/release.yml" || return 1
    # A hand-started run on another branch publishes nothing.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=feature VERSION=0.1.1-pre.3
    [ "$rc" -ne 0 ] || return 1
    grep -q 'only from main' "$work/run_out" || return 1
    ! output_is publish=true || return 1
    ! logged '|release|' || return 1
    # On main it goes through like a push.
    run guard.sh GITHUB_REF_TYPE=branch GITHUB_REF_NAME=main VERSION=0.1.1-pre.3
    [ "$rc" -eq 0 ] || return 1
    output_is publish=true || return 1
    # On a prerelease tag (which a push never triggers) it publishes nothing.
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.1.1-pre.3 VERSION=0.1.1-pre.3
    [ "$rc" -ne 0 ] || return 1
    grep -q 'a prerelease' "$work/run_out" || return 1
    ! output_is publish=true || return 1
    ! logged '|release|' || return 1
}

# --- prune ---------------------------------------------------------------

workflow_keeps_newest_twenty_prereleases() {
    # 21 prereleases (day 1 oldest) and two stable releases, written in no
    # date order, so only sorting by date finds the oldest.
    {
        echo '['
        echo '{"tagName":"v0.1.1-pre.7","isPrerelease":true,"createdAt":"2026-11-07T10:00:00Z"},'
        echo '{"tagName":"v0.2.0","isPrerelease":false,"createdAt":"2026-12-01T10:00:00Z"},'
        echo '{"tagName":"v0.1.1-pre.1","isPrerelease":true,"createdAt":"2026-11-01T10:00:00Z"},'
        d=21
        while [ "$d" -ge 2 ]; do
            if [ "$d" -ne 7 ]; then
                printf '{"tagName":"v0.1.1-pre.%d","isPrerelease":true,"createdAt":"2026-11-%02dT10:00:00Z"},\n' "$d" "$d"
            fi
            d=$((d - 1))
        done
        echo '{"tagName":"v0.1.0","isPrerelease":false,"createdAt":"2026-10-01T10:00:00Z"}'
        echo ']'
    } > "$work/releases.json"
    run prune.sh FAKE_RELEASES="$work/releases.json"
    [ "$rc" -eq 0 ] || return 1
    deletes=$(grep -c '|release|delete|' "$work/log")
    [ "$deletes" -eq 1 ] || return 1
    logged 'gh|release|delete|v0.1.1-pre.1|--repo|owner/repo|--cleanup-tag|--yes' || return 1
    ! logged 'v0.1.0' || return 1
    ! logged 'v0.2.0' || return 1

    # Twenty or fewer: nothing is deleted.
    sed -e '/pre\.1"/d' -e '/pre\.1",/d' "$work/releases.json" > "$work/fewer.json"
    run prune.sh FAKE_RELEASES="$work/fewer.json"
    [ "$rc" -eq 0 ] || return 1
    ! logged '|release|delete|' || return 1
}

prune_never_deletes_update_feed() {
    # update-feed is the oldest prerelease, beside 20 v<version> ones.
    {
        echo '['
        echo '{"tagName":"update-feed","isPrerelease":true,"createdAt":"2026-10-15T10:00:00Z"},'
        d=21
        while [ "$d" -ge 2 ]; do
            printf '{"tagName":"v0.1.1-pre.%d","isPrerelease":true,"createdAt":"2026-11-%02dT10:00:00Z"},\n' "$d" "$d"
            d=$((d - 1))
        done
        echo '{"tagName":"v0.1.0","isPrerelease":false,"createdAt":"2026-10-01T10:00:00Z"}'
        echo ']'
    } > "$work/releases.json"
    run prune.sh FAKE_RELEASES="$work/releases.json"
    [ "$rc" -eq 0 ] || return 1
    ! logged '|release|delete|' || return 1
    # With 21 v<version> prereleases, the oldest of those goes, not the feed.
    jq '. + [{"tagName":"v0.1.1-pre.1","isPrerelease":true,"createdAt":"2026-11-01T10:00:00Z"}]' \
        "$work/releases.json" > "$work/more.json"
    run prune.sh FAKE_RELEASES="$work/more.json"
    [ "$rc" -eq 0 ] || return 1
    [ "$(grep -c '|release|delete|' "$work/log")" -eq 1 ] || return 1
    logged 'gh|release|delete|v0.1.1-pre.1|' || return 1
    ! logged 'update-feed' || return 1
}

# --- feed ----------------------------------------------------------------

# The fake key pair: the secret (two lines, like minisign's), its password,
# its public key, and another public key that verifies nothing it signs.
feed_secret=$(printf 'untrusted comment: fake secret key\nFAKESECRETKEYBYTES')
feed_password='fake password 1'
feed_pub=RWQgoodgoodgoodgoodgoodgoodgoodgoodgoodgoodgoodgoodgoodgoo
feed_other=RWQotherotherotherotherotherotherotherotherotherotherothe
feed_keyfile=$work/runner/agent-office-update.key

# feed_setup [<public key> ...]: no releases, no feed, and a key file
# holding the keys given (default: the signer's).
feed_setup() {
    rm -rf "$work/assets" "$work/runner"
    mkdir -p "$work/assets" "$work/runner"
    echo '[]' > "$work/feed_releases.json"
    [ $# -gt 0 ] || set -- "$feed_pub"
    {
        echo 'untrusted comment: fake update keys'
        for k in "$@"; do printf '%s\n\n' "$k"; done
    } > "$work/keys.pub"
}

# feed_release <tag> <published at> [draft]: a release with its tarball.
feed_release() {
    v=${1#v}
    mkdir -p "$work/assets/$1"
    printf 'tarball of %s\n' "$v" > "$work/assets/$1/agent-office-$v-aarch64-apple-darwin.tar.gz"
    jq --arg t "$1" --arg at "$2" --argjson draft "${3:-false}" \
        '. + [{tagName: $t, isDraft: $draft, isPrerelease: ($t | contains("-")),
               createdAt: $at, publishedAt: $at}]' \
        "$work/feed_releases.json" > "$work/feed_releases.tmp"
    mv "$work/feed_releases.tmp" "$work/feed_releases.json"
}

# feed [VAR=value ...]: runs feed.sh on the fixtures as owner/repo.
feed() {
    run feed.sh AGENT_OFFICE_REPO=owner/repo RUNNER_TEMP="$work/runner" \
        FAKE_RELEASES="$work/feed_releases.json" FAKE_ASSETS="$work/assets" \
        UPDATE_KEYS_FILE="$work/keys.pub" \
        UPDATE_SIGNING_KEY="$feed_secret" UPDATE_SIGNING_KEY_PASSWORD="$feed_password" \
        FAKE_MINISIGN_SECRET="$feed_secret" FAKE_MINISIGN_PASSWORD="$feed_password" \
        FAKE_MINISIGN_PUB="$feed_pub" "$@"
}

# names <channel> <version>: the published <channel>.json names <version>
# and has a signature beside it.
names() {
    f=$work/assets/update-feed/$1.json
    [ -f "$f" ] || { echo "no $1.json"; return 1; }
    [ -f "$f.minisig" ] || { echo "no $1.json.minisig"; return 1; }
    jq -e --arg c "$1" --arg v "$2" '.channel == $c and .version == $v' "$f" > /dev/null ||
        { echo "$1.json is $(cat "$f")"; return 1; }
}

# The secret never shows in an argument or the output, and no key file is
# left behind.
no_secret_left() {
    ! grep -F -q 'FAKESECRETKEYBYTES' "$work/log" "$work/run_out" || return 1
    ! grep -F -q "$feed_password" "$work/log" "$work/run_out" || return 1
    [ ! -e "$feed_keyfile" ] || { echo "key file left behind"; return 1; }
}

feed_writes_prerelease_manifest() {
    feed_setup
    feed_release v0.1.0 2026-11-01T10:00:00Z
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    # A draft and a tag that isn't a version are not releases to offer.
    feed_release v0.2.0-pre.5 2026-12-02T10:00:00Z true
    jq '. + [{tagName: "update-feed", isDraft: false, isPrerelease: true,
              createdAt: "2026-12-03T10:00:00Z", publishedAt: "2026-12-03T10:00:00Z"}]' \
        "$work/feed_releases.json" > "$work/feed_releases.tmp"
    mv "$work/feed_releases.tmp" "$work/feed_releases.json"
    feed
    [ "$rc" -eq 0 ] || return 1
    names prerelease 0.2.0-pre.4 || return 1
    names stable 0.1.0 || return 1
    asset=agent-office-0.2.0-pre.4-aarch64-apple-darwin.tar.gz
    tarball=$work/assets/v0.2.0-pre.4/$asset
    sha=$(shasum -a 256 < "$tarball" | cut -c1-64)
    size=$(wc -c < "$tarball" | tr -d ' ')
    jq -e --arg sha "$sha" --argjson size "$size" --arg asset "$asset" '
        .schema == 1 and .tag == "v0.2.0-pre.4" and .asset == $asset
        and .url == "https://github.com/owner/repo/releases/download/v0.2.0-pre.4/\($asset)"
        and .sha256 == $sha and .size == $size and .published_ms == 1796119200000
        and (keys | length) == 9' \
        "$work/assets/update-feed/prerelease.json" > /dev/null ||
        { cat "$work/assets/update-feed/prerelease.json"; return 1; }
    # The feed release is made as a prerelease that is never "latest", and
    # the manifests go up with their signatures, replacing what was there.
    logged 'gh|release|create|update-feed|' || return 1
    logged '|--prerelease|' || return 1
    logged '|--latest=false|' || return 1
    logged 'gh|release|upload|update-feed|' || return 1
    logged '|--clobber' || return 1
    # The key was written private, read through -s, the password on stdin.
    logged 'keymode|-rw-------' || return 1
    logged "minisign|-S|-s|$feed_keyfile|" || return 1
    no_secret_left || return 1
}

feed_stable_tag_moves_prerelease_forward() {
    feed_setup
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed_release v0.2.0 2026-12-02T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    names stable 0.2.0 || return 1
    names prerelease 0.2.0 || return 1
}

feed_stable_tag_keeps_newer_prerelease() {
    feed_setup
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed_release v0.2.1-pre.1 2026-12-02T10:00:00Z
    feed_release v0.2.0 2026-12-03T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    names stable 0.2.0 || return 1
    names prerelease 0.2.1-pre.1 || return 1
}

feed_rebuild_skips_unchanged_manifests() {
    feed_setup
    feed_release v0.1.0 2026-11-01T10:00:00Z
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    first=$(cat "$work/assets/update-feed/prerelease.json")
    # Again with nothing new: nothing is signed or uploaded, and the key is
    # never written.
    feed
    [ "$rc" -eq 0 ] || return 1
    ! logged 'minisign|-S' || return 1
    ! logged 'keymode|' || return 1
    ! logged '|release|upload' || return 1
    ! logged '|release|create' || return 1
    [ "$(cat "$work/assets/update-feed/prerelease.json")" = "$first" ] || return 1
    # A published signature that no longer verifies is replaced, alone.
    echo 'stale' > "$work/assets/update-feed/prerelease.json.minisig"
    feed
    [ "$rc" -eq 0 ] || return 1
    [ "$(grep -c 'minisign|-S' "$work/log")" -eq 1 ] || return 1
    logged '|-m|' || return 1
    grep 'minisign|-S' "$work/log" | grep -F -q 'prerelease.json' || return 1
    names prerelease 0.2.0-pre.4 || return 1
    # A new prerelease changes only prerelease.json.
    feed_release v0.2.0-pre.5 2026-12-02T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    [ "$(grep -c 'minisign|-S' "$work/log")" -eq 1 ] || return 1
    ! grep 'gh|release|upload' "$work/log" | grep -F -q 'stable.json' || return 1
    names prerelease 0.2.0-pre.5 || return 1
    names stable 0.1.0 || return 1
    no_secret_left || return 1
}

feed_uploads_only_after_verify() {
    # The key file holds only a key the secret doesn't match.
    feed_setup "$feed_other"
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed
    [ "$rc" -ne 0 ] || return 1
    logged "minisign|-V|-P|$feed_other|" || return 1
    ! logged '|release|upload' || return 1
    ! logged '|release|create' || return 1
    [ ! -e "$work/assets/update-feed" ] || return 1
    no_secret_left || return 1
    # When it does verify, every check comes before the upload.
    feed_setup
    feed_release v0.1.0 2026-11-01T10:00:00Z
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    last_verify=$(grep -n 'minisign|-V' "$work/log" | tail -1 | cut -d: -f1)
    upload=$(grep -n 'gh|release|upload' "$work/log" | head -1 | cut -d: -f1)
    [ -n "$last_verify" ] && [ -n "$upload" ] && [ "$last_verify" -lt "$upload" ] || return 1
    # A key file with no key stops it before anything is signed.
    feed_setup
    echo 'untrusted comment: nothing here' > "$work/keys.pub"
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed
    [ "$rc" -ne 0 ] || return 1
    ! logged 'minisign|-S' || return 1
    ! logged '|release|upload' || return 1
}

feed_refuses_legacy_signature() {
    # minisign -V takes a legacy (not prehashed) signature; the updater doesn't.
    feed_setup
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed FAKE_MINISIGN_ALG=Ed
    [ "$rc" -ne 0 ] || return 1
    grep -q 'prehashed' "$work/run_out" || return 1
    logged 'minisign|-S' || return 1
    ! logged '|release|upload' || return 1
    ! logged '|release|create' || return 1
    no_secret_left || return 1
}

feed_refuses_empty_tarball() {
    feed_setup
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    tarball=$work/assets/v0.2.0-pre.4/agent-office-0.2.0-pre.4-aarch64-apple-darwin.tar.gz
    : > "$tarball"
    feed
    [ "$rc" -ne 0 ] || return 1
    grep -q 'is 0 bytes' "$work/run_out" || return 1
    ! logged 'minisign|-S' || return 1
    ! logged '|release|upload' || return 1
    no_secret_left || return 1
    # One byte over 256 MiB (a sparse file) fails the same way.
    rm -f "$tarball"
    dd if=/dev/zero of="$tarball" bs=1 count=0 seek=268435457 2> /dev/null
    feed
    [ "$rc" -ne 0 ] || return 1
    grep -q 'is 268435457 bytes' "$work/run_out" || return 1
    ! logged 'minisign|-S' || return 1
    ! logged '|release|upload' || return 1
    no_secret_left || return 1
}

feed_verifies_against_any_listed_key() {
    # Two keys while rotating; the secret matches the second.
    feed_setup "$feed_other" "$feed_pub"
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    logged "minisign|-V|-P|$feed_other|" || return 1
    logged "minisign|-V|-P|$feed_pub|" || return 1
    names prerelease 0.2.0-pre.4 || return 1
}

feed_refuses_other_repo() {
    feed_setup
    feed_release v0.2.0-pre.4 2026-12-01T10:00:00Z
    feed AGENT_OFFICE_REPO=someone/else
    [ "$rc" -ne 0 ] || return 1
    grep -q 'someone/else' "$work/run_out" || return 1
    # Before it lists, signs or writes anything.
    [ ! -s "$work/log" ] || return 1
    [ ! -e "$feed_keyfile" ] || return 1
    feed AGENT_OFFICE_REPO=
    [ "$rc" -ne 0 ] || return 1
    [ ! -s "$work/log" ] || return 1
}

feed_versions_compare_as_semver() {
    # 0.2.0-pre.10 is newer than 0.2.0-pre.9, whatever the dates say.
    feed_setup
    feed_release v0.2.0-pre.10 2026-12-01T10:00:00Z
    feed_release v0.2.0-pre.9 2026-12-02T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    names prerelease 0.2.0-pre.10 || return 1
    [ ! -e "$work/assets/update-feed/stable.json" ] || return 1
    # 0.2.0 is newer than 0.2.0-pre.9.
    feed_setup
    feed_release v0.2.0 2026-11-01T10:00:00Z
    feed_release v0.2.0-pre.9 2026-12-01T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    names prerelease 0.2.0 || return 1
    names stable 0.2.0 || return 1
    # 0.10.0 is newer than 0.9.0.
    feed_setup
    feed_release v0.10.0 2026-11-01T10:00:00Z
    feed_release v0.9.0 2026-12-01T10:00:00Z
    feed
    [ "$rc" -eq 0 ] || return 1
    names stable 0.10.0 || return 1
}

# --- publish -------------------------------------------------------------

workflow_main_push_publishes_prerelease() {
    : > "$work/a.tar.gz"
    : > "$work/a.tar.gz.sha256"
    run publish.sh GITHUB_REF_TYPE=branch VERSION=0.1.1-pre.3 TARBALL="$work/a.tar.gz"
    [ "$rc" -eq 0 ] || return 1
    logged "gh|release|create|v0.1.1-pre.3|$work/a.tar.gz|$work/a.tar.gz.sha256|" || return 1
    logged '|--title|Agent Office 0.1.1-pre.3|' || return 1
    logged '|--generate-notes' || return 1
    logged '|--prerelease|--target|aaaa1111' || return 1
    ! logged '--verify-tag' || return 1
    ! logged '|--latest' || return 1
}

workflow_tag_publishes_stable() {
    : > "$work/a.tar.gz"
    : > "$work/a.tar.gz.sha256"
    run publish.sh GITHUB_REF_TYPE=tag VERSION=0.2.0 TARBALL="$work/a.tar.gz"
    [ "$rc" -eq 0 ] || return 1
    logged 'gh|release|create|v0.2.0|' || return 1
    logged '|--title|Agent Office 0.2.0|' || return 1
    logged '|--verify-tag' || return 1
    ! logged '--prerelease' || return 1
    ! logged '--target' || return 1
    # Assets that aren't there stop it before anything is created.
    run publish.sh GITHUB_REF_TYPE=tag VERSION=0.2.0 TARBALL="$work/none.tar.gz"
    [ "$rc" -ne 0 ] || return 1
    ! logged '|release|create' || return 1
}

workflow_stable_release_uses_written_notes() {
    : > "$work/a.tar.gz"
    : > "$work/a.tar.gz.sha256"
    rm -rf "$work/notes"
    mkdir "$work/notes"
    echo 'What 0.2.0 brings.' > "$work/notes/0.2.0.md"
    printf ' \n\n' > "$work/notes/0.3.0.md"
    run publish.sh GITHUB_REF_TYPE=tag VERSION=0.2.0 TARBALL="$work/a.tar.gz" NOTES_DIR="$work/notes"
    [ "$rc" -eq 0 ] || return 1
    logged "|--notes-file|$work/notes/0.2.0.md" || return 1
    logged '|--verify-tag' || return 1
    ! logged '--generate-notes' || return 1
    # A blank file or none falls back to GitHub's list, and says so.
    for v in 0.3.0 0.4.0; do
        run publish.sh GITHUB_REF_TYPE=tag VERSION=$v TARBALL="$work/a.tar.gz" NOTES_DIR="$work/notes"
        [ "$rc" -eq 0 ] || return 1
        logged '|--generate-notes' || return 1
        ! logged '--notes-file' || return 1
        grep -F -q "no notes in docs/releases/$v.md" "$work/run_out" || return 1
    done
    # The real folder, with the real notes of 0.1.0.
    run publish.sh GITHUB_REF_TYPE=tag VERSION=0.1.0 TARBALL="$work/a.tar.gz"
    [ "$rc" -eq 0 ] || return 1
    logged '/docs/releases/0.1.0.md|--verify-tag' || return 1
    # A prerelease never takes them, even if a file has its version.
    echo 'x' > "$work/notes/0.2.1-pre.1.md"
    run publish.sh GITHUB_REF_TYPE=branch VERSION=0.2.1-pre.1 TARBALL="$work/a.tar.gz" NOTES_DIR="$work/notes"
    [ "$rc" -eq 0 ] || return 1
    logged '|--generate-notes' || return 1
    ! logged '--notes-file' || return 1
}

# --- notices -------------------------------------------------------------

# notices_fixtures: writes a Cargo graph and a pnpm licence list under
# $work/nf, with package folders holding their licence files. The workspace
# member ws depends on alpha (normal, and dev too) and plain (normal), on
# devdep (dev) and builddep (build); alpha depends on the proc-macro beta;
# devdep depends on devchild. beta and the web package wtwo ship the same
# text; plain ships only a blank LICENSE. pnpm's full list adds the dev
# packages vite and @vitejs/plugin-vue (bundled) and vitest (not).
# ALPHA_VERSION, PLAIN_LICENCE and PLAIN_AUTHORS (a JSON list's insides)
# vary the graph.
notices_fixtures() {
    nf=$work/nf
    rm -rf "$nf"
    mkdir -p "$nf/root"
    for p in ws alpha beta plain devdep builddep devchild wone1 wone2 wtwo \
        vite plugin-vue vitest; do
        mkdir -p "$nf/pkg/$p"
        echo "$p readme" > "$nf/pkg/$p/README.md"
    done
    printf 'alpha licence text\nCopyright alpha\n' > "$nf/pkg/alpha/LICENSE"
    printf 'shared licence text\r\nfor beta and wtwo   \r\n\r\n' > "$nf/pkg/beta/LICENSE-APACHE"
    printf '\nshared licence text\nfor beta and wtwo\n' > "$nf/pkg/wtwo/LICENSE"
    echo 'devdep licence text' > "$nf/pkg/devdep/LICENSE"
    echo 'builddep licence text' > "$nf/pkg/builddep/LICENSE"
    echo 'devchild licence text' > "$nf/pkg/devchild/LICENSE"
    echo 'wone first licence text' > "$nf/pkg/wone1/license.md"
    echo 'wone second licence text' > "$nf/pkg/wone2/Licence"
    mkdir "$nf/pkg/wone2/LICENSES"
    printf '  \n\t\n' > "$nf/pkg/plain/LICENSE"
    echo 'vite licence text' > "$nf/pkg/vite/LICENSE.md"
    echo 'plugin-vue licence text' > "$nf/pkg/plugin-vue/LICENSE"
    echo 'vitest licence text' > "$nf/pkg/vitest/LICENSE"
    plain_authors=${PLAIN_AUTHORS-'"Jane Doe <jane@example.com>", "Joe Bloggs"'}
    cat > "$nf/cargo.json" <<JSON
{
  "packages": [
    {"id": "ws#0.1.0", "name": "ws", "version": "0.1.0", "license": "MIT", "authors": [], "manifest_path": "$nf/pkg/ws/Cargo.toml"},
    {"id": "alpha#${ALPHA_VERSION:-1.0.0}", "name": "alpha", "version": "${ALPHA_VERSION:-1.0.0}", "license": "MIT", "authors": ["A <a@example.com>"], "manifest_path": "$nf/pkg/alpha/Cargo.toml"},
    {"id": "beta#2.0.0", "name": "beta", "version": "2.0.0", "license": "Apache-2.0", "authors": [], "manifest_path": "$nf/pkg/beta/Cargo.toml"},
    {"id": "plain#0.3.0", "name": "plain", "version": "0.3.0", "license": "${PLAIN_LICENCE:-MIT}", "authors": [$plain_authors], "manifest_path": "$nf/pkg/plain/Cargo.toml"},
    {"id": "devdep#1.0.0", "name": "devdep", "version": "1.0.0", "license": "MIT", "authors": [], "manifest_path": "$nf/pkg/devdep/Cargo.toml"},
    {"id": "builddep#1.0.0", "name": "builddep", "version": "1.0.0", "license": "MIT", "authors": [], "manifest_path": "$nf/pkg/builddep/Cargo.toml"},
    {"id": "devchild#1.0.0", "name": "devchild", "version": "1.0.0", "license": "MIT", "authors": [], "manifest_path": "$nf/pkg/devchild/Cargo.toml"}
  ],
  "workspace_members": ["ws#0.1.0"],
  "resolve": {"nodes": [
    {"id": "ws#0.1.0", "deps": [
      {"pkg": "alpha#${ALPHA_VERSION:-1.0.0}", "dep_kinds": [{"kind": "dev", "target": null}, {"kind": null, "target": null}]},
      {"pkg": "plain#0.3.0", "dep_kinds": [{"kind": null, "target": null}]},
      {"pkg": "devdep#1.0.0", "dep_kinds": [{"kind": "dev", "target": null}]},
      {"pkg": "builddep#1.0.0", "dep_kinds": [{"kind": "build", "target": null}]}]},
    {"id": "alpha#${ALPHA_VERSION:-1.0.0}", "deps": [
      {"pkg": "beta#2.0.0", "dep_kinds": [{"kind": null, "target": null}]}]},
    {"id": "beta#2.0.0", "deps": []},
    {"id": "plain#0.3.0", "deps": []},
    {"id": "devdep#1.0.0", "deps": [
      {"pkg": "devchild#1.0.0", "dep_kinds": [{"kind": null, "target": null}]}]},
    {"id": "builddep#1.0.0", "deps": []},
    {"id": "devchild#1.0.0", "deps": []}
  ]}
}
JSON
    cat > "$nf/pnpm.json" <<JSON
{
  "ISC": [{"name": "wtwo", "versions": ["4.5.6"], "paths": ["$nf/pkg/wtwo"], "license": "ISC", "author": null}],
  "MIT": [{"name": "wone", "versions": ["1.2.3", "2.0.0"], "paths": ["$nf/pkg/wone1", "$nf/pkg/wone2"], "license": "MIT", "author": "Web One <one@example.com> (https://example.com)"}]
}
JSON
    jq '.MIT += [
        {name: "vite", versions: ["8.0.0"], paths: ["'"$nf"'/pkg/vite"], license: "MIT", author: "V"},
        {name: "@vitejs/plugin-vue", versions: ["6.0.0"], paths: ["'"$nf"'/pkg/plugin-vue"], license: "MIT", author: "V"},
        {name: "vitest", versions: ["5.0.0"], paths: ["'"$nf"'/pkg/vitest"], license: "MIT", author: "V"}]
    ' "$nf/pnpm.json" > "$nf/pnpm-all.json"
}

# notices [--check]: runs notices.sh like `run` does, on the fixtures, with
# $work/nf/root as the repo root. The file it writes is $notices_file.
# CARGO_STATUS and PNPM_STATUS set the fakes' exit statuses.
notices() {
    n=$((n + 1))
    : > "$work/log"
    env -i PATH="$work/bin:$jq_dir:/usr/bin:/bin" HOME="$work" \
        FAKE_LOG="$work/log" NOTICES_ROOT="$work/nf/root" \
        FAKE_CARGO_OUT="$work/nf/cargo.json" FAKE_PNPM_OUT="$work/nf/pnpm.json" \
        FAKE_PNPM_ALL_OUT="$work/nf/pnpm-all.json" \
        FAKE_CARGO_STATUS="${CARGO_STATUS:-0}" FAKE_PNPM_STATUS="${PNPM_STATUS:-0}" \
        sh "$here/notices.sh" "$@" > "$work/run_out" 2>&1
    rc=$?
}
notices_file=$work/nf/root/THIRD-PARTY-NOTICES.md
has() { grep -F -x -q -- "$1" "$notices_file"; }
mentions() { grep -F -q -- "$1" "$notices_file"; }

notices_list_every_shipped_package() {
    notices_fixtures
    notices
    [ "$rc" -eq 0 ] || return 1
    logged 'cargo|metadata|--format-version|1|--locked|--filter-platform|aarch64-apple-darwin' || return 1
    logged 'pnpm|--dir|web|licenses|list|--prod|--json' || return 1
    logged 'pnpm|--dir|web|licenses|list|--json' || return 1
    has '| alpha | 1.0.0 | MIT |' || return 1
    has '| beta | 2.0.0 | Apache-2.0 |' || return 1
    has '| plain | 0.3.0 | MIT |' || return 1
    has '| wone | 1.2.3 | MIT |' || return 1
    has '| wone | 2.0.0 | MIT |' || return 1
    has '| wtwo | 4.5.6 | ISC |' || return 1
    has 'alpha licence text' || return 1
    has 'wone first licence text' || return 1
    has 'wone second licence text' || return 1
    # Of the dev packages, only those whose code lands in the bundle.
    has '| vite | 8.0.0 | MIT |' || return 1
    has '| @vitejs/plugin-vue | 6.0.0 | MIT |' || return 1
    has 'vite licence text' || return 1
    has 'plugin-vue licence text' || return 1
    for gone in ws devdep builddep devchild vitest; do
        ! mentions "| $gone |" || { echo "$gone should not be listed"; return 1; }
        ! mentions "$gone licence text" || { echo "$gone text should not be there"; return 1; }
    done
    ! mentions readme || return 1
    ! mentions "$work" || return 1
}

notices_print_each_licence_text_once() {
    notices_fixtures
    notices
    [ "$rc" -eq 0 ] || return 1
    [ "$(grep -c -x 'shared licence text' "$notices_file")" -eq 1 ] || return 1
    # The line naming its packages comes just before the text's fence.
    users=$(grep -B 3 -x 'shared licence text' "$notices_file" | grep '^Used by')
    echo "$users" | grep -F -q '`beta` 2.0.0' || return 1
    echo "$users" | grep -F -q '`wtwo` 4.5.6' || return 1
    ! echo "$users" | grep -F -q 'alpha' || return 1
}

notices_fill_missing_text_from_template() {
    notices_fixtures
    notices
    [ "$rc" -eq 0 ] || return 1
    has 'Copyright (c) Jane Doe, Joe Bloggs' || return 1
    has 'Permission is hereby granted, free of charge, to any person obtaining a copy' || return 1
    users=$(grep -B 5 -x 'Copyright (c) Jane Doe, Joe Bloggs' "$notices_file" | grep '^Used by')
    [ "$users" = 'Used by `plain` 0.3.0.' ] || return 1
    ! mentions '<copyright holders>' || return 1
    ! mentions 'jane@example.com' || return 1
}

notices_name_authors_when_none_given() {
    PLAIN_AUTHORS='' notices_fixtures
    notices
    [ "$rc" -eq 0 ] || return 1
    has 'Copyright (c) the plain authors' || return 1
    users=$(grep -B 5 -x 'Copyright (c) the plain authors' "$notices_file" | grep '^Used by')
    [ "$users" = 'Used by `plain` 0.3.0.' ] || return 1
}

notices_fail_without_text() {
    PLAIN_LICENCE=BSD-3-Clause notices_fixtures
    notices
    [ "$rc" -ne 0 ] || return 1
    grep -q 'plain 0.3.0' "$work/run_out" || return 1
    grep -q 'BSD-3-Clause' "$work/run_out" || return 1
    [ ! -e "$notices_file" ] || return 1
}

notices_check_fails_when_stale() {
    notices_fixtures
    notices
    [ "$rc" -eq 0 ] || return 1
    notices --check
    [ "$rc" -eq 0 ] || return 1
    # A dependency moves on; the committed file is now stale.
    cp "$notices_file" "$work/old.md"
    ALPHA_VERSION=1.1.0 notices_fixtures
    cp "$work/old.md" "$notices_file"
    notices --check
    [ "$rc" -eq 1 ] || return 1
    grep -F -q -- '-| alpha | 1.0.0 | MIT |' "$work/run_out" || return 1
    grep -F -q -- '+| alpha | 1.1.0 | MIT |' "$work/run_out" || return 1
    has '| alpha | 1.0.0 | MIT |' || return 1
    # Written fresh, it passes.
    notices
    [ "$rc" -eq 0 ] || return 1
    has '| alpha | 1.1.0 | MIT |' || return 1
    notices --check
    [ "$rc" -eq 0 ] || return 1
}

notices_list_embedded_components() {
    notices_fixtures
    emb=$work/nf/root/scripts/release/embedded
    mkdir -p "$emb"
    printf 'engine|1.2.3|BSD-2-Clause|wone@2.0.0\nengine licence text\nCopyright engine\n' > "$emb/engine"
    # A second component with the same text as a package: the text is filed once.
    printf 'binding|0.9.0|ISC|wtwo@4.5.6\n\nshared licence text\nfor beta and wtwo\n' > "$emb/binding"
    notices
    [ "$rc" -eq 0 ] || return 1
    has '## Embedded Components' || return 1
    has '| Component | Version | Licence | Carried By |' || return 1
    has '| engine | 1.2.3 | BSD-2-Clause | wone 2.0.0 |' || return 1
    has '| binding | 0.9.0 | ISC | wtwo 4.5.6 |' || return 1
    # The table comes after the web packages and before the texts.
    awk '/^## Web Packages$/ { w = NR } /^## Embedded Components$/ { e = NR } /^## Licence Texts$/ { t = NR }
        END { exit !(w && e && t && w < e && e < t) }' "$notices_file" || return 1
    [ "$(grep -c -x 'engine licence text' "$notices_file")" -eq 1 ] || return 1
    users=$(grep -B 3 -x 'engine licence text' "$notices_file" | grep '^Used by')
    [ "$users" = 'Used by `engine` 1.2.3.' ] || return 1
    [ "$(grep -c -x 'shared licence text' "$notices_file")" -eq 1 ] || return 1
    users=$(grep -B 3 -x 'shared licence text' "$notices_file" | grep '^Used by')
    echo "$users" | grep -F -q '`binding` 0.9.0' || return 1
    echo "$users" | grep -F -q '`wtwo` 4.5.6' || return 1
    # A carrier that isn't in pnpm's list fails, naming the entry.
    printf 'stale|1.0.0|MIT|gone-package@1.0.0\nstale licence text\n' > "$emb/stale"
    rm -f "$notices_file"
    notices
    [ "$rc" -eq 1 ] || return 1
    grep -F -q 'stale' "$work/run_out" || return 1
    grep -F -q 'gone-package' "$work/run_out" || return 1
    [ ! -e "$notices_file" ] || return 1
    # So does a carrier at another version than pnpm's, or with no version.
    printf 'stale|1.0.0|MIT|wone@1.9.9\nstale licence text\n' > "$emb/stale"
    notices
    [ "$rc" -eq 1 ] || return 1
    grep -F -q 'wone@1.9.9' "$work/run_out" || return 1
    printf 'stale|1.0.0|MIT|wone\nstale licence text\n' > "$emb/stale"
    notices
    [ "$rc" -eq 1 ] || return 1
    grep -F -q 'stale' "$work/run_out" || return 1
    # A scoped carrier's name keeps its leading @: the name is read whole and
    # looked up, so the failure is the lookup's, not a malformed carrier.
    printf 'scoped|1.0.0|MIT|@scope/wone@1.2.3\nstale licence text\n' > "$emb/stale"
    notices
    [ "$rc" -eq 1 ] || return 1
    grep -F -q "names carrier @scope/wone@1.2.3, which is not in pnpm's production list at that version" "$work/run_out" || return 1
    # An entry with no text, or a bad first line, fails too.
    printf 'stale|1.0.0|MIT|wone@1.2.3\n' > "$emb/stale"
    notices
    [ "$rc" -eq 1 ] || return 1
    grep -F -q 'stale' "$work/run_out" || return 1
    printf 'stale|1.0.0|MIT\nstale licence text\n' > "$emb/stale"
    notices
    [ "$rc" -eq 1 ] || return 1
    grep -F -q 'stale' "$work/run_out" || return 1
}

# --- the workflow's paths filter -------------------------------------------

# Whether the push trigger's `paths` list, applied in order (a later
# pattern wins; a `!` pattern excludes), lets `file` through.
builds() {
    awk -v file="$1" '
        function rx(glob,   r) {
            r = glob
            gsub(/[.+?(){}|^$\\]/, "\\\\&", r)
            gsub(/\*\*\//, "\001", r)
            gsub(/\*\*/, "\002", r)
            gsub(/\*/, "[^/]*", r)
            gsub(/\001/, "(.*/)?", r)
            gsub(/\002/, ".*", r)
            return "^" r "$"
        }
        /^    paths:/ { inpaths = 1; next }
        inpaths && /^      - / {
            p = $0
            sub(/^      - /, "", p)
            gsub(/'"'"'/, "", p)
            neg = (substr(p, 1, 1) == "!")
            if (neg) p = substr(p, 2)
            if (file ~ rx(p)) matched = !neg
            next
        }
        inpaths { inpaths = 0 }
        END { exit(matched ? 0 : 1) }
    ' "$root/.github/workflows/release.yml"
}

workflow_skips_docs_only_push() {
    for f in docs/x.md openspec/y.md README.md docs/specs/a/b.png; do
        ! builds "$f" || { echo "$f should not build"; return 1; }
    done
    for f in plugin/skills/agent-office/SKILL.md codex/skill-parts.md \
        crates/agent-office/src/lib.rs \
        macos/notifier/build.sh .github/workflows/release.yml THIRD-PARTY-NOTICES.md; do
        builds "$f" || { echo "$f should build"; return 1; }
    done
}

# stopped <what>: notices.sh failed and left the committed file alone.
stopped() {
    [ "$rc" -ne 0 ] || { echo "$1: exited 0"; return 1; }
    [ "$(cat "$notices_file")" = old ] || { echo "$1: file changed"; return 1; }
}

notices_stop_when_a_tool_fails() {
    notices_fixtures
    echo old > "$notices_file"
    CARGO_STATUS=1 notices
    stopped 'cargo exits 1' || return 1
    PNPM_STATUS=1 notices
    stopped 'pnpm exits 1' || return 1
    for bad in 'not json' '{}'; do
        notices_fixtures
        echo old > "$notices_file"
        echo "$bad" > "$work/nf/cargo.json"
        notices
        stopped "cargo prints $bad" || return 1
        notices_fixtures
        echo old > "$notices_file"
        echo "$bad" > "$work/nf/pnpm.json"
        notices
        stopped "pnpm prints $bad" || return 1
    done
    # A web package with no folder.
    notices_fixtures
    echo old > "$notices_file"
    echo '{"MIT": [{"name": "nopath", "versions": ["1.0.0"], "license": "MIT", "author": "N"}]}' \
        > "$work/nf/pnpm.json"
    notices
    stopped 'pnpm gives no path' || return 1
    # A bundled dev package missing from pnpm's full list.
    for gone in vite @vitejs/plugin-vue; do
        notices_fixtures
        echo old > "$notices_file"
        jq --arg n "$gone" '.MIT |= map(select(.name != $n))' "$work/nf/pnpm-all.json" \
            > "$work/nf/pnpm-all.tmp" && mv "$work/nf/pnpm-all.tmp" "$work/nf/pnpm-all.json"
        notices
        stopped "the full list has no $gone" || return 1
    done
}

# --- the workflow's notices check and packing ------------------------------

# step_of <name>: prints the workflow step with that exact name, up to the
# next step.
step_of() {
    awk -v name="      - name: $1" '
        $0 == name { on = 1; print; next }
        on && /^      - name: / { exit }
        on { print }
    ' "$root/.github/workflows/release.yml"
}

# line_of <text>: the line number where the workflow first has <text>.
line_of() { grep -n -F -m 1 -- "$1" "$root/.github/workflows/release.yml" | cut -d: -f1; }

workflow_packs_licence_and_notices() {
    check=$(step_of 'Check the third-party notices (notices_are_current)')
    [ -n "$check" ] || { echo "no notices check step"; return 1; }
    echo "$check" | grep -F -x -q '        id: notices_are_current' || return 1
    echo "$check" | grep -F -x -q "        if: steps.guard.outputs.publish == 'true'" || return 1
    echo "$check" | grep -F -x -q '        run: sh scripts/release/notices.sh --check' || return 1
    # After the web install, before the build.
    at=$(line_of '      - name: Check the third-party notices (notices_are_current)')
    [ "$(line_of 'pnpm --dir web install --frozen-lockfile')" -lt "$at" ] || return 1
    [ "$at" -lt "$(line_of '      - name: Build the binary')" ] || return 1

    pack=$(step_of 'Pack the release')
    for f in LICENSE THIRD-PARTY-NOTICES.md; do
        echo "$pack" | grep -F -x -q "          cp $f \"\$stage/\$name/$f\"" ||
            { echo "no copy of $f"; return 1; }
        echo "$pack" | grep -F -x -q "          cmp $f \"\$check/\$name/$f\"" ||
            { echo "no comparison of $f"; return 1; }
    done
    echo "$pack" | grep -F -q '(release_carries_licence_and_notices)' || return 1
    # The comparison is of the unpacked copy, so it comes after unpacking.
    unpack=$(echo "$pack" | grep -n -F 'tar -xzf' | cut -d: -f1)
    compare=$(echo "$pack" | grep -n -F 'cmp LICENSE' | cut -d: -f1)
    [ -n "$unpack" ] && [ "$unpack" -lt "$compare" ] || return 1
}

# A push to main publishes a prerelease without the test job, so the job that
# publishes checks the plugin that must never change, and the skill, itself.
workflow_checks_codex_plugins() {
    check=$(step_of "Check Codex's plugins and skill")
    [ -n "$check" ] || { echo "no check of Codex's plugins"; return 1; }
    echo "$check" | grep -F -x -q "        if: steps.guard.outputs.publish == 'true'" || return 1
    echo "$check" | grep -F -x -q '        run: cargo test --locked --test codex_plugin' || return 1
    ! echo "$check" | grep -q 'continue-on-error' || return 1
    at=$(line_of "      - name: Check Codex's plugins and skill")
    [ "$at" -lt "$(line_of '      - name: Build the binary')" ] || return 1
}

# job_of <name>: prints the workflow job with that name, up to the next job.
job_of() {
    awk -v name="  $1:" '
        $0 == name { on = 1; print; next }
        on && /^  [a-z]/ { exit }
        on { print }
    ' "$root/.github/workflows/release.yml"
}

workflow_feed_job_alone_holds_signing_secret() {
    wf=$root/.github/workflows/release.yml
    grep -F -x -q '  AGENT_OFFICE_REPO: jedibatman/agent-office' "$wf" || return 1
    job_of release | grep -F -x -q '    environment: release' || return 1
    job_of release | grep -F -x -q '      released: ${{ steps.guard.outputs.released }}' || return 1
    job=$(job_of feed)
    [ -n "$job" ] || { echo "no feed job"; return 1; }
    for line in '    needs: release' \
        "    if: \${{ !cancelled() && needs.release.result == 'success' && needs.release.outputs.released == 'true' }}" \
        '    runs-on: ubuntu-24.04' \
        '    environment: release' \
        '      group: update-feed' \
        '      cancel-in-progress: false'; do
        echo "$job" | grep -F -x -q -- "$line" || { echo "feed job lacks: $line"; return 1; }
    done
    # The secrets appear in the feed step only.
    [ "$(grep -c 'secrets\.UPDATE_SIGNING_KEY' "$wf")" -eq 2 ] || return 1
    [ "$(step_of 'Sign and publish the update feed' | grep -c 'secrets\.UPDATE_SIGNING_KEY')" -eq 2 ] ||
        return 1
    step_of 'Sign and publish the update feed' |
        grep -F -x -q '        run: PATH="$RUNNER_TEMP/minisign/bin:$PATH" sh scripts/release/feed.sh' ||
        return 1
    # No build in the feed job, and the key file goes whatever happened.
    ! echo "$job" | grep -q -E 'cargo|pnpm|rust-cache' || return 1
    step_of 'Remove the update signing key' | grep -F -x -q '        if: always()' || return 1
    step_of 'Remove the update signing key' |
        grep -F -q 'rm -f "$RUNNER_TEMP/agent-office-update.key"' || return 1
}

# The feed job's minisign is a pinned release, checked against a pinned
# SHA-256 before it is unpacked or run, in a step that holds no secret.
workflow_feed_job_pins_minisign() {
    wf=$root/.github/workflows/release.yml
    ! grep -q 'brew install' "$wf" || { echo "minisign from Homebrew"; return 1; }
    step=$(step_of 'Install minisign')
    [ -n "$step" ] || { echo "no Install minisign step"; return 1; }
    echo "$step" | grep -q -E "^          MINISIGN_VERSION: '[0-9]+\.[0-9]+\.[0-9]+'\$" ||
        { echo "no pinned version"; return 1; }
    echo "$step" | grep -q -E '^          MINISIGN_SHA256: [0-9a-f]{64}$' ||
        { echo "no pinned checksum"; return 1; }
    ! echo "$step" | grep -q 'secrets\.' || { echo "a secret in the install step"; return 1; }
    echo "$step" | grep -F -q 'https://github.com/jedisct1/minisign/releases/download/$MINISIGN_VERSION/' ||
        return 1
    echo "$step" | grep -F -q -- "--proto '=https' --proto-redir '=https'" || return 1
    # The build for the job's runner, which is x86-64 Linux.
    for part in '/minisign-$MINISIGN_VERSION-linux.tar.gz"' ' minisign-linux/x86_64/minisign'; do
        [ "$(echo "$step" | grep -F -c -- "$part")" -ge 1 ] || { echo "install step lacks: $part"; return 1; }
    done
    ! echo "$step" | grep -q -E 'macos|aarch64' || { echo "a build for another runner"; return 1; }
    # Download, then the checksum (failing closed), then unpack, then run.
    at() { echo "$step" | grep -n -F -m 1 -- "$1" | cut -d: -f1; }
    fetch=$(at 'curl ')
    sum=$(at 'got=$(shasum -a 256 "$archive"')
    cmp=$(at 'if [ "$got" != "$MINISIGN_SHA256" ]; then')
    fail=$(at 'exit 1')
    unpack=$(at 'tar -xzf "$archive"')
    use=$(at '"$dir/bin/minisign"')
    for n in "$fetch" "$sum" "$cmp" "$fail" "$unpack" "$use"; do
        [ -n "$n" ] || { echo "install step lacks a part"; return 1; }
    done
    [ "$fetch" -lt "$sum" ] && [ "$sum" -lt "$cmp" ] && [ "$cmp" -lt "$fail" ] &&
        [ "$fail" -lt "$unpack" ] && [ "$unpack" -lt "$use" ] ||
        { echo "the checksum isn't checked before minisign is unpacked and run"; return 1; }
    # Installed before the step that signs, in the feed job.
    [ "$(line_of '      - name: Install minisign')" -lt \
        "$(line_of '      - name: Sign and publish the update feed')" ] || return 1
    [ "$(line_of '      - name: Install minisign')" -gt "$(line_of '  feed:')" ] || return 1
}

# --- the tag's version and the tests before a stable release --------------

# GitVersion names a commit after the branch it is on, and a tag's checkout
# is on none once main has moved past it.
workflow_tag_run_versions_the_tagged_commit() {
    step=$(step_of 'Put the tagged commit on main')
    [ -n "$step" ] || { echo "no step puts the tagged commit on main"; return 1; }
    echo "$step" | grep -F -x -q "        if: github.ref_type == 'tag'" || return 1
    echo "$step" | grep -F -x -q '        run: git checkout -B main' || return 1
    at=$(line_of '      - name: Put the tagged commit on main')
    [ "$(line_of '      - name: Check out the repository')" -lt "$at" ] || return 1
    [ "$at" -lt "$(line_of '      - name: Work out the version')" ] || return 1
}

# A tag builds only once the tests passed; a push to main skips them. Both
# conditions name a status function, since GitHub's implied success() would
# skip `release`, and `feed` after it, whenever `test` is skipped.
workflow_tests_gate_only_a_tag() {
    job=$(job_of test)
    echo "$job" | grep -F -x -q "    if: github.ref_type == 'tag'" || { echo "test job's if"; return 1; }
    echo "$job" | grep -F -x -q '    uses: ./.github/workflows/test.yml' || return 1
    job=$(job_of release)
    echo "$job" | grep -F -x -q '    needs: test' || { echo "release doesn't need test"; return 1; }
    echo "$job" | grep -F -x -q "    if: \${{ !cancelled() && (needs.test.result == 'success' || (github.ref_type == 'branch' && needs.test.result == 'skipped')) }}" ||
        { echo "release job's if"; return 1; }
}

test_wf=$root/.github/workflows/test.yml

# suites: prints every command in the Tests table of docs/development.md, as
# the workflows run it (cargo test and clippy add a flag), but the notices
# check, which the release job runs.
suites() {
    awk '/^## Tests/ { on = 1; next } on && /^## / { exit } on && /^\| `/' "$root/docs/development.md" |
        sed -e 's/^| `\([^`]*\)`.*/\1/' \
            -e 's/^cargo test$/cargo test --locked/' \
            -e 's/^cargo clippy --all-targets -- /cargo clippy --all-targets --locked -- /' |
        grep -v 'notices.sh'
}

# runs_each <workflow file> <file of commands>: the workflow runs each one.
# Whole lines, so a suite can't be commented out or have its failure hidden
# (`|| true`).
runs_each() {
    while IFS= read -r suite; do
        grep -F -x -q -- "        run: $suite" "$1" || { echo "${1##*/} doesn't run: $suite"; return 1; }
        # It runs even after an earlier check failed.
        grep -F -x -B1 -- "        run: $suite" "$1" | grep -F -x -q '        if: ${{ !cancelled() }}' ||
            { echo "a failure before it skips: $suite"; return 1; }
    done < "$2"
}

# holds_no_secret <workflow file>: it names no secret or environment, can
# only read the repo, and its actions are the ones release.yml uses, at the
# same commits.
holds_no_secret() {
    ! grep -q -E 'secrets|environment:|github\.token|: write' "$1" || return 1
    [ "$(grep -c 'permissions:' "$1")" -eq 1 ] || return 1
    grep -A1 -x 'permissions:' "$1" | grep -x -q '  contents: read' || return 1
    grep -o 'uses: .*' "$1" | sort -u > "$work/uses"
    [ -s "$work/uses" ] || return 1
    while IFS= read -r use; do
        grep -F -q -- "$use" "$root/.github/workflows/release.yml" ||
            { echo "not pinned as in release.yml: $use"; return 1; }
    done < "$work/uses"
}

workflow_tests_run_every_suite() {
    [ -f "$test_wf" ] || { echo "no test.yml"; return 1; }
    grep -x -q '  workflow_call:' "$test_wf" || return 1
    grep -x -q '  workflow_dispatch:' "$test_wf" || return 1
    suites > "$work/suites"
    [ "$(wc -l < "$work/suites")" -ge 11 ] || { echo "can't read the Tests table"; return 1; }
    runs_each "$test_wf" "$work/suites" || return 1
    # One Mac for all of it: GitHub often finds none for one of several.
    [ "$(grep -c 'runs-on:' "$test_wf")" -eq 1 ] || { echo "more than one job"; return 1; }
    ! grep -q 'matrix' "$test_wf" || { echo "the job is split"; return 1; }
    # No other condition can skip a job or step, and none may fail quietly.
    ! grep -F -x -v '        if: ${{ !cancelled() }}' "$test_wf" | grep -q -E 'continue-on-error|^ +(- )?if:' ||
        { echo "a job or step can be skipped"; return 1; }
}

# --- the pull request check ------------------------------------------------

pr_wf=$root/.github/workflows/pr.yml

# linux_suites: the suites that run on Linux, which are all but the Mac app's.
linux_suites() { suites | grep -v '^swift test'; }

workflow_pr_runs_every_linux_suite() {
    [ -f "$pr_wf" ] || { echo "no pr.yml"; return 1; }
    linux_suites > "$work/suites"
    [ "$(wc -l < "$work/suites")" -ge 10 ] || { echo "can't read the Tests table"; return 1; }
    runs_each "$pr_wf" "$work/suites" || return 1
    grep -F -x -q '  forbidOnly: !!process.env.CI,' "$root/web/playwright.config.ts" ||
        { echo "a stray test.only would pass alone"; return 1; }
}

# pr_settings: everything in pr.yml above its steps, but the comments.
pr_settings() {
    cat <<'EOF'
name: Pull Request
on:
  pull_request:
  workflow_dispatch:
concurrency:
  group: pull-request-${{ github.ref }}
  cancel-in-progress: true
permissions:
  contents: read
env:
  DO_NOT_TRACK: '1'
  AO_LOAD_LIMIT_MS: '500'
jobs:
  linux:
    name: Linux suites
    runs-on: ubuntu-24.04
    timeout-minutes: 60
    steps:
EOF
}

# pr_step_lines: every line that a step in pr.yml may hold below its name:
# the one condition, three actions as release.yml pins them, the suites, and
# the setup here.
pr_step_lines() {
    cat <<'EOF'
        if: ${{ !cancelled() }}
        with:
          persist-credentials: false
          package_json_file: web/package.json
          node-version: '24'
        run: rustup show active-toolchain || rustup toolchain install
        run: pnpm --dir web install --frozen-lockfile
        run: pnpm --dir web build
        run: cargo build --locked
        run: sudo apt-get update && sudo apt-get install -y libarchive-tools
        run: pnpm --dir web exec playwright install --with-deps chromium
        run: sudo apt-get install -y fontconfig fonts-roboto-unhinted
        run: mkdir -p ~/.config/fontconfig && cp web/e2e/fonts.conf ~/.config/fontconfig/ && fc-match sans-serif | grep -F Roboto
EOF
    grep -E '^        uses: (actions/checkout|actions/setup-node|pnpm/action-setup)@' "$root/.github/workflows/release.yml"
    linux_suites | sed 's/^/        run: /'
}

# pr_shape <file>: fails, naming the line, when the file holds anything but
# pr_settings and steps made of pr_step_lines. It lists what may be there,
# not what may not, so a setting nobody thought of is refused too.
pr_shape() {
    # A lone carriage return, among others, starts a new line in YAML but not here.
    ! LC_ALL=C grep -n '[^ -~]' "$1" || { echo "not plain ASCII"; return 1; }
    grep -v -E '^ *(#|$)' "$1" > "$work/pr_lines"
    pr_settings > "$work/pr_settings"
    awk '{ print } $0 == "    steps:" { exit }' "$work/pr_lines" | diff "$work/pr_settings" - ||
        { echo "the settings above the steps differ"; return 1; }
    pr_step_lines > "$work/pr_step_lines"
    awk '
        function refuse(why) { print why; bad = 1; exit 1 }
        # A step has one run or uses, `with` only beside uses, and after the first with the
        # condition, all have it. A checkout leaves no token behind.
        function step_ends() {
            if (name == "") return
            if (("run" in keys) + ("uses" in keys) != 1) refuse("not one run or uses:" name)
            if ("with" in keys && !("uses" in keys)) refuse("with but no uses:" name)
            if ("uses" in keys && keys["uses"] ~ /^actions\/checkout@/ && !("persist-credentials" in keys))
                refuse("without persist-credentials: false:" name)
            if ("if" in keys) always = 1
            else if (always) refuse("a failure before it skips:" name)
        }
        FILENAME == ARGV[1] { allowed[$0] = 1; next }
        !steps { steps = ($0 == "    steps:"); next }
        # A quote or a colon in a name could swallow the lines below it.
        /^      - name: [A-Za-z][A-Za-z0-9 \047]*$/ {
            step_ends()
            name = substr($0, 14)
            split("", keys)
            within = 0
            next
        }
        name == "" || !($0 in allowed) { refuse("not allowed: " $0) }
        {
            key = $1
            sub(/:$/, "", key)
            if (key in keys) refuse("twice in one step: " $0)
            # Deeper lines belong to `with`; under a `run` they would be more of its command.
            if ($0 ~ /^          / && !within) refuse("not under with: " $0)
            if ($0 !~ /^          /) within = (key == "with")
            keys[key] = $2
        }
        END { if (!bad) step_ends() }
    ' "$work/pr_step_lines" "$work/pr_lines"
}

# weaker <lines> <new lines> <words>: pr_shape refuses pr.yml with the first
# such whole lines replaced, and its output has the words.
weaker() {
    OLD=$1 NEW=$2 awk '
        { all = all "\n" $0 }
        END {
            all = all "\n"
            old = "\n" ENVIRON["OLD"] "\n"
            at = index(all, old)
            if (at) all = substr(all, 1, at) ENVIRON["NEW"] substr(all, at + length(old) - 1)
            printf "%s", substr(all, 2)
        }
    ' "$pr_wf" > "$work/weaker.yml"
    ! cmp -s "$pr_wf" "$work/weaker.yml" || { echo "the copy doesn't differ: $3"; return 1; }
    ! pr_shape "$work/weaker.yml" > "$work/shape_out" 2>&1 || { echo "let through: $3"; return 1; }
    grep -F -q -- "$3" "$work/shape_out" ||
        { echo "refused for another reason than: $3"; cat "$work/shape_out"; return 1; }
}

workflow_pr_guard_refuses_a_weaker_check() {
    [ -f "$pr_wf" ] || { echo "no pr.yml"; return 1; }
    pr_shape "$pr_wf" || return 1
    always='        if: ${{ !cancelled() }}'
    e2e='        run: pnpm --dir web e2e'

    # Some pull requests don't start it, or it can do more than read.
    weaker '  pull_request:' '' '< ''  pull_request:' || return 1
    weaker 'permissions:
  contents: read' '' '< permissions:' || return 1
    weaker '  pull_request:' '  pull_request:
    paths-ignore: ["docs/**"]' 'paths-ignore' || return 1
    weaker '  pull_request:' '  pull_request:
    branches: [main]' 'branches' || return 1
    weaker '  pull_request:' '  pull_request:
    types: [opened]' 'types' || return 1
    weaker '  pull_request:' '  pull_request_target:' 'pull_request_target' || return 1

    # Another job than the one check, or none at all.
    weaker '    name: Linux suites' '    name: Suites' 'name: Suites' || return 1
    weaker "$e2e" "$e2e
  more:
    runs-on: ubuntu-24.04" 'more:' || return 1
    weaker '    runs-on: ubuntu-24.04' '    runs-on: ubuntu-latest' 'ubuntu-latest' || return 1
    weaker '    steps:' '    strategy:
      matrix:
        part: []
    steps:' 'matrix' || return 1
    weaker '    steps:' "    if: github.actor != 'someone'
    steps:" 'github.actor' || return 1

    # A step is skipped or fails quietly.
    weaker 'jobs:' 'defaults:
  run:
    shell: sh -c "sh {0} || true"
jobs:' 'defaults' || return 1
    weaker "$e2e" '        shell: sh -c "sh {0} || true"
'"$e2e" 'shell' || return 1
    weaker "$always
$e2e" "        if: false
$e2e" 'if: false' || return 1
    weaker "$always
$e2e" "$e2e" 'a failure before it skips' || return 1
    weaker '    steps:' '    continue-on-error: true
    steps:' 'continue-on-error' || return 1
    weaker "$e2e" "        continue-on-error: true
$e2e" 'continue-on-error' || return 1
    weaker "$e2e" "$e2e || true" 'e2e || true' || return 1
    # The same `|| true`, on the next line of the same command.
    weaker "$e2e" "$e2e
          || true" '|| true' || return 1
    # An open quote makes the step below it part of a name.
    weaker '      - name: Test in the browser' '      - name: "Test in the browser' '"Test' || return 1
    weaker "$e2e" "        # A note.$(printf '\r')        continue-on-error: true
$e2e" 'ASCII' || return 1

    # The checks for a stray `only` need CI, which GitHub sets.
    weaker 'env:' "env:
  CI: ''" 'CI:' || return 1
    weaker "$always
$e2e" "$always
        run: echo CI= >> \"\$GITHUB_ENV\"
      - name: Test in the browser again
$always
$e2e" 'GITHUB_ENV' || return 1
    # It tests something else than the pull request.
    weaker '          persist-credentials: false' '          persist-credentials: false
          ref: main' 'ref: main' || return 1

    # An action release.yml uses and this doesn't need: a pull request's cache helps no other.
    cache=$(grep -m 1 '^        uses: Swatinem/rust-cache@' "$root/.github/workflows/release.yml")
    [ -n "$cache" ] || { echo "no rust-cache in release.yml"; return 1; }
    weaker '      - name: Check the release scripts' "      - name: Cache Rust builds
$cache
      - name: Check the release scripts" 'Swatinem/rust-cache' || return 1
    # Settings on a step that takes none.
    weaker "$e2e" "$e2e
        with:
          node-version: '24'" 'with but no uses' || return 1
    # A setting straight under a step's name, which only the step before may hold.
    weaker '      - name: Install the web packages' "      - name: Install the web packages
          node-version: '24'" 'not under with' || return 1
    # The token stays in the checkout while the pull request's code runs.
    weaker '        with:
          persist-credentials: false' '' 'without persist-credentials: false' || return 1
}

workflow_pr_holds_no_secret() {
    [ -f "$pr_wf" ] || { echo "no pr.yml"; return 1; }
    holds_no_secret "$pr_wf"
}

# A floating `stable` gave GitHub a newer rustfmt and clippy than the ones
# the code was checked with.
rust_version_is_pinned() {
    grep -E -x -q 'channel = "[0-9]+\.[0-9]+\.[0-9]+"' "$root/rust-toolchain.toml"
}

workflow_tests_hold_no_secret() {
    [ -f "$test_wf" ] || { echo "no test.yml"; return 1; }
    holds_no_secret "$test_wf" || return 1
    ! job_of test | grep -q 'secrets'
}

for t in \
    workflow_fails_on_tag_version_mismatch \
    workflow_skips_rerun_of_existing_release \
    workflow_fails_on_repeated_version \
    workflow_main_push_of_stable_version_defers_to_tag \
    workflow_main_push_of_stable_version_without_tag_fails \
    workflow_fails_on_leftover_draft \
    workflow_tag_must_be_on_main \
    workflow_fails_on_unreleased_tag_elsewhere \
    guard_lets_a_new_version_through \
    guard_reports_released_on_rerun \
    guard_refuses_a_stable_tag_behind_its_prerelease \
    workflow_runs_by_hand_only_from_main \
    workflow_keeps_newest_twenty_prereleases \
    prune_never_deletes_update_feed \
    feed_writes_prerelease_manifest \
    feed_stable_tag_moves_prerelease_forward \
    feed_stable_tag_keeps_newer_prerelease \
    feed_rebuild_skips_unchanged_manifests \
    feed_uploads_only_after_verify \
    feed_refuses_legacy_signature \
    feed_refuses_empty_tarball \
    feed_verifies_against_any_listed_key \
    feed_refuses_other_repo \
    feed_versions_compare_as_semver \
    workflow_feed_job_alone_holds_signing_secret \
    workflow_feed_job_pins_minisign \
    workflow_main_push_publishes_prerelease \
    workflow_tag_publishes_stable \
    workflow_stable_release_uses_written_notes \
    workflow_tag_run_versions_the_tagged_commit \
    workflow_tests_gate_only_a_tag \
    workflow_tests_run_every_suite \
    workflow_pr_runs_every_linux_suite \
    workflow_pr_guard_refuses_a_weaker_check \
    workflow_pr_holds_no_secret \
    rust_version_is_pinned \
    workflow_tests_hold_no_secret \
    workflow_skips_docs_only_push \
    workflow_checks_codex_plugins \
    notices_list_every_shipped_package \
    notices_print_each_licence_text_once \
    notices_fill_missing_text_from_template \
    notices_name_authors_when_none_given \
    notices_fail_without_text \
    notices_check_fails_when_stale \
    notices_stop_when_a_tool_fails \
    notices_list_embedded_components \
    workflow_packs_licence_and_notices; do
    ( "$t" > "$work/out" 2>&1 )
    status=$?
    report "$t" "$status"
done

if [ "$failed" -ne 0 ]; then
    echo "$failed failed"
    exit 1
fi
echo "all passed"
