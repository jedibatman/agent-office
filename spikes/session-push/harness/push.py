#!/usr/bin/env python3
"""push.py <session> <run>-<n> [--address <path>] [--linger <s>] [--reply-wait <s>]

Sends the auth line and `ring <run>-<n>` (shaped by state/format.json) to the
session's inbox socket, read from state/inbox/<session>.json unless --address
is given. Sends nothing else. Prints one token-free JSON result line, logs it
to state/push.log, then stays alive --linger seconds after sending.
"""

import argparse
import json
import sys
import time

import common


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("session", help="session id or a unique prefix")
    ap.add_argument("run_n", help="for example u2-1")
    ap.add_argument("--address", help="socket path to use instead of the inbox's")
    ap.add_argument("--linger", type=float, default=0.0)
    ap.add_argument("--reply-wait", type=float, default=2.0)
    args = ap.parse_args(argv)

    common.ensure_state()
    text = common.message_text(args.run_n)
    try:
        fmt = common.load_format()
    except (common.FormatError, ValueError) as e:
        print("push.py: bad state/format.json: %s" % e, file=sys.stderr)
        return 2
    session, inbox = common.find_inbox(args.session)
    token = inbox.get("token") or ""
    address = args.address or inbox.get("socket")
    entry = {"tool": "push", "session": common.short(session), "run_n": args.run_n,
             "address_from": "arg" if args.address else "inbox",
             "address_sha8": common.sha8(address), "linger_s": args.linger,
             "format": fmt}
    if not address:
        res = {"start_ms": common.now_ms(), "sent_ms": None, "done_ms": common.now_ms(),
               "error": "no socket address", "reply": ""}
    else:
        res = common.send(address, token, common.render(token, text, fmt), args.reply_wait)
    entry.update(res)
    common.log_push(entry, token)
    print(common.scrub(json.dumps(entry, sort_keys=True), token), flush=True)
    if args.linger > 0 and res["sent_ms"] is not None:
        left = res["sent_ms"] / 1000.0 + args.linger - time.time()
        if left > 0:
            time.sleep(left)
    return 0 if res["error"] is None else 1


if __name__ == "__main__":
    sys.exit(main())
