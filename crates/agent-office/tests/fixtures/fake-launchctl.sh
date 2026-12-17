#!/bin/sh
# A stand-in for both launchctl and lsregister in the tests; the real ones
# never run there (AGENT_OFFICE_TEST_LAUNCHCTL names this file).
#
# Called as `fake-launchctl.sh launchctl <args>` or `fake-launchctl.sh
# lsregister <args>`.
#
# `launchctl print <target>` asks whether a job is loaded. It is answered,
# not logged: with the first line of the file $AO_FAKE_LAUNCHCTL_PRINT as
# its exit status (0 means loaded), which it then removes from the file;
# once the file is empty or unset, with 113 (not loaded).
#
# Every other call appends its argv to $AO_FAKE_LAUNCHCTL_LOG as one line,
# then, when $AO_FAKE_LAUNCHCTL_PEEK names a file, the second line of that
# file as `peek <line>` (empty when it is missing), so a test sees what was
# in place at each call; then sleeps $AO_FAKE_LAUNCHCTL_SLEEP seconds when
# that is set (so a test can act while an install is swapping). It exits 1
# when its verb (`bootout`, `bootstrap`, `kickstart`, `-f`...) is
# $AO_FAKE_LAUNCHCTL_FAIL, else 0.

set -u
if [ "${1:-}" = launchctl ] && [ "${2:-}" = print ]; then
    answers="${AO_FAKE_LAUNCHCTL_PRINT:-}"
    if [ -n "$answers" ] && [ -s "$answers" ]; then
        code=$(head -n 1 "$answers")
        tail -n +2 "$answers" > "$answers.next" && mv "$answers.next" "$answers"
        exit "$code"
    fi
    exit 113
fi
out="${AO_FAKE_LAUNCHCTL_LOG:?AO_FAKE_LAUNCHCTL_LOG is not set}"
printf '%s\n' "$*" >> "$out"
if [ -n "${AO_FAKE_LAUNCHCTL_PEEK:-}" ]; then
    printf 'peek %s\n' "$(sed -n 2p "$AO_FAKE_LAUNCHCTL_PEEK" 2>/dev/null)" >> "$out"
fi
if [ -n "${AO_FAKE_LAUNCHCTL_SLEEP:-}" ]; then
    sleep "$AO_FAKE_LAUNCHCTL_SLEEP"
fi
if [ -n "${AO_FAKE_LAUNCHCTL_FAIL:-}" ] && [ "${2:-}" = "$AO_FAKE_LAUNCHCTL_FAIL" ]; then
    echo "fake ${2:-} failed" >&2
    exit 1
fi
exit 0
