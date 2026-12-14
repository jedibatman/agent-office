#!/bin/sh
# A stand-in for /usr/bin/codesign in the update tests; the real one never
# runs there (AGENT_OFFICE_TEST_CODESIGN names this file).
#
# Appends its argv to $AO_FAKE_CODESIGN_LOG as one line, when that is set,
# then exits with $AO_FAKE_CODESIGN_EXIT (0 when unset).

set -u
if [ -n "${AO_FAKE_CODESIGN_LOG:-}" ]; then
    printf '%s\n' "$*" >> "$AO_FAKE_CODESIGN_LOG"
fi
exit "${AO_FAKE_CODESIGN_EXIT:-0}"
