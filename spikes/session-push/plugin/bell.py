#!/usr/bin/env python3
"""Spike monitor: logs that it started (pid, parent pid, session id), then sleeps.

Prints nothing, so it never raises a notification.
"""

import os
import time
from pathlib import Path


def state_dir():
    here = Path(__file__).resolve().parent
    pointer = here / "state_path.txt"
    if pointer.exists():
        return Path(pointer.read_text().strip())
    return here.parent / "state"  # local testing only


def main():
    try:
        d = state_dir()
        d.mkdir(parents=True, exist_ok=True)
        line = "%d start pid=%d ppid=%d session=%s host=%s\n" % (
            int(time.time() * 1000), os.getpid(), os.getppid(),
            os.environ.get("CLAUDE_CODE_SESSION_ID") or "-",
            os.environ.get("CLAUDE_CODE_HOST_SESSION_ID") or "-")
        fd = os.open(d / "monitor-env.log", os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o600)
        try:
            os.write(fd, line.encode())
        finally:
            os.close(fd)
    except Exception:
        pass
    while True:
        time.sleep(3600)


if __name__ == "__main__":
    main()
