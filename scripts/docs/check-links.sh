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
# from the linking file's folder, or from root when it starts with `/`. A
# link is broken when its target is missing, differs in case from the name
# on disk, or lies outside root.
#
# Limits: escaped brackets and other backslash escapes are not understood;
# %20 is the only percent-encoding decoded; a reference definition with its
# target on the next line is missed; indented code blocks (no fence) are
# still checked.
#
# Prints `<file>: <target>` for each broken link (file relative to root) and
# exits 1 if there are any, 0 if none, 2 on bad usage or an unreadable file.
set -u
set -f

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 2
root=${1:-"$here/../.."}
if [ ! -d "$root" ]; then
    echo "check-links: no such folder: $root" >&2
    exit 2
fi
root=$(CDPATH= cd -- "$root" && pwd) || exit 2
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
    sub(/\r$/, "", line)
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
        # A backtick fence whose info string holds a backtick is just text.
        if (!(c == "`" && index(substr(rest, m + 1), "`"))) {
            fence = substr(rest, 1, m)
            next
        }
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

# resolves <base> <path>: true when path, read from the folder base, names
# something inside root with the exact case of every name on the way.
resolves() {
    cur=$1
    [ -e "$cur/$2" ] || return 1
    old_ifs=$IFS
    IFS=/
    set -- $2
    IFS=$old_ifs
    for part in "$@"; do
        case $part in
            "" | .) ;;
            ..)
                [ "$cur" != "$root" ] || return 1
                cur=$(dirname "$cur")
                ;;
            *)
                ls -a "$cur" | grep -Fxq -- "$part" || return 1
                cur="$cur/$part"
                ;;
        esac
    done
}

status=0
list=$(files)
while IFS= read -r rel; do
    [ -n "$rel" ] || continue
    if ! links=$(awk "$extract" "$root/$rel"); then
        echo "check-links: cannot read $rel" >&2
        status=2
        continue
    fi
    while IFS="$tab" read -r path target; do
        [ -n "$path" ] || continue
        case $path in
            /*) base=$root ;;
            *) base=$(dirname "$root/$rel") ;;
        esac
        if ! resolves "$base" "$path"; then
            echo "$rel: $target"
            [ "$status" -ne 0 ] || status=1
        fi
    done <<EOF
$links
EOF
done <<EOF
$list
EOF
exit "$status"
