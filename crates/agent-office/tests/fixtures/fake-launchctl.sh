#!/bin/sh
# A stand-in for both launchctl and lsregister in the update tests; the
# real ones never run there (AGENT_OFFICE_TEST_LAUNCHCTL names this file).
#
# Called as `fake-launchctl.sh launchctl <args>` or `fake-launchctl.sh
# lsregister <args>`. Appends its argv to $AO_FAKE_LAUNCHCTL_LOG as one
# line, then exits 0.

set -u
out="${AO_FAKE_LAUNCHCTL_LOG:?AO_FAKE_LAUNCHCTL_LOG is not set}"
printf '%s\n' "$*" >> "$out"
exit 0
