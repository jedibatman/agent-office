#!/usr/bin/env python3
"""scan.py: prints only the number of token hits.

Checks the branch's history (`git log -p origin/main..HEAD`) and every file
`git ls-files --cached --others --exclude-standard spikes/` lists (so not the
ignored state/ folder) against every token in state/tokens.txt.
"""

import subprocess
import sys
from pathlib import Path

import common


def git(root, *args):
    return subprocess.run(["git", *args], cwd=root, capture_output=True, check=True).stdout


def count_hits(tokens, root):
    tokens = [t.encode() for t in tokens if t]
    if not tokens:
        return 0
    blobs = [git(root, "log", "-p", "origin/main..HEAD")]
    listed = git(root, "ls-files", "-z", "--cached", "--others", "--exclude-standard", "spikes/")
    for rel in listed.split(b"\0"):
        if not rel:
            continue
        p = Path(root) / rel.decode()
        if p.is_file():
            blobs.append(p.read_bytes())
    return sum(blob.count(t) for blob in blobs for t in tokens)


def main():
    path = common.state_dir() / "tokens.txt"
    tokens = path.read_text().split() if path.exists() else []
    root = git(common.SPIKE_DIR, "rev-parse", "--show-toplevel").decode().strip()
    print(count_hits(tokens, root))
    return 0


if __name__ == "__main__":
    sys.exit(main())
