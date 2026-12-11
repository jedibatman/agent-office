#!/bin/sh
# A stand-in for both launchctl and lsregister in the update tests; the
# real ones never run there (AGENT_OFFICE_TEST_LAUNCHCTL names this file).
#
# Called as `fake-launchctl.sh launchctl <args>` or `fake-launchctl.sh
# lsregister <args>`. Appends its argv to $AO_FAKE_LAUNCHCTL_LOG as one
# line, then sleeps $AO_FAKE_LAUNCHCTL_SLEEP seconds when that is set (so a
# test can act while an install is swapping), then exits 0.

set -u
out="${AO_FAKE_LAUNCHCTL_LOG:?AO_FAKE_LAUNCHCTL_LOG is not set}"
printf '%s\n' "$*" >> "$out"
if [ -n "${AO_FAKE_LAUNCHCTL_SLEEP:-}" ]; then
    sleep "$AO_FAKE_LAUNCHCTL_SLEEP"
fi
exit 0
