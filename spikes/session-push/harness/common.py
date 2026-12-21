"""Shared helpers for the session-push spike harness (standard library only).

State lives in spikes/session-push/state/ (git-ignored). SPIKE_STATE_DIR
overrides it, for the tests only.
"""

import hashlib
import json
import os
import re
import socket
import time
import uuid
from pathlib import Path

SPIKE_DIR = Path(__file__).resolve().parent.parent
RESULTS_DIR = SPIKE_DIR / "results"

# The placeholder format: the auth line, then the message as a plain text line.
DEFAULT_FORMAT = {"body": "text"}
FORMAT_KEYS = {"body", "text_key"}
BODIES = {"text", "json", "user-message"}
TEXT_KEY_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]{0,31}$")
# Key names that would claim an identity, a reply route or a permission class.
FORBIDDEN_TEXT_KEYS = {
    "type", "token", "auth", "from", "sender", "sender_name", "name",
    "reply", "reply_to", "replyto", "address", "socket", "permission",
    "permission_mode", "mode", "class", "bypass", "session", "session_id",
}
RUN_RE = re.compile(r"^[A-Za-z0-9]+-[0-9]+$")


def state_dir():
    override = os.environ.get("SPIKE_STATE_DIR")
    return Path(override) if override else SPIKE_DIR / "state"


def ensure_state():
    """Create the state folder (0700) and the placeholder format.json if absent."""
    d = state_dir()
    (d / "inbox").mkdir(parents=True, exist_ok=True)
    os.chmod(d, 0o700)
    fmt = d / "format.json"
    if not fmt.exists():
        fmt.write_text(json.dumps(DEFAULT_FORMAT, indent=2) + "\n")
    return d


def now_ms():
    return int(time.time() * 1000)


def sha8(value):
    if not value:
        return "-"
    return hashlib.sha256(value.encode()).hexdigest()[:8]


def short(session):
    return (session or "-")[:8]


def append_line(path, line, mode=0o600):
    fd = os.open(path, os.O_WRONLY | os.O_APPEND | os.O_CREAT, mode)
    try:
        os.write(fd, (line.rstrip("\n") + "\n").encode())
    finally:
        os.close(fd)
    os.chmod(path, mode)


def write_secret(path, text):
    """Write a file atomically with mode 0600."""
    path = Path(path)
    tmp = path.with_name(path.name + ".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    try:
        os.write(fd, text.encode())
    finally:
        os.close(fd)
    os.chmod(tmp, 0o600)
    os.replace(tmp, path)


# --- format.json ---------------------------------------------------------

class FormatError(ValueError):
    pass


def validate_format(fmt):
    if not isinstance(fmt, dict):
        raise FormatError("format.json must be an object")
    unknown = set(fmt) - FORMAT_KEYS
    if unknown:
        raise FormatError("format.json has unknown keys: " + ", ".join(sorted(unknown)))
    body = fmt.get("body")
    if body not in BODIES:
        raise FormatError('format.json "body" must be "text", "json" or "user-message"')
    if body in ("text", "user-message"):
        if "text_key" in fmt:
            raise FormatError('"text_key" is only allowed with "body": "json"')
    else:
        key = fmt.get("text_key")
        if not isinstance(key, str) or not TEXT_KEY_RE.match(key):
            raise FormatError('"text_key" must be a short identifier')
        if key.lower() in FORBIDDEN_TEXT_KEYS:
            raise FormatError('"text_key" may not be "%s"' % key)
    return fmt


def load_format():
    path = state_dir() / "format.json"
    if not path.exists():
        return dict(DEFAULT_FORMAT)
    return validate_format(json.loads(path.read_text()))


def render(token, text, fmt):
    """The bytes push.py sends: the auth line, then the message. Nothing else."""
    validate_format(fmt)
    auth = json.dumps({"type": "auth", "token": token}, separators=(",", ":"))
    if fmt["body"] == "text":
        if "\n" in text:
            raise ValueError("message text must be one line")
        body = text
    elif fmt["body"] == "user-message":
        # The shape U0b captured, structural fields only: no "from",
        # "config_dir_id" or "priority" (see results/notes.md, Format).
        body = json.dumps({"msgV": 1, "msg_id": str(uuid.uuid4()), "type": "user",
                           "message": {"role": "user", "content": text}},
                          separators=(",", ":"))
    else:
        body = json.dumps({fmt["text_key"]: text}, separators=(",", ":"))
    return (auth + "\n" + body + "\n").encode()


def message_text(run_n):
    if not RUN_RE.match(run_n):
        raise ValueError("run-n must look like u2-1")
    return "ring " + run_n


# --- sending -------------------------------------------------------------

def scrub(text, *secrets):
    for s in secrets:
        if s:
            text = text.replace(s, "<token>")
    return text


def send(sock_path, token, payload, reply_wait=2.0):
    """Connect, send, read any reply for up to reply_wait seconds, close.

    Returns a token-free dict: sent_ms, done_ms, error, reply (truncated repr).
    """
    result = {"start_ms": now_ms(), "sent_ms": None, "done_ms": None,
              "error": None, "reply": ""}
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    try:
        s.settimeout(2.0)
        s.connect(sock_path)
        result["sent_ms"] = now_ms()
        s.sendall(payload)
        try:
            s.shutdown(socket.SHUT_WR)
        except OSError:
            pass
        reply = b""
        deadline = time.monotonic() + reply_wait
        while reply_wait > 0 and len(reply) < 4096:
            left = deadline - time.monotonic()
            if left <= 0:
                break
            s.settimeout(left)
            try:
                chunk = s.recv(4096)
            except socket.timeout:
                break
            if not chunk:
                break
            reply += chunk
        result["reply"] = scrub(repr(reply), token)[:300]
    except OSError as e:
        result["error"] = scrub("%s: %s" % (type(e).__name__, e), token)
    finally:
        s.close()
        result["done_ms"] = now_ms()
    return result


def log_push(entry, token=None):
    ensure_state()
    line = scrub(json.dumps(entry, sort_keys=True), token)
    append_line(state_dir() / "push.log", line)


# --- inbox ---------------------------------------------------------------

def find_inbox(session):
    """Return (full session id, inbox dict) for a full id or a unique prefix."""
    inbox = state_dir() / "inbox"
    exact = inbox / (session + ".json")
    if exact.exists():
        return session, json.loads(exact.read_text())
    matches = sorted(p for p in inbox.glob(session + "*.json"))
    if len(matches) != 1:
        raise LookupError("no unique inbox for session %s (%d matches)"
                          % (short(session), len(matches)))
    return matches[0].stem, json.loads(matches[0].read_text())


# --- hooks.log and acks.txt ---------------------------------------------

def read_hooks(path=None):
    """Parse hooks.log lines: <ms> <event> <session> <host> <sha8> [sock=<sha8>]."""
    path = path or state_dir() / "hooks.log"
    out = []
    if not Path(path).exists():
        return out
    for line in Path(path).read_text().splitlines():
        parts = line.split()
        if len(parts) < 3 or not parts[0].isdigit():
            continue
        out.append({"ms": int(parts[0]), "event": parts[1], "session": parts[2]})
    return out


def read_acks(path=None):
    path = path or state_dir() / "acks.txt"
    out = []
    if not Path(path).exists():
        return out
    for line in Path(path).read_text().splitlines():
        parts = line.split()
        if len(parts) == 3 and parts[2].isdigit():
            out.append({"session": parts[0], "run_n": parts[1], "ms": int(parts[2])})
    return out
