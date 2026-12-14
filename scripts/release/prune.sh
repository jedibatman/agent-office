#!/bin/sh
# Deletes prereleases older than the newest 20 (by creation date), with
# their tags. Only releases tagged v<version> count, so the update feed's
# release (`update-feed`) is never deleted. Stable releases are never touched.
# Inputs (environment): GITHUB_REPOSITORY (owner/name), GH_TOKEN, and
# optionally KEEP (default 20).
set -eu

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
keep=${KEEP:-20}

releases=$(gh release list --repo "$GITHUB_REPOSITORY" --limit 1000 \
    --json tagName,isPrerelease,createdAt)
old=$(printf '%s' "$releases" | jq -r --argjson keep "$keep" '
    [.[] | select(.isPrerelease and (.tagName | test("^v[0-9]+\\.[0-9]+\\.[0-9]+(-[0-9A-Za-z.-]+)?$")))]
    | sort_by(.createdAt) | reverse
    | .[$keep:][] | .tagName')

if [ -z "$old" ]; then
    echo "nothing to prune"
    exit 0
fi
for tag in $old; do
    echo "deleting prerelease $tag"
    gh release delete "$tag" --repo "$GITHUB_REPOSITORY" --cleanup-tag --yes
done
