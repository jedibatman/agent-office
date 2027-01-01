#!/bin/sh
# A stand-in for `codex` in the wake tests; the real one never runs.
#
# Called as `codex queue --thread <session> --message <text>`. For its nth
# call it writes into $AO_FAKE_DIR/<n>.* its argv, working folder, stdin and
# the few variables the tests check (never the whole environment), prints `fake-says-out` and, on stderr,
# `fake-says-err`, then adds a line `<session>` to `calls`, and acts on
# line n of the `mode` file there, or on its last line when it has fewer:
#   ok           exit 0 (also when there is no mode file)
#   exit1        exit 1
#   slow <code>  wait for the file `go`, write `ended`, then exit <code>
#   hang         ignore SIGTERM and wait for ten minutes, with a child that
#                does the same
#
# Codex reads its settings from $CODEX_HOME and runs the program they name for
# signing in. So this runs $CODEX_HOME/sign-in, when there is one.
#
# `pids` gets the pid of every process it starts first, so a test can end
# them whatever happens. Wakes run one at a time, so nothing here is locked.

set -u
dir="${AO_FAKE_DIR:?AO_FAKE_DIR is not set}"
echo "$$" >> "$dir/pids"
n=$(($(cat "$dir/calls" 2>/dev/null | wc -l) + 1))
mode=$(sed -n "${n}p" "$dir/mode" 2>/dev/null)
[ -n "$mode" ] || mode=$(tail -n 1 "$dir/mode" 2>/dev/null)

printf '%s\n' "$@" > "$dir/$n.argv"
pwd -P > "$dir/$n.cwd"
for name in PATH CODEX_HOME CODEX_SESSION_ID CODEX_THREAD_ID CLAUDE_CODE_SESSION_ID; do
    eval "[ -z \"\${$name+set}\" ] || printf '%s=%s\n' $name \"\$$name\""
done > "$dir/$n.vars"
[ ! -x "${CODEX_HOME:-}/sign-in" ] || "$CODEX_HOME/sign-in"
cat > "$dir/$n.stdin"
echo fake-says-out
echo fake-says-err >&2

case "$mode" in
    hang)
        trap '' TERM
        sleep 600 &
        echo "$!" >> "$dir/pids"
        ;;
esac
echo "${3:-}" >> "$dir/calls"

case "$mode" in
    "" | ok) exit 0 ;;
    exit1) exit 1 ;;
    "slow "*)
        while [ ! -e "$dir/go" ]; do sleep 0.02; done
        : > "$dir/ended"
        exit "${mode#slow }"
        ;;
    hang) wait ;;
    *) exit 2 ;;
esac
