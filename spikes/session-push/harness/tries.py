#!/usr/bin/env python3
"""tries.py --session <id> --case <u> --tries 3 [--linger <s> | --shape exit|linger]
           --idle 3 --timeout 10 --out <csv> [--receiver-mode <m>] [--sender-mode <m>]

The session id (or a unique prefix) is resolved once to the full id from
state/inbox/. For each try: waits until the session has been idle --idle
seconds since its last Stop (or SessionStart) in state/hooks.log, runs push.py
as a separate process, then reads hooks.log and acks.txt to time the turn and
the ack.

turn_ms: first UserPromptSubmit, PreToolUse or Stop line for the session after
sent_ms, minus sent_ms. ack_ms: the first ack for that session and <run>-<n>
at or after sent_ms, minus sent_ms. The run label is unique per call by
default, and a label acks.txt already holds is refused. Outcomes: woke+acked,
woke-no-ack, woke-slow (a turn after --wake-bar but within --timeout),
no-wake, send-error, and not-idle when the gate never opened. held and refused
are judged from the app and edited into the CSV by hand.
"""

import argparse
import csv
import json
import subprocess
import sys
import time
from pathlib import Path

import common

COLUMNS = ["case", "shape", "try", "sent_ms", "turn_ms", "ack_ms", "outcome",
           "receiver_mode", "sender_mode"]
TURN_EVENTS = {"UserPromptSubmit", "PreToolUse", "Stop"}
IDLE_EVENTS = {"Stop", "SessionStart"}
PUSH = Path(__file__).resolve().parent / "push.py"


def mine(rec, session):
    return rec["session"] == session


def idle_since(hooks, session):
    """ms of the session's last line if that line is Stop or SessionStart, else None."""
    lines = [h for h in hooks if mine(h, session)]
    if not lines:
        return None
    last = max(lines, key=lambda h: h["ms"])
    return last["ms"] if last["event"] in IDLE_EVENTS else None


def find_turn(hooks, session, after_ms):
    times = [h["ms"] for h in hooks
             if mine(h, session) and h["event"] in TURN_EVENTS and h["ms"] > after_ms]
    return min(times) - after_ms if times else None


def find_ack(acks, session, run_n, after_ms):
    times = [a["ms"] for a in acks
             if mine(a, session) and a["run_n"] == run_n and a["ms"] >= after_ms]
    return min(times) - after_ms if times else None


def classify(sent_ok, turn_ms, ack_ms, timeout_ms, bar_ms):
    if not sent_ok:
        return "send-error"
    if turn_ms is None or turn_ms > timeout_ms:
        return "no-wake"
    if turn_ms > bar_ms:
        return "woke-slow"
    if ack_ms is None:
        return "woke-no-ack"
    return "woke+acked"


def run_used(acks, run):
    return any(a["run_n"].rsplit("-", 1)[0] == run for a in acks)


def default_run(case, shape):
    return "%s%s%s" % (case, shape[0], time.strftime("%H%M%S"))


def wait_idle(session, idle_s, gate_timeout_s):
    deadline = time.time() + gate_timeout_s
    while time.time() < deadline:
        since = idle_since(common.read_hooks(), session)
        if since is not None and common.now_ms() - since >= idle_s * 1000:
            return True
        time.sleep(0.2)
    return False


def poll(fn, timeout_s):
    deadline = time.time() + timeout_s
    while True:
        v = fn()
        if v is not None or time.time() >= deadline:
            return v
        time.sleep(0.2)


def write_row(out, row):
    out = Path(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    new = not out.exists() or out.stat().st_size == 0
    with out.open("a", newline="") as f:
        w = csv.DictWriter(f, fieldnames=COLUMNS)
        if new:
            w.writeheader()
        w.writerow(row)


def one_try(args, shape, i):
    run_n = "%s-%d" % (args.run, i)
    row = {"case": args.case, "shape": shape, "try": i, "sent_ms": "", "turn_ms": "",
           "ack_ms": "", "outcome": "", "receiver_mode": args.receiver_mode,
           "sender_mode": args.sender_mode}
    if not wait_idle(args.session, args.idle, args.gate_timeout):
        row["outcome"] = "not-idle"
        return row
    cmd = [sys.executable, str(PUSH), args.session, run_n]
    if args.address:
        cmd += ["--address", args.address]
    if shape == "linger":
        cmd += ["--linger", str(args.linger)]
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    first = proc.stdout.readline()
    try:
        res = json.loads(first)
    except ValueError:
        res = {"sent_ms": None, "error": "push.py gave no result"}
    sent_ms = res.get("sent_ms")
    sent_ok = sent_ms is not None and not res.get("error")
    turn_ms = ack_ms = None
    if sent_ok:
        row["sent_ms"] = sent_ms
        turn_ms = poll(lambda: find_turn(common.read_hooks(), args.session, sent_ms),
                       args.timeout)
        wait_ack = args.ack_timeout if turn_ms is not None else 0
        ack_ms = poll(lambda: find_ack(common.read_acks(), args.session, run_n, sent_ms),
                      wait_ack)
    row["turn_ms"] = "" if turn_ms is None else turn_ms
    row["ack_ms"] = "" if ack_ms is None else ack_ms
    row["outcome"] = classify(sent_ok, turn_ms, ack_ms, args.timeout * 1000,
                              args.wake_bar * 1000)
    proc.stdout.close()
    proc.wait()  # a lingering sender finishes before the next try
    return row


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--session", required=True, help="session id or a unique prefix")
    ap.add_argument("--case", required=True)
    ap.add_argument("--tries", type=int, default=3)
    ap.add_argument("--linger", type=float, default=0.0)
    ap.add_argument("--shape", choices=["exit", "linger"])
    ap.add_argument("--idle", type=float, default=3.0)
    ap.add_argument("--timeout", type=float, default=10.0, help="seconds to wait for a turn")
    ap.add_argument("--wake-bar", type=float, default=5.0,
                    help="a turn later than this is woke-slow")
    ap.add_argument("--ack-timeout", type=float, default=60.0)
    ap.add_argument("--gate-timeout", type=float, default=300.0)
    ap.add_argument("--out", required=True)
    ap.add_argument("--run", help="run label in `ring <run>-<n>`; default <case><e|l><HHMMSS>")
    ap.add_argument("--address", help="post here instead of the inbox's socket")
    ap.add_argument("--receiver-mode", default="unknown")
    ap.add_argument("--sender-mode", default="unknown")
    args = ap.parse_args(argv)

    shape = args.shape or ("linger" if args.linger > 0 else "exit")
    if shape == "linger" and args.linger <= 0:
        args.linger = 30.0
    if args.run is None:
        args.run = default_run(args.case, shape)
    if not common.RUN_RE.match(args.run + "-1"):
        ap.error("--run must be letters and digits")
    common.ensure_state()
    if run_used(common.read_acks(), args.run):
        ap.error("acks.txt already holds run %s; pick another --run" % args.run)
    try:
        args.session, _ = common.find_inbox(args.session)
    except LookupError as e:
        ap.error(str(e))
    for i in range(1, args.tries + 1):
        row = one_try(args, shape, i)
        write_row(args.out, row)
        print(",".join(str(row[c]) for c in COLUMNS), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
