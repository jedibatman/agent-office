#!/bin/sh
# Decides whether this run publishes a release. Inputs (environment):
#   VERSION            the version GitVersion worked out for this commit
#   GITHUB_REF_TYPE    "branch" or "tag"
#   GITHUB_REF_NAME    the branch or tag name
#   GITHUB_SHA         the commit being built
#   GITHUB_REPOSITORY  owner/name
#   GITHUB_OUTPUT      (optional) where `publish=true|false` and
#                      `released=true|false` are written
#   GH_TOKEN           for `gh`
# Exits 1 (publishing nothing) when: a branch run (a push or a run started
# by hand) is on a branch other than main; a tag run (pushed or by hand) is
# for a prerelease version; a tag's version differs from VERSION; a
# tag's commit is not on origin/main; a main push's version is stable but the
# commit carries no tag for it (a config drift, not a push to defer); a
# prerelease that sorts below a stable tag comes from a commit the tag doesn't
# contain; a draft
# release v$VERSION is left over from a failed run; or v$VERSION (a release or
# a bare tag) belongs to another commit. Exits 0 with publish=false when
# there is nothing to do: a main push whose version is stable and tagged (the
# tag's own run publishes it), or a re-run of a release that is already out.
# `released=true` means v$VERSION is out from this commit once the run
# succeeds (it publishes now or already has), so the feed job runs; a re-run
# therefore repairs the feed.
# Needs the full history and the tags, so git can answer from local refs.
set -eu

: "${VERSION:?VERSION is not set}"
: "${GITHUB_REF_TYPE:?GITHUB_REF_TYPE is not set}"
: "${GITHUB_REF_NAME:?GITHUB_REF_NAME is not set}"
: "${GITHUB_SHA:?GITHUB_SHA is not set}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"

# decide <publish> <released> <reason>
decide() {
    echo "publish=$1 released=$2: $3"
    if [ -n "${GITHUB_OUTPUT:-}" ]; then
        printf 'publish=%s\nreleased=%s\n' "$1" "$2" >> "$GITHUB_OUTPUT"
    fi
}

if [ "$GITHUB_REF_TYPE" = tag ]; then
    case "$VERSION" in
        *-*)
            echo "the tag $GITHUB_REF_NAME is for $VERSION, a prerelease; only a vX.Y.Z tag publishes" >&2
            exit 1
            ;;
    esac
    if [ "${GITHUB_REF_NAME#v}" != "$VERSION" ]; then
        echo "the tag $GITHUB_REF_NAME does not match the version $VERSION GitVersion worked out for this commit" >&2
        exit 1
    fi
    if ! git merge-base --is-ancestor "$GITHUB_SHA" origin/main; then
        echo "the tag $GITHUB_REF_NAME is on $GITHUB_SHA, which is not on main" >&2
        exit 1
    fi
else
    if [ "$GITHUB_REF_NAME" != main ]; then
        echo "a release runs only from main, not $GITHUB_REF_NAME" >&2
        exit 1
    fi
    case "$VERSION" in
        *-pre.*) ;;
        *)
            if git tag --points-at "$GITHUB_SHA" | grep -x -q -F "v$VERSION"; then
                decide false false "$VERSION is a stable version; the run for its tag publishes it"
                exit 0
            fi
            echo "the version is $VERSION, which is not a prerelease, but $GITHUB_SHA has no tag v$VERSION; check GitVersion.yml" >&2
            exit 1
            ;;
    esac
fi

# A draft is invisible to `gh release view` by tag, so look in the list. One
# left by a failed upload would make a re-run end green with nothing public.
# Captured first, so a failing `gh` stops the run instead of reading as "no draft".
releases=$(gh release list --repo "$GITHUB_REPOSITORY" --limit 1000 --json tagName,isDraft)
if printf '%s' "$releases" |
    jq -e --arg tag "v$VERSION" 'any(.[]; .tagName == $tag and .isDraft)' > /dev/null; then
    echo "a draft v$VERSION exists; delete it, then re-run" >&2
    exit 1
fi

if gh release view "v$VERSION" --repo "$GITHUB_REPOSITORY" > /dev/null 2>&1; then
    tagged=$(git rev-list -n1 "v$VERSION" 2> /dev/null || true)
    if [ -z "$tagged" ]; then
        echo "a release v$VERSION already exists but its tag can't be found here" >&2
        exit 1
    fi
    if [ "$tagged" = "$GITHUB_SHA" ]; then
        decide false true "v$VERSION is already published from this commit"
        exit 0
    fi
    echo "a release v$VERSION already exists on commit $tagged, not $GITHUB_SHA" >&2
    exit 1
fi

tagged=$(git rev-list -n1 "v$VERSION" 2> /dev/null || true)
if [ -n "$tagged" ] && [ "$tagged" != "$GITHUB_SHA" ]; then
    echo "the tag v$VERSION already points at $tagged, not $GITHUB_SHA, though it has no release" >&2
    exit 1
fi

# A stable version sorts above every prerelease of its own or a lower number.
# If one of those came from a commit this one doesn't contain, the Macs that
# run it would "update" to older code.
if [ "$GITHUB_REF_TYPE" = tag ]; then
    # Its own line, so a git failure stops the run.
    unmerged=$(git tag --list 'v*-pre.*' --no-merged "$GITHUB_SHA")
    newer=
    for tag in $unmerged; do
        base=${tag#v}
        base=${base%%-*}
        if [ "$(printf '%s\n' "$base" "$VERSION" | sort -V | tail -n 1)" = "$VERSION" ]; then
            newer="$newer $tag"
        fi
    done
    if [ -n "$newer" ]; then
        echo "prereleases below $VERSION are out from commits $GITHUB_REF_NAME doesn't contain:$newer" >&2
        exit 1
    fi
fi

decide true true "v$VERSION is new"
