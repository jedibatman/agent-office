#!/bin/sh
# A stand-in for `claude` in the runner tests; the real one never runs.
#
# Called as `claude --resume <session> --print ...`. It records its argv,
# working folder, PATH, CLAUDE_CONFIG_DIR, the names of the CODEX_*_ID
# variables it was given and stdin into files named by the session id in
# $AO_FAKE_DIR, then acts on the mode file there (read once, before anything
# is recorded):
#   exit0        exit 0
#   exit1        exit 1
#   sleep <s>    sleep <s> seconds, then exit 0
#   stubborn <s> as sleep, but the group ignores SIGTERM, so only the
#                SIGKILL after the grace ends it
#   hooks <s>    every 10 s for <s> seconds, run `agent-office hook
#                user-prompt-submit` and `agent-office hook stop` with the
#                session's stdin JSON, saving their stdout; then exit 0
#
# <session>.pgids gets this run's pid (its process group) first, so a test
# can end the group whatever happens; <session>.started gets it once the
# records are written.

set -u
dir="${AO_FAKE_DIR:?AO_FAKE_DIR is not set}"
session="$2"
base="$dir/$session"

mode=$(cat "$dir/mode" 2>/dev/null || echo exit0)
# A stubborn run ignores SIGTERM from its first moment, before it says it
# started, so a test that sees it started can rely on that.
case "$mode" in
    "stubborn "*) trap '' TERM ;;
esac

echo "$$" >> "$base.pgids"
printf '%s\n' "$@" > "$base.argv"
pwd -P > "$base.cwd"
printf '%s' "$PATH" > "$base.path"
printf '%s' "${CLAUDE_CONFIG_DIR-<unset>}" > "$base.config"
env | sed -n 's/^\(CODEX_[A-Z]*_ID\)=.*/\1/p' | sort > "$base.other-ids"
cat > "$base.stdin.tmp"
mv "$base.stdin.tmp" "$base.stdin"
echo "$$" >> "$base.started"

case "$mode" in
    exit0) exit 0 ;;
    exit1) exit 1 ;;
    "sleep "*)
        sleep "${mode#sleep }"
        exit 0
        ;;
    "stubborn "*)
        # SIGTERM was ignored above; that carries to the child `sleep` too.
        sleep "${mode#stubborn }"
        exit 0
        ;;
    "hooks "*)
        total="${mode#hooks }"
        input=$(printf '{"session_id":"%s","cwd":"%s"}' "$session" "$(pwd -P)")
        elapsed=0
        while [ "$elapsed" -lt "$total" ]; do
            printf '%s' "$input" | agent-office hook user-prompt-submit >> "$base.hooks" 2>> "$base.hooks.err"
            echo >> "$base.hooks"
            printf '%s' "$input" | agent-office hook stop >> "$base.hooks" 2>> "$base.hooks.err"
            echo >> "$base.hooks"
            echo "$elapsed" >> "$base.hook-rounds"
            left=$((total - elapsed))
            step=10
            if [ "$left" -lt 10 ]; then step=$left; fi
            sleep "$step"
            elapsed=$((elapsed + step))
        done
        exit 0
        ;;
    *)
        echo "unknown mode: $mode" >&2
        exit 2
        ;;
esac
