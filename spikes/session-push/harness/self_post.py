#!/usr/bin/env python3
"""self_post.py <run>-<n> [--delay <s>]   (U0a)

Forks into the background and returns at once. The child waits (5 s by
default, so the session has gone idle), posts the auth line and
`ring <run>-<n>` as plain text to $CLAUDE_CODE_MESSAGING_SOCKET with
$CLAUDE_CODE_MESSAGING_TOKEN, logs the outcome to state/push.log without the
token, and exits.
"""

import argparse
import os
import sys
import time

import common


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("run_n")
    ap.add_argument("--delay", type=float, default=5.0)
    args = ap.parse_args(argv)
    text = common.message_text(args.run_n)
    common.ensure_state()

    if os.fork() > 0:
        print("self_post %s scheduled in %gs" % (args.run_n, args.delay), flush=True)
        return 0

    # Child: detach from the caller's session and pipes so the caller's Bash returns.
    os.setsid()
    devnull = os.open(os.devnull, os.O_RDWR)
    for fd in (0, 1, 2):
        os.dup2(devnull, fd)
    try:
        time.sleep(args.delay)
        sock_path = os.environ.get("CLAUDE_CODE_MESSAGING_SOCKET", "")
        token = os.environ.get("CLAUDE_CODE_MESSAGING_TOKEN", "")
        entry = {"tool": "self_post", "run_n": args.run_n,
                 "session": common.short(os.environ.get("CLAUDE_CODE_SESSION_ID")),
                 "address_sha8": common.sha8(sock_path), "has_token": bool(token),
                 "format": {"body": "text"}}
        if not sock_path:
            entry.update({"sent_ms": None, "error": "no CLAUDE_CODE_MESSAGING_SOCKET"})
        else:
            payload = common.render(token, text, {"body": "text"})
            entry.update(common.send(sock_path, token, payload))
        common.log_push(entry, token)
    finally:
        os._exit(0)


if __name__ == "__main__":
    sys.exit(main())
