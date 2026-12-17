#!/bin/sh
# Writes THIRD-PARTY-NOTICES.md at the repo root: every third-party package
# the release ships, with its version and licence expression, then each
# distinct licence text once, under the packages that ship it.
#   Rust: packages reachable from the workspace members through normal
#     dependencies, for aarch64-apple-darwin (`cargo metadata`). Proc-macros
#     reached that way are listed; dev and build dependencies are not.
#   Web: the web UI's production dependencies (`pnpm licenses list --prod`),
#     plus the dev packages in $bundled_dev, so web/node_modules must be
#     installed.
#   Embedded: components built into a package's files that the package's
#     own licence doesn't cover, such as the C libraries compiled into a
#     WebAssembly binary. No package list shows them, so they are listed by
#     hand in scripts/release/embedded/ under the repo root, one file each:
#     a first line `name|version|licence|carrier@version` (the carrier is
#     the web package whose files hold it, at the version the entry was
#     checked against), then the licence text as the component's own
#     repository publishes it. The script exits 1 naming any entry whose line
#     is malformed, whose text is empty, or whose carrier is not in pnpm's
#     production list at that version, so an entry goes stale loudly when
#     its carrier updates.
# Texts come from each package's LICENSE*, LICENCE*, COPYING*, NOTICE* and
# UNLICENSE* files, in any case. A package with none gets
# licence-texts/<licence> (beside this script) with its authors as the
# copyright line; with no such template the script exits 1 naming the
# package. The file holds no paths or dates, so it is the same on any Mac.
# Usage: sh scripts/release/notices.sh [--check]
#   --check  writes to a temp file instead, prints the difference from the
#            committed file and exits 1 when they differ.
# Inputs (environment): NOTICES_ROOT (optional, for tests) the repo root.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=${NOTICES_ROOT:-$(cd "$here/../.." && pwd)}
templates=$here/licence-texts
embedded=$root/scripts/release/embedded
out=$root/THIRD-PARTY-NOTICES.md

check=no
case "${1:-}" in
    --check) check=yes ;;
    '') ;;
    *)
        echo "usage: notices.sh [--check]" >&2
        exit 2
        ;;
esac

export LC_ALL=C
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 1' HUP INT TERM
sep=$(printf '\037')

# Dev dependencies whose code still lands in the web bundle: Vite's module
# preload helper and the plugin's single-file-component helper. Each must be
# in pnpm's full list.
bundled_dev='vite @vitejs/plugin-vue'

cd "$root"
cargo metadata --format-version 1 --locked --filter-platform aarch64-apple-darwin \
    > "$tmp/cargo.json"
pnpm --dir web licenses list --prod --json > "$tmp/pnpm.json"
pnpm --dir web licenses list --json > "$tmp/pnpm-all.json"

# One line per package: name, version, licence, folder, authors (emails and
# URLs dropped), joined by the unit separator. jq writes to a file first, so
# its failure stops the script rather than hiding behind sort's status.
jq -r '
    (.resolve.nodes
        | map({key: .id, value: [.deps[]
            | select(any(.dep_kinds[]; .kind == null)) | .pkg]})
        | from_entries) as $graph
    | .workspace_members as $members
    | ({seen: ($members | map({key: ., value: true}) | from_entries),
        todo: $members}
       | until(.todo == [];
           .todo[0] as $id
           | .todo |= .[1:]
           | reduce ($graph[$id] // [])[] as $dep (.;
               if .seen[$dep] then . else .seen[$dep] = true | .todo += [$dep] end))
       | .seen | keys - $members) as $shipped
    | .packages[]
    | select(.id as $id | $shipped | index($id))
    | [.name, .version, (.license // "unknown"),
       (.manifest_path | sub("/[^/]*$"; "")),
       (.authors | map(gsub(" *<[^>]*>"; "")) | join(", "))]
    | join("\u001f")
' "$tmp/cargo.json" > "$tmp/rust.raw"
sort -u "$tmp/rust.raw" > "$tmp/rust.list"

if ! jq -e '[.[][]] | length > 0' "$tmp/pnpm.json" > /dev/null; then
    echo "notices: pnpm licenses list --prod gave no web packages" >&2
    exit 1
fi
for want in $bundled_dev; do
    if ! jq -e --arg n "$want" 'any(.[][]; .name == $n)' "$tmp/pnpm-all.json" > /dev/null; then
        echo "notices: $want is in bundled_dev but not in pnpm's list" >&2
        exit 1
    fi
done
jq -n -r --arg bundled "$bundled_dev" \
    --slurpfile prod "$tmp/pnpm.json" --slurpfile all "$tmp/pnpm-all.json" '
    ($bundled | split(" ")) as $names
    | ($prod[0][][], ($all[0][][] | select(.name | IN($names[]))))
    | . as $p
    | range(0; .versions | length)
    | [$p.name, $p.versions[.], ($p.license // "unknown"), $p.paths[.],
       (if ($p.author | type) == "string"
        then $p.author | gsub(" *<[^>]*>"; "") | gsub(" *\\([^)]*\\)"; "")
        else "" end)]
    | join("\u001f")
' > "$tmp/web.raw"
sort -u "$tmp/web.raw" > "$tmp/web.list"

if [ ! -s "$tmp/rust.list" ]; then
    echo "notices: cargo metadata gave no Rust packages" >&2
    exit 1
fi

# normalise: no carriage returns, no trailing spaces, no blank lines at
# either end.
normalise() {
    tr -d '\r' | sed 's/[[:space:]]*$//' | awk '
        { line[NR] = $0 }
        NF { if (!first) first = NR; last = NR }
        END { if (first) for (i = first; i <= last; i++) print line[i] }'
}

# keep <name version>: files the text in $tmp/text under its hash, and the
# package among that text's users.
keep() {
    [ -s "$tmp/text" ] || return 0
    h=$(shasum -a 256 < "$tmp/text" | cut -c1-64)
    [ -e "$tmp/texts/$h" ] || cp "$tmp/text" "$tmp/texts/$h"
    echo "$1" >> "$tmp/users/$h"
}

# Embedded components: name, version, licence, carrier and entry file, joined
# by the unit separator; each text goes to $tmp/embedded/<entry>.
mkdir "$tmp/embedded"
: > "$tmp/embedded.raw"
if [ -d "$embedded" ]; then
    for f in "$embedded"/*; do
        [ -f "$f" ] || continue
        entry=$(basename "$f")
        head -n 1 "$f" | tr -d '\r' > "$tmp/line"
        if ! awk -F'|' 'NF == 4 && $1 != "" && $2 != "" && $3 != "" && $4 != "" { ok = 1 } END { exit !ok }' "$tmp/line"; then
            echo "notices: embedded entry $entry: the first line must be name|version|licence|carrier@version" >&2
            exit 1
        fi
        IFS='|' read -r name version licence carried < "$tmp/line"
        # The carrier's version follows its last @; a scoped name keeps its first.
        carrier=${carried%@*}
        carrier_version=${carried##*@}
        if [ -z "$carrier" ] || [ "$carrier" = "$carried" ] || [ -z "$carrier_version" ]; then
            echo "notices: embedded entry $entry ($name): the carrier must be name@version, not $carried" >&2
            exit 1
        fi
        if ! jq -e --arg n "$carrier" --arg v "$carrier_version" \
            'any(.[][]; .name == $n and (.versions | index($v)))' "$tmp/pnpm.json" > /dev/null; then
            echo "notices: embedded entry $entry ($name) names carrier $carried, which is not in pnpm's production list at that version: recheck the entry" >&2
            exit 1
        fi
        tail -n +2 "$f" | normalise > "$tmp/embedded/$entry"
        if [ ! -s "$tmp/embedded/$entry" ]; then
            echo "notices: embedded entry $entry ($name) has no licence text after its first line" >&2
            exit 1
        fi
        printf '%s\037%s\037%s\037%s %s\037%s\n' "$name" "$version" "$licence" "$carrier" "$carrier_version" "$entry" >> "$tmp/embedded.raw"
    done
fi
sort -u "$tmp/embedded.raw" > "$tmp/embedded.list"

mkdir "$tmp/texts" "$tmp/users"
missing=
cat "$tmp/rust.list" "$tmp/web.list" > "$tmp/all.list"
while IFS=$sep read -r name version licence dir authors; do
    if [ -z "$dir" ] || [ ! -d "$dir" ]; then
        echo "notices: $name $version has no package folder" >&2
        exit 1
    fi
    found=no
    for f in "$dir"/*; do
        [ -f "$f" ] || continue
        base=$(basename "$f" | tr 'a-z' 'A-Z')
        case "$base" in
            LICENSE* | LICENCE* | COPYING* | NOTICE* | UNLICENSE*) ;;
            *) continue ;;
        esac
        normalise < "$f" > "$tmp/text"
        [ -s "$tmp/text" ] || continue
        keep "$name $version"
        found=yes
    done
    [ "$found" = no ] || continue
    case "$licence" in
        *[!A-Za-z0-9.+-]*) template= ;;
        *) template=$templates/$licence ;;
    esac
    if [ -z "$template" ] || [ ! -f "$template" ]; then
        missing="$missing
  $name $version ($licence)"
        continue
    fi
    awk -v holders="${authors:-the $name authors}" '{
        i = index($0, "<copyright holders>")
        if (i) $0 = substr($0, 1, i - 1) holders substr($0, i + 19)
        print
    }' "$template" | normalise > "$tmp/text"
    keep "$name $version"
done < "$tmp/all.list"

while IFS=$sep read -r name version licence carrier entry; do
    cp "$tmp/embedded/$entry" "$tmp/text"
    keep "$name $version"
done < "$tmp/embedded.list"

if [ -n "$missing" ]; then
    echo "notices: these packages ship no licence file, and scripts/release/licence-texts/ has no template for their licence:$missing" >&2
    exit 1
fi

# rows <list>: the package table.
rows() {
    echo '| Package | Version | Licence |'
    echo '|---|---|---|'
    while IFS=$sep read -r name version licence dir authors; do
        printf '| %s | %s | %s |\n' "$name" "$version" "$(echo "$licence" | sed 's/|/\\|/g')"
    done < "$1"
}

{
    echo '# Third-Party Notices'
    echo
    echo 'Agent Office carries code from the packages below. The Rust packages are the ones built into the `agent-office` binary for Apple silicon; the web packages are the web UI'"'"'s production dependencies, a superset of what its bundle holds, plus Vite and its Vue plugin, whose small helpers land in the bundle. Each licence text follows once, under the packages that ship it.'
    echo
    echo 'Generated by `scripts/release/notices.sh`; rerun it after a dependency changes, and don'"'"'t edit this file by hand.'
    echo
    echo '## Rust Packages'
    echo
    rows "$tmp/rust.list"
    echo
    echo '## Web Packages'
    echo
    rows "$tmp/web.list"
    echo
    if [ -s "$tmp/embedded.list" ]; then
        echo '## Embedded Components'
        echo
        echo 'Built into the files of a web package above without being packages of their own, so no package list shows them; listed by hand in `scripts/release/embedded/`.'
        echo
        echo '| Component | Version | Licence | Carried By |'
        echo '|---|---|---|---|'
        while IFS=$sep read -r name version licence carrier entry; do
            printf '| %s | %s | %s | %s |\n' "$name" "$version" "$(echo "$licence" | sed 's/|/\\|/g')" "$carrier"
        done < "$tmp/embedded.list"
        echo
    fi
    echo '## Licence Texts'
    for h in $(for u in "$tmp"/users/*; do
        printf '%s %s\n' "$(sort -u "$u" | head -n 1)" "$(basename "$u")"
    done | sort | awk '{ print $NF }'); do
        echo
        echo "Used by $(sort -u "$tmp/users/$h" |
            awk 'NR > 1 { printf ", " } { printf "`%s` %s", $1, $2 }')."
        echo
        echo '````text'
        cat "$tmp/texts/$h"
        echo '````'
    done
} > "$tmp/notices.md"

if [ "$check" = yes ]; then
    if diff -u "$out" "$tmp/notices.md"; then
        echo "THIRD-PARTY-NOTICES.md is current"
        exit 0
    fi
    echo "THIRD-PARTY-NOTICES.md is stale: run sh scripts/release/notices.sh and commit it" >&2
    exit 1
fi
cp "$tmp/notices.md" "$out"
echo "wrote THIRD-PARTY-NOTICES.md: $(wc -l < "$tmp/rust.list" | tr -d ' ') Rust and $(wc -l < "$tmp/web.list" | tr -d ' ') web packages, $(wc -l < "$tmp/embedded.list" | tr -d ' ') embedded components, $(ls "$tmp/texts" | wc -l | tr -d ' ') licence texts"
