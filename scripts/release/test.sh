#!/bin/sh
# Tests for the release scripts (guard.sh, publish.sh, prune.sh, notices.sh)
# and for the workflow's `paths` filter, notices check and packing. A fake
# `gh`, `git`, `cargo` and `pnpm` on PATH record their arguments (one
# `gh|arg|arg` line per call) and serve fixtures; no network, no real
# repository. Run from anywhere: `sh scripts/release/test.sh`.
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
chmod +x "$work/bin/gh" "$work/bin/git" "$work/bin/cargo" "$work/bin/pnpm"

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
    workflow_runs_by_hand_only_from_main \
    workflow_keeps_newest_twenty_prereleases \
    workflow_main_push_publishes_prerelease \
    workflow_tag_publishes_stable \
    workflow_skips_docs_only_push \
    notices_list_every_shipped_package \
    notices_print_each_licence_text_once \
    notices_fill_missing_text_from_template \
    notices_name_authors_when_none_given \
    notices_fail_without_text \
    notices_check_fails_when_stale \
    notices_stop_when_a_tool_fails \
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
