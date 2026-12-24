#!/bin/sh
# Creates the GitHub release v$VERSION with the tarball and its checksum.
# Inputs (environment):
#   VERSION            the version being released
#   GITHUB_REF_TYPE    "branch" (a prerelease of GITHUB_SHA) or "tag" (a
#                      stable release of the existing tag)
#   GITHUB_SHA         the commit a prerelease's new tag is made on
#   GITHUB_REPOSITORY  owner/name
#   TARBALL            path of the .tar.gz; TARBALL.sha256 must sit beside it
#   NOTES_DIR          (optional, for tests) the folder of written notes;
#                      default docs/releases
#   GH_TOKEN           for `gh`
# A stable release's notes are docs/releases/$VERSION.md. With none written,
# they are GitHub's generated list: the tag can't be moved to add a file, and
# notes can be edited on GitHub afterwards.
set -eu

: "${VERSION:?VERSION is not set}"
: "${GITHUB_REF_TYPE:?GITHUB_REF_TYPE is not set}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
: "${TARBALL:?TARBALL is not set}"

for file in "$TARBALL" "$TARBALL.sha256"; do
    if [ ! -f "$file" ]; then
        echo "missing release asset: $file" >&2
        exit 1
    fi
done

if [ "$GITHUB_REF_TYPE" = tag ]; then
    here=$(cd "$(dirname "$0")" && pwd)
    notes=${NOTES_DIR:-$here/../../docs/releases}/$VERSION.md
    if [ -f "$notes" ] && grep -q '[^[:space:]]' "$notes"; then
        set -- --notes-file "$notes"
    else
        echo "no notes in docs/releases/$VERSION.md; using GitHub's generated list"
        set -- --generate-notes
    fi
    gh release create "v$VERSION" "$TARBALL" "$TARBALL.sha256" \
        --repo "$GITHUB_REPOSITORY" \
        --title "Agent Office $VERSION" "$@" \
        --verify-tag
else
    : "${GITHUB_SHA:?GITHUB_SHA is not set}"
    gh release create "v$VERSION" "$TARBALL" "$TARBALL.sha256" \
        --repo "$GITHUB_REPOSITORY" \
        --title "Agent Office $VERSION" --generate-notes \
        --prerelease --target "$GITHUB_SHA"
fi
echo "published v$VERSION"
