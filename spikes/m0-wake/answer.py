#!/usr/bin/env python3
"""Throwaway M0 harness: an answer source with send/receive timestamps.

send <spool> <text>   write one JSON answer to <spool>/held/<id>.json, log "sent"
wait <spool>          block until an answer is held, print its id, exit 0 (no take)
take <spool>          print held answers as JSON lines, move them to taken/, log "received"
log  <spool>          print the log with per-answer latency
"""
import json, os, sys, time, uuid

def now_ms(): return int(time.time() * 1000)

def logline(spool, event, aid):
    with open(os.path.join(spool, "log.jsonl"), "a") as f:
        f.write(json.dumps({"event": event, "id": aid, "ms": now_ms()}) + "\n")

def dirs(spool):
    for d in ("held", "taken"): os.makedirs(os.path.join(spool, d), exist_ok=True)

def send(spool, text):
    dirs(spool); aid = uuid.uuid4().hex[:8]
    tmp = os.path.join(spool, f".{aid}.tmp")
    with open(tmp, "w") as f: json.dump({"id": aid, "text": text, "sent_ms": now_ms()}, f)
    os.rename(tmp, os.path.join(spool, "held", f"{aid}.json"))
    logline(spool, "sent", aid); print(aid)

def held(spool):
    return sorted(n for n in os.listdir(os.path.join(spool, "held")) if n.endswith(".json"))

def wait(spool):
    dirs(spool)
    while not held(spool): time.sleep(0.05)
    print(json.dumps({"held": len(held(spool))}))

def take(spool):
    dirs(spool)
    for n in held(spool):
        p = os.path.join(spool, "held", n)
        print(open(p).read())
        os.rename(p, os.path.join(spool, "taken", n))
        logline(spool, "received", n[:-5])

def show(spool):
    sent, out = {}, []
    for line in open(os.path.join(spool, "log.jsonl")):
        e = json.loads(line)
        if e["event"] == "sent": sent[e["id"]] = e["ms"]
        elif e["id"] in sent: out.append((e["id"], e["ms"] - sent[e["id"]]))
    for aid, ms in out: print(f"{aid} {ms} ms")
    print(f"delivered={len(out)} sent={len(sent)}")

if __name__ == "__main__":
    cmd, spool = sys.argv[1], sys.argv[2]
    {"send": lambda: send(spool, " ".join(sys.argv[3:]) or "ping"), "wait": lambda: wait(spool),
     "take": lambda: take(spool), "log": lambda: show(spool)}[cmd]()
