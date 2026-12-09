#!/bin/sh
# Checks relative links in the repo's docs: inline links and images
# (`[text](target)`, `![alt](target)`) and reference definitions
# (`[label]: target`). Usage: `sh scripts/docs/check-links.sh [root]`, where
# root defaults to the repo this script lives in.
#
# Scope: README.md, AGENTS.md, CLAUDE.md, DESIGN.md, docs/**/*.md and
# openspec/specs/**/*.md under root; never openspec/changes/.
# Skipped: code spans, fenced blocks (``` and ~~~), targets with a URL scheme
# (`https:`, `mailto:`, ...), protocol-relative `//host` targets and
# same-file `#anchors`. A `#anchor` or `?query` on a file target is dropped
# before the check; anchors themselves are not checked. A target is resolved
# from the linking file's folder, or from root when it starts with `/`.
#
# Prints `<file>: <target>` for each broken link (file relative to root) and
# exits 1 if there are any, 0 if none, 2 on bad usage.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=${1:-"$here/../.."}
if [ ! -d "$root" ]; then
    echo "check-links: no such folder: $root" >&2
    exit 2
fi
root=$(cd "$root" && pwd)
tab=$(printf '\t')

# Prints one `path<TAB>target` line per relative link in the file: path is
# the target without its anchor or query, with %20 decoded; target is as
# written.
extract='
function run_len(s, i,   m) {
    m = 0
    while (substr(s, i + m, 1) == "`") m++
    return m
}
# Position of the next backtick run of exactly n in s, or 0.
function find_run(s, n,   pos, off, m) {
    off = 0
    while ((pos = index(s, "`")) > 0) {
        m = run_len(s, pos)
        if (m == n) return off + pos
        off += pos + m - 1
        s = substr(s, pos + m)
    }
    return 0
}
function strip_code(s,   out, i, n, k, rest) {
    out = ""
    while ((i = index(s, "`")) > 0) {
        out = out substr(s, 1, i - 1)
        n = run_len(s, i)
        rest = substr(s, i + n)
        k = find_run(rest, n)
        if (k == 0) {
            out = out substr(s, i, n)
            s = rest
        } else {
            s = substr(rest, k + n)
        }
    }
    return out s
}
# The link target at the start of s: <angle> form, or up to whitespace or
# an unbalanced ")".
function target_at(s,   i, c, t, depth) {
    sub(/^[ \t]+/, "", s)
    if (substr(s, 1, 1) == "<") {
        i = index(s, ">")
        return i ? substr(s, 2, i - 2) : ""
    }
    t = ""
    depth = 0
    for (i = 1; i <= length(s); i++) {
        c = substr(s, i, 1)
        if (c == " " || c == "\t") break
        if (c == "(") depth++
        else if (c == ")") {
            if (depth == 0) break
            depth--
        }
        t = t c
    }
    return t
}
function emit(t,   p) {
    if (t == "" || t ~ /^#/ || t ~ /^\/\// || t ~ /^[a-zA-Z][a-zA-Z0-9+.-]*:/)
        return
    p = t
    sub(/[#?].*$/, "", p)
    if (p == "") return
    gsub(/%20/, " ", p)
    printf "%s\t%s\n", p, t
}
{
    line = $0
    if (fence != "") {
        if (match(line, /^[ \t]*(```|~~~)/)) {
            rest = substr(line, RSTART + RLENGTH - 3)
            c = substr(rest, 1, 1)
            m = 0
            while (substr(rest, m + 1, 1) == c) m++
            if (c == substr(fence, 1, 1) && m >= length(fence) \
                && substr(rest, m + 1) ~ /^[ \t]*$/)
                fence = ""
        }
        next
    }
    if (match(line, /^[ \t]*(```|~~~)/)) {
        rest = substr(line, RSTART + RLENGTH - 3)
        c = substr(rest, 1, 1)
        m = 0
        while (substr(rest, m + 1, 1) == c) m++
        fence = substr(rest, 1, m)
        next
    }
    line = strip_code(line)

    # Reference definition: [label]: target (not a [^footnote]).
    if (match(line, /^[ \t]*\[/)) {
        rest = substr(line, RSTART + RLENGTH)
        i = index(rest, "]:")
        if (i > 1 && substr(rest, 1, 1) != "^" \
            && index(substr(rest, 1, i - 1), "]") == 0)
            emit(target_at(substr(rest, i + 2)))
    }

    # Inline links and images.
    while ((i = index(line, "](")) > 0) {
        line = substr(line, i + 2)
        emit(target_at(line))
    }
}
'

# The files in scope, one per line, relative to root.
files() {
    for f in README.md AGENTS.md CLAUDE.md DESIGN.md; do
        [ -f "$root/$f" ] && echo "$f"
    done
    for d in docs openspec/specs; do
        [ -d "$root/$d" ] && (cd "$root" && find "$d" -type f -name '*.md' | sort)
    done
}

# Prints `<file>: <target>` for each broken link.
check_all() {
    files | while IFS= read -r rel; do
        dir=$(dirname "$root/$rel")
        awk "$extract" "$root/$rel" | while IFS="$tab" read -r path target; do
            case $path in
                /*) full="$root$path" ;;
                *) full="$dir/$path" ;;
            esac
            [ -e "$full" ] || echo "$rel: $target"
        done
    done
}

broken=$(check_all)

if [ -n "$broken" ]; then
    printf '%s\n' "$broken"
    exit 1
fi
exit 0
