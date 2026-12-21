#!/usr/bin/env python3
"""ack.py <run>-<n>: appends `<session> <run>-<n> <received_ms>` to state/acks.txt.

The session comes from CLAUDE_CODE_SESSION_ID.
"""

import os
import sys

import common


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if len(argv) != 1 or not common.RUN_RE.match(argv[0]):
        print("usage: ack.py <run>-<n>", file=sys.stderr)
        return 2
    session = os.environ.get("CLAUDE_CODE_SESSION_ID") or "unknown"
    common.ensure_state()
    common.append_line(common.state_dir() / "acks.txt",
                       "%s %s %d" % (session, argv[0], common.now_ms()))
    print("ack " + argv[0])
    return 0


if __name__ == "__main__":
    sys.exit(main())
