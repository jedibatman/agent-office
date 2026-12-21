#!/usr/bin/env python3
"""listen.py <socket>

Binds a Unix socket and appends every line it receives, with a timestamp and
connection number, to state/listen.log. It never replies. A value under a key
like token, secret, auth, key or pass, every value on a connection's first
line, and any token in state/tokens.txt are logged as sha256 prefixes.
"""

import argparse
import json
import os
import re
import socket
import sys
import threading

import common

_lock = threading.Lock()
SECRET_KEY = re.compile(r"(?i)token|secret|auth|key|pass")


def hide(v):
    return "<sha8:%s>" % common.sha8(v if isinstance(v, str) else json.dumps(v))


def mask(line, known_tokens, first=False):
    """Mask values under secret-looking keys; on a connection's first line, every value."""
    try:
        obj = json.loads(line)
    except ValueError:
        obj = None

    def walk(o):
        if isinstance(o, dict):
            return {k: (hide(v) if SECRET_KEY.search(k) else walk(v)) for k, v in o.items()}
        if isinstance(o, list):
            return [walk(v) for v in o]
        return hide(o) if first else o

    if isinstance(obj, (dict, list)):
        line = json.dumps(walk(obj), separators=(",", ":"))
    elif first:
        line = "%s (not JSON, %d chars)" % (hide(line), len(line))
    for t in known_tokens:
        if t:
            line = line.replace(t, "<sha8:%s>" % common.sha8(t))
    return line


def known_tokens():
    p = common.state_dir() / "tokens.txt"
    return [t for t in p.read_text().split() if t] if p.exists() else []


def log(text):
    with _lock:
        common.append_line(common.state_dir() / "listen.log", text)


def handle(conn, n):
    log("%d conn=%d open" % (common.now_ms(), n))
    buf = b""
    first = True
    with conn:
        while True:
            chunk = conn.recv(4096)
            if not chunk:
                break
            buf += chunk
            while b"\n" in buf:
                raw, buf = buf.split(b"\n", 1)
                line = mask(raw.decode("utf-8", "replace"), known_tokens(), first)
                first = False
                log("%d conn=%d line %s" % (common.now_ms(), n, line[:4000]))
    if buf:
        line = mask(buf.decode("utf-8", "replace"), known_tokens(), first)
        log("%d conn=%d partial %s" % (common.now_ms(), n, line[:4000]))
    log("%d conn=%d close" % (common.now_ms(), n))


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("socket")
    args = ap.parse_args(argv)
    common.ensure_state()
    if os.path.exists(args.socket):
        os.unlink(args.socket)
    srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    srv.bind(args.socket)
    os.chmod(args.socket, 0o600)
    srv.listen(16)
    log("%d listening pid=%d" % (common.now_ms(), os.getpid()))
    n = 0
    try:
        while True:
            conn, _ = srv.accept()
            n += 1
            threading.Thread(target=handle, args=(conn, n), daemon=True).start()
    except KeyboardInterrupt:
        pass
    finally:
        srv.close()
        if os.path.exists(args.socket):
            os.unlink(args.socket)
    return 0


if __name__ == "__main__":
    sys.exit(main())
