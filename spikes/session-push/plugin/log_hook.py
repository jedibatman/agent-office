#!/usr/bin/env python3
"""Spike hook: logs the event and records the session's inbox address.

Appends `<ms> <event> <session> <host session> tok=<sha8> sock=<sha8>` to
hooks.log, writes {socket, token, host_session_id, updated_ms} to
inbox/<session>.json and appends an unseen token to tokens.txt (both 0600).
The token itself goes only into those two files. Writes nothing when
state_path.txt is missing. Prints nothing; always exits 0 within 1 s.
"""

import hashlib
import json
import os
import select
import signal
import sys
import time
from pathlib import Path


def _bail(*_):
    os._exit(0)


def state_dir():
    here = Path(__file__).resolve().parent
    pointer = here / "state_path.txt"
    if not pointer.exists():
        return None  # not set up: write nothing
    return Path(pointer.read_text().strip())


def sha8(value):
    return hashlib.sha256(value.encode()).hexdigest()[:8] if value else "-"


def append(path, line):
    fd = os.open(path, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o600)
    try:
        os.write(fd, (line + "\n").encode())
    finally:
        os.close(fd)
    os.chmod(path, 0o600)


def write_secret(path, text):
    tmp = path.with_name(path.name + ".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    try:
        os.write(fd, text.encode())
    finally:
        os.close(fd)
    os.chmod(tmp, 0o600)
    os.replace(tmp, path)


def read_stdin(timeout=0.5):
    data = b""
    deadline = time.monotonic() + timeout
    fd = sys.stdin.fileno()
    while True:
        left = deadline - time.monotonic()
        if left <= 0:
            break
        ready, _, _ = select.select([fd], [], [], left)
        if not ready:
            break
        chunk = os.read(fd, 65536)
        if not chunk:
            break
        data += chunk
        try:
            return json.loads(data)
        except ValueError:
            continue
    try:
        return json.loads(data or b"{}")
    except ValueError:
        return {}


def run():
    now = int(time.time() * 1000)
    d = state_dir()
    if d is None:
        return
    payload = read_stdin()
    event = str(payload.get("hook_event_name") or "unknown").replace(" ", "_")
    session = str(payload.get("session_id") or "unknown").replace(" ", "_")
    host = os.environ.get("CLAUDE_CODE_HOST_SESSION_ID") or "-"
    sock = os.environ.get("CLAUDE_CODE_MESSAGING_SOCKET") or ""
    token = os.environ.get("CLAUDE_CODE_MESSAGING_TOKEN") or ""

    (d / "inbox").mkdir(parents=True, exist_ok=True)
    os.chmod(d, 0o700)
    append(d / "hooks.log", "%d %s %s %s tok=%s sock=%s"
           % (now, event, session, host, sha8(token), sha8(sock)))
    if session == "unknown" or "/" in session:
        return
    record = {"socket": sock or None, "token": token or None,
              "host_session_id": None if host == "-" else host, "updated_ms": now}
    write_secret(d / "inbox" / (session + ".json"), json.dumps(record, indent=2) + "\n")
    if token:
        tokens = d / "tokens.txt"
        seen = tokens.read_text().split() if tokens.exists() else []
        if token not in seen:
            append(tokens, token)


def main():
    signal.signal(signal.SIGALRM, _bail)
    signal.alarm(1)
    try:
        run()
    except Exception:
        pass
    os._exit(0)


if __name__ == "__main__":
    main()
