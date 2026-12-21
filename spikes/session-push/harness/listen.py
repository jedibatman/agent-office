#!/usr/bin/env python3
"""listen.py <socket>

Binds a Unix socket and appends every line it receives, with a timestamp and
connection number, to state/listen.log. It never replies. A value under any
"token" key, and any token in state/tokens.txt, is logged as its sha256 prefix.
"""

import argparse
import json
import os
import socket
import sys
import threading

import common

_lock = threading.Lock()


def mask(line, known_tokens):
    try:
        obj = json.loads(line)
    except ValueError:
        obj = None

    def walk(o):
        if isinstance(o, dict):
            return {k: ("<sha8:%s>" % common.sha8(str(v)) if k.lower() == "token" else walk(v))
                    for k, v in o.items()}
        if isinstance(o, list):
            return [walk(v) for v in o]
        return o

    if isinstance(obj, (dict, list)):
        line = json.dumps(walk(obj), separators=(",", ":"))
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
    with conn:
        while True:
            chunk = conn.recv(4096)
            if not chunk:
                break
            buf += chunk
            while b"\n" in buf:
                raw, buf = buf.split(b"\n", 1)
                line = mask(raw.decode("utf-8", "replace"), known_tokens())
                log("%d conn=%d line %s" % (common.now_ms(), n, line[:4000]))
    if buf:
        line = mask(buf.decode("utf-8", "replace"), known_tokens())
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
