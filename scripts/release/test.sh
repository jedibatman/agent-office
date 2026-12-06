#!/bin/sh
# Tests for the release scripts (guard.sh, publish.sh, prune.sh) and for the
# workflow's `paths` filter. A fake `gh` and a fake `git` on PATH record
# their arguments (one `gh|arg|arg` line per call) and serve fixtures; no
# network, no real repository. Run from anywhere: `sh scripts/release/test.sh`.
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
case "$1 $2" in
    "release view") [ "${FAKE_EXISTS:-no}" = yes ] ;;
    "release list") cat "$FAKE_RELEASES" ;;
    *) : ;;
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
    tag) printf '%s\n' ${FAKE_TAGS_AT:-} ;;
    *) : ;;
esac
FAKE
chmod +x "$work/bin/gh" "$work/bin/git"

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
    run guard.sh GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.2.0 VERSION=0.2.0
    [ "$rc" -eq 0 ] || return 1
    output_is publish=true || return 1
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
    for f in plugin/skills/agent-office/SKILL.md crates/agent-office/src/lib.rs \
        macos/notifier/build.sh .github/workflows/release.yml; do
        builds "$f" || { echo "$f should build"; return 1; }
    done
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
    workflow_keeps_newest_twenty_prereleases \
    workflow_main_push_publishes_prerelease \
    workflow_tag_publishes_stable \
    workflow_skips_docs_only_push; do
    ( "$t" > "$work/out" 2>&1 )
    status=$?
    report "$t" "$status"
done

if [ "$failed" -ne 0 ]; then
    echo "$failed failed"
    exit 1
fi
echo "all passed"
