#!/bin/sh
# Tests for check-links.sh. Each test builds a small docs tree in its own
# folder under one temp folder and runs the checker with that tree as its
# root. Run from anywhere: `sh scripts/docs/test.sh`.
# Prints PASS or FAIL for each test and exits 1 when any failed.
set -u

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
failed=0

# fixture: makes a fresh tree for the test. Sets $tree.
fixture() {
    tree=$(mktemp -d "$work/tree.XXXXXX")
}

# put <path> <text>: writes a file in the tree, making its folders.
put() {
    mkdir -p "$(dirname "$tree/$1")"
    printf '%s\n' "$2" > "$tree/$1"
}

# check: runs the checker on the tree. Sets $rc; output in $work/run_out.
check() {
    sh "$here/check-links.sh" "$tree" > "$work/run_out" 2>&1
    rc=$?
}

# reports_exactly <line>...: the output is exactly these lines, in any order.
reports_exactly() {
    printf '%s\n' "$@" | sort > "$work/want"
    sort "$work/run_out" > "$work/got"
    cmp -s "$work/want" "$work/got"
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

ok_when_all_links_resolve() {
    fixture
    put docs/a.md '# A'
    put 'docs/with space.md' '# Spaced'
    put docs/sub/b.md 'Back to [the readme](../../README.md) and [a](../a.md).'
    put README.md '# Readme

See [a](docs/a.md), [the docs folder](docs/), [sub](docs/sub) and
[a titled link](docs/a.md "A title"), [angle](<docs/with space.md>),
[encoded](docs/with%20space.md) and [root-relative](/docs/a.md).'
    printf '[a](a.md)\r\n[r]: a.md\r\n' > "$tree/docs/crlf.md"
    check
    [ "$rc" -eq 0 ] || return 1
    [ ! -s "$work/run_out" ] || return 1
}

reports_missing_file() {
    fixture
    put docs/a.md '# A'
    put README.md 'See [a](docs/a.md) and [gone](docs/gone.md).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'README.md: docs/gone.md'
}

reports_missing_folder() {
    fixture
    put README.md 'See [the guides](guides/) and [notes](notes).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'README.md: guides/' 'README.md: notes'
}

ignores_any_url_scheme() {
    fixture
    put README.md '[web](https://example.com/x.md), [plain](http://example.com),
[mail](mailto:someone@example.com), [js](javascript:void(0)),
[custom](vscode+x.y-z://open/file.md), [net](//example.com/a.md).

[ref]: https://example.com/ref.md'
    check
    [ "$rc" -eq 0 ] || return 1
    [ ! -s "$work/run_out" ] || return 1
}

ignores_same_file_anchor() {
    fixture
    put README.md '# Top

Jump to [the top](#top) or [nowhere](#no-such-heading).'
    check
    [ "$rc" -eq 0 ] || return 1
    [ ! -s "$work/run_out" ] || return 1
}

strips_anchor_before_checking() {
    fixture
    put docs/a.md '# Part'
    put README.md '[part](docs/a.md#part), [query](docs/a.md?plain=1#L3),
[broken](docs/gone.md#part).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'README.md: docs/gone.md#part'
}

ignores_code_spans_and_fences() {
    fixture
    put README.md 'Inline `[x](span.md)` and ``[y](double.md) with ` inside``.

```sh
[z](backtick-fence.md)
```

~~~
[w](tilde-fence.md)
```
[v](still-in-tilde.md)
~~~

    ```md
    [u](indented-fence.md)
    ```

After the fences, [real](after.md).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'README.md: after.md'
}

checks_reference_definitions() {
    fixture
    put docs/a.md '# A'
    put README.md 'See [a][] and [gone][].

[a]: docs/a.md "A title"
  [angle]: <docs/a.md>
[gone]: docs/gone.md
[^note]: A footnote, not a link.'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'README.md: docs/gone.md'
}

checks_images() {
    fixture
    put docs/img/logo.png 'png'
    put docs/page.md '![logo](img/logo.png) and ![missing](img/missing.png).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'docs/page.md: img/missing.png'
}

ignores_openspec_changes() {
    fixture
    put openspec/changes/x/proposal.md '[gone](gone.md)'
    put openspec/specs/y/spec.md '[gone](gone.md)'
    put src/notes.md '[gone](gone.md)'
    put AGENTS.md '[gone](gone.md)'
    put CLAUDE.md '[gone](gone.md)'
    put DESIGN.md '[gone](gone.md)'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'openspec/specs/y/spec.md: gone.md' 'AGENTS.md: gone.md' \
        'CLAUDE.md: gone.md' 'DESIGN.md: gone.md'
}

resolves_relative_to_the_linking_file() {
    fixture
    put top.md '# Top'
    put docs/sub/sibling.md '# Sibling'
    put docs/sub/page.md '[sibling](sibling.md), [up](../../top.md), [top](top.md).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'docs/sub/page.md: top.md'
}

inline_triple_backticks_are_not_a_fence() {
    fixture
    put README.md '``` `x` ``` then [a](gone.md)
[b](also-gone.md)'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'README.md: gone.md' 'README.md: also-gone.md'
}

reports_wrong_case() {
    fixture
    put docs/Guide.md '# Guide'
    put README.md '[ok](docs/Guide.md), [file](docs/guide.md), [folder](Docs/Guide.md).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'README.md: docs/guide.md' 'README.md: Docs/Guide.md'
}

reports_target_outside_root() {
    fixture
    : > "$(dirname "$tree")/escape.md"
    put docs/a.md '[out](../../escape.md), [root](/../escape.md), [in](../docs/a.md).'
    check
    [ "$rc" -eq 1 ] || return 1
    reports_exactly 'docs/a.md: ../../escape.md' 'docs/a.md: /../escape.md'
}

exits_2_on_missing_root() {
    sh "$here/check-links.sh" "$work/no-such-root" > "$work/run_out" 2>&1
    [ "$?" -eq 2 ] || return 1
    grep -q 'no such folder' "$work/run_out"
}

for t in \
    ok_when_all_links_resolve \
    reports_missing_file \
    reports_missing_folder \
    ignores_any_url_scheme \
    ignores_same_file_anchor \
    strips_anchor_before_checking \
    ignores_code_spans_and_fences \
    checks_reference_definitions \
    checks_images \
    ignores_openspec_changes \
    resolves_relative_to_the_linking_file \
    inline_triple_backticks_are_not_a_fence \
    reports_wrong_case \
    reports_target_outside_root \
    exits_2_on_missing_root; do
    ( "$t" > "$work/out" 2>&1 )
    status=$?
    report "$t" "$status"
done

if [ "$failed" -ne 0 ]; then
    echo "$failed failed"
    exit 1
fi
echo "all passed"
