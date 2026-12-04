#!/bin/sh
# A stand-in for `/usr/bin/osascript` in the settings tests; the real one
# never runs there, so no dialog ever shows.
#
# It appends its argv to $AO_DIALOG_LOG as one JSON array per line
# (backslashes and double quotes escaped; the tests use no control
# characters), then acts on the mode file $AO_DIALOG_MODE:
#   turn-on      print the Turn On result and exit 0
#   cancel       print the Turn On result but exit 1, as Cancel exits
#   slow <s>     sleep <s> seconds, then act as turn-on
# A missing mode file acts as cancel.

set -u
out="${AO_DIALOG_LOG:?AO_DIALOG_LOG is not set}"
mode_file="${AO_DIALOG_MODE:?AO_DIALOG_MODE is not set}"

line="["
sep=""
for arg in "$@"; do
    escaped=$(printf '%s' "$arg" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    line="$line$sep\"$escaped\""
    sep=","
done
line="$line]"
printf '%s\n' "$line" >> "$out"

result='button returned:Turn On, gave up:false'
mode=$(cat "$mode_file" 2>/dev/null || echo cancel)
case "$mode" in
    turn-on)
        echo "$result"
        exit 0
        ;;
    cancel)
        echo "$result"
        exit 1
        ;;
    "slow "*)
        sleep "${mode#slow }"
        echo "$result"
        exit 0
        ;;
    *)
        echo "unknown mode: $mode" >&2
        exit 2
        ;;
esac
