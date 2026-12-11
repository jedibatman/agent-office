#!/bin/sh
# A stand-in for the notifier helper in the notification tests; the real
# one never runs there.
#
# Called as `agent-office-notifier post <page-id> <title>` or
# `agent-office-notifier post-update <title> <body>`. Whatever the verb, it
# appends its argv to $AO_NOTIFY_LOG as one JSON array per line (backslashes
# and double quotes escaped; the tests use no control characters), then
# exits with $AO_NOTIFY_EXIT (0 when unset).

set -u
out="${AO_NOTIFY_LOG:?AO_NOTIFY_LOG is not set}"

line="["
sep=""
for arg in "$@"; do
    escaped=$(printf '%s' "$arg" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
    line="$line$sep\"$escaped\""
    sep=","
done
line="$line]"
printf '%s\n' "$line" >> "$out"
exit "${AO_NOTIFY_EXIT:-0}"
