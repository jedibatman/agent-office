"""Tests for the session-push spike harness and hook script.

Run: python3 -m unittest discover -s spikes/session-push/harness -v

Every subprocess gets a temp SPIKE_STATE_DIR and fake messaging variables, so
no test touches the real state folder or a real session's socket.
"""

import csv
import json
import os
import re
import secrets
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

HARNESS = Path(__file__).resolve().parent
SPIKE = HARNESS.parent
PLUGIN = SPIKE / "plugin"
sys.path.insert(0, str(HARNESS))

import common  # noqa: E402
import listen  # noqa: E402
import tries  # noqa: E402

SCRUBBED_VARS = ("CLAUDE_CODE_MESSAGING_SOCKET", "CLAUDE_CODE_MESSAGING_TOKEN",
                 "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_HOST_SESSION_ID")


def dummy_token():
    return "dummy-" + secrets.token_hex(16)


class StateCase(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="sp"))
        self.state = self.tmp / "state"
        self.env = {k: v for k, v in os.environ.items() if k not in SCRUBBED_VARS}
        self.env["SPIKE_STATE_DIR"] = str(self.state)
        self.env["PYTHONDONTWRITEBYTECODE"] = "1"
        self._old_state = os.environ.get("SPIKE_STATE_DIR")
        os.environ["SPIKE_STATE_DIR"] = str(self.state)
        common.ensure_state()
        self.procs = []

    def tearDown(self):
        for p in self.procs:
            p.terminate()
            p.wait(timeout=5)
        if self._old_state is None:
            os.environ.pop("SPIKE_STATE_DIR", None)
        else:
            os.environ["SPIKE_STATE_DIR"] = self._old_state
        shutil.rmtree(self.tmp, ignore_errors=True)

    def py(self, script, *args, **kw):
        return subprocess.run([sys.executable, str(script), *args], env=kw.pop("env", self.env),
                              capture_output=True, text=True, timeout=30, **kw)

    def start_listener(self):
        sock = str(self.tmp / "l.sock")
        p = subprocess.Popen([sys.executable, str(HARNESS / "listen.py"), sock], env=self.env,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.procs.append(p)
        for _ in range(100):
            if os.path.exists(sock):
                break
            time.sleep(0.05)
        self.assertTrue(os.path.exists(sock), "listen.py did not bind")
        return sock

    def wait_for(self, path, text, timeout=10):
        deadline = time.time() + timeout
        while time.time() < deadline:
            if path.exists() and text in path.read_text():
                return path.read_text()
            time.sleep(0.05)
        self.fail("%s never showed %r" % (path.name, text))

    def write_inbox(self, session, sock, token):
        common.write_secret(self.state / "inbox" / (session + ".json"),
                            json.dumps({"socket": sock, "token": token,
                                        "host_session_id": "local_x", "updated_ms": 1}))


class FormatTests(unittest.TestCase):
    def test_placeholder_is_plain_text(self):
        self.assertEqual(common.validate_format(dict(common.DEFAULT_FORMAT)), {"body": "text"})

    def test_rejects_unknown_keys(self):
        for extra in ({"sender": "x"}, {"reply_to": "/tmp/s"}, {"permission": "bypass"},
                      {"fields": {"a": 1}}):
            with self.assertRaises(common.FormatError):
                common.validate_format(dict({"body": "text"}, **extra))

    def test_rejects_bad_body_and_keys(self):
        bad = [{"body": "xml"}, {}, {"body": "text", "text_key": "text"},
               {"body": "json"}, {"body": "json", "text_key": "sender"},
               {"body": "json", "text_key": "type"}, {"body": "json", "text_key": "a b"}]
        for fmt in bad:
            with self.assertRaises(common.FormatError, msg=fmt):
                common.validate_format(fmt)

    def test_render_text_is_auth_plus_text_only(self):
        lines = common.render("T", "ring u2-1", {"body": "text"}).decode().split("\n")
        self.assertEqual(lines, ['{"type":"auth","token":"T"}', "ring u2-1", ""])

    def test_render_json_has_one_field(self):
        lines = common.render("T", "ring u2-1", {"body": "json", "text_key": "content"}) \
            .decode().split("\n")
        self.assertEqual(json.loads(lines[0]), {"type": "auth", "token": "T"})
        self.assertEqual(json.loads(lines[1]), {"content": "ring u2-1"})
        self.assertEqual(lines[2:], [""])


class PushTests(StateCase):
    def test_push_sends_auth_and_text_and_never_logs_token(self):
        sock = self.start_listener()
        token = dummy_token()
        self.write_inbox("sess-push-0001", sock, token)
        r = self.py(HARNESS / "push.py", "sess-push", "u2-1")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotIn(token, r.stdout)
        listen = self.wait_for(self.state / "listen.log", "close")
        lines = [l for l in listen.splitlines() if " line " in l]
        self.assertEqual(len(lines), 2)
        # First line: keys kept, every value masked.
        self.assertIn('{"type":"<sha8:%s>","token":"<sha8:%s>"}'
                      % (common.sha8("auth"), common.sha8(token)), lines[0])
        self.assertTrue(lines[1].endswith(" line ring u2-1"))
        self.assertNotIn(token, listen)
        push_log = (self.state / "push.log").read_text()
        self.assertNotIn(token, push_log)
        entry = json.loads(push_log.splitlines()[-1])
        self.assertIsNone(entry["error"])
        self.assertIsInstance(entry["sent_ms"], int)
        self.assertEqual(entry["session"], "sess-pus")

    def test_push_error_is_logged_without_token(self):
        token = dummy_token()
        self.write_inbox("sess-gone-0001", str(self.tmp / "missing.sock"), token)
        r = self.py(HARNESS / "push.py", "sess-gone-0001", "u7-1")
        self.assertEqual(r.returncode, 1)
        push_log = (self.state / "push.log").read_text()
        self.assertNotIn(token, push_log + r.stdout + r.stderr)
        self.assertTrue(json.loads(push_log.splitlines()[-1])["error"])

    def test_push_rejects_format_with_extra_field(self):
        sock = self.start_listener()
        self.write_inbox("sess-fmt-0001", sock, dummy_token())
        (self.state / "format.json").write_text('{"body": "text", "sender": "agent-office"}')
        r = self.py(HARNESS / "push.py", "sess-fmt-0001", "u2-1")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("unknown keys", r.stderr)

    def test_push_lingers(self):
        sock = self.start_listener()
        self.write_inbox("sess-linger-01", sock, dummy_token())
        t0 = time.time()
        r = self.py(HARNESS / "push.py", "sess-linger-01", "u2-2", "--linger", "1.5",
                    "--reply-wait", "0")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertGreaterEqual(time.time() - t0, 1.4)


class SelfPostTests(StateCase):
    def test_self_post_returns_at_once_then_posts(self):
        sock = self.start_listener()
        token = dummy_token()
        env = dict(self.env, CLAUDE_CODE_MESSAGING_SOCKET=sock,
                   CLAUDE_CODE_MESSAGING_TOKEN=token)
        t0 = time.time()
        r = self.py(HARNESS / "self_post.py", "u0-1", "--delay", "0.3", env=env)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertLess(time.time() - t0, 2)
        listen = self.wait_for(self.state / "listen.log", "ring u0-1")
        self.assertNotIn(token, listen)
        push_log = self.wait_for(self.state / "push.log", "self_post")
        self.assertNotIn(token, push_log)


class AckTests(StateCase):
    def test_ack_appends_session_run_and_time(self):
        env = dict(self.env, CLAUDE_CODE_SESSION_ID="sess-ack-0001")
        r = self.py(HARNESS / "ack.py", "u2-3", env=env)
        self.assertEqual(r.returncode, 0, r.stderr)
        acks = common.read_acks()
        self.assertEqual([(a["session"], a["run_n"]) for a in acks], [("sess-ack-0001", "u2-3")])


class ScanTests(StateCase):
    def test_counts_token_in_unignored_file(self):
        token = dummy_token()
        common.append_line(self.state / "tokens.txt", token)
        self.assertEqual(self.py(HARNESS / "scan.py").stdout.strip(), "0")
        probe = SPIKE / ("scan-probe-%s.txt" % secrets.token_hex(4))
        try:
            probe.write_text("leak " + token + "\n")
            self.assertEqual(self.py(HARNESS / "scan.py").stdout.strip(), "1")
        finally:
            probe.unlink(missing_ok=True)
        self.assertEqual(self.py(HARNESS / "scan.py").stdout.strip(), "0")

    def test_no_tokens_prints_zero(self):
        r = self.py(HARNESS / "scan.py")
        self.assertEqual(r.stdout.strip(), "0")


class ClassifyTests(unittest.TestCase):
    S = "aaaa1111-full-session"

    def hooks(self):
        return [
            {"ms": 1000, "event": "SessionStart", "session": self.S},
            {"ms": 2000, "event": "Stop", "session": self.S},
            {"ms": 2500, "event": "Stop", "session": "bbbb2222-other"},
            {"ms": 5300, "event": "UserPromptSubmit", "session": self.S},
            {"ms": 5400, "event": "PreToolUse", "session": self.S},
            {"ms": 9000, "event": "Stop", "session": self.S},
        ]

    def test_turn_and_ack(self):
        h = self.hooks()
        self.assertEqual(tries.find_turn(h, self.S, 5000), 300)
        self.assertIsNone(tries.find_turn(h, self.S, 9000))
        self.assertIsNone(tries.find_turn(h, "aaaa1111", 5000))  # exact ids only
        acks = [{"session": self.S, "run_n": "u2e-1", "ms": 6100},
                {"session": self.S, "run_n": "u2e-2", "ms": 7000}]
        self.assertEqual(tries.find_ack(acks, self.S, "u2e-1", 5000), 1100)
        self.assertIsNone(tries.find_ack(acks, "bbbb2222-other", "u2e-1", 5000))

    def test_old_ack_is_not_this_runs(self):
        acks = [{"session": self.S, "run_n": "u2e-1", "ms": 1000}]
        self.assertIsNone(tries.find_ack(acks, self.S, "u2e-1", 5000))
        acks.append({"session": self.S, "run_n": "u2e-1", "ms": 5000})
        self.assertEqual(tries.find_ack(acks, self.S, "u2e-1", 5000), 0)

    def test_run_labels(self):
        acks = [{"session": self.S, "run_n": "u2e-1", "ms": 1000}]
        self.assertTrue(tries.run_used(acks, "u2e"))
        self.assertFalse(tries.run_used(acks, "u2"))
        self.assertFalse(tries.run_used(acks, "u2e1"))
        label = tries.default_run("u2", "exit")
        self.assertRegex(label, r"^u2e[0-9]{6}$")
        self.assertTrue(common.RUN_RE.match(label + "-1"))

    def test_idle_since(self):
        h = self.hooks()
        self.assertEqual(tries.idle_since(h, self.S), 9000)
        self.assertIsNone(tries.idle_since(h[:5], self.S))
        self.assertEqual(tries.idle_since(h[:1], self.S), 1000)

    def test_classify(self):
        c = tries.classify
        self.assertEqual(c(False, None, None, 10000, 5000), "send-error")
        self.assertEqual(c(True, None, None, 10000, 5000), "no-wake")
        self.assertEqual(c(True, 12000, 15000, 10000, 5000), "no-wake")
        self.assertEqual(c(True, 7000, 9000, 10000, 5000), "woke-slow")
        self.assertEqual(c(True, 7000, None, 10000, 5000), "woke-slow")
        self.assertEqual(c(True, 300, None, 10000, 5000), "woke-no-ack")
        self.assertEqual(c(True, 300, 1100, 10000, 5000), "woke+acked")
        self.assertEqual(c(True, 5000, 6000, 10000, 5000), "woke+acked")

    def test_hooks_log_parsing(self):
        tmp = Path(tempfile.mkdtemp(prefix="sp"))
        try:
            p = tmp / "hooks.log"
            p.write_text("2000 Stop %s local_x tok=abcd1234 sock=ef567890\nnoise\n" % self.S)
            self.assertEqual(common.read_hooks(p),
                             [{"ms": 2000, "event": "Stop", "session": self.S}])
        finally:
            shutil.rmtree(tmp)


class DryRunTests(StateCase):
    """Task 1.1's dry run: listen.py receives one push from tries.py."""

    def test_dry_run_writes_one_row(self):
        # The committed results/dry-run.csv is rewritten only on request.
        if os.environ.get("SPIKE_WRITE_RESULTS") == "1":
            out = SPIKE / "results" / "dry-run.csv"
        else:
            out = self.state / "dry-run.csv"
        out.unlink(missing_ok=True)
        sock = self.start_listener()
        session = "dryrun00-0000-0000-0000-000000000000"
        self.write_inbox(session, sock, dummy_token())
        hooks = self.state / "hooks.log"
        common.append_line(hooks, "%d Stop %s - tok=- sock=-" % (common.now_ms() - 4000, session))
        proc = subprocess.Popen(
            [sys.executable, str(HARNESS / "tries.py"), "--session", session[:8],
             "--case", "dry", "--tries", "1", "--idle", "3", "--timeout", "5",
             "--ack-timeout", "5", "--gate-timeout", "10", "--out", str(out),
             "--receiver-mode", "listen", "--sender-mode", "harness"],
            env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.procs.append(proc)
        listen_log = self.wait_for(self.state / "listen.log", "ring drye")
        run_n = re.search(r"ring (drye[0-9]{6}-1)", listen_log).group(1)
        # The hand-written hook line and ack a woken session would produce.
        common.append_line(hooks, "%d UserPromptSubmit %s - tok=- sock=-"
                           % (common.now_ms(), session))
        common.append_line(self.state / "acks.txt", "%s %s %d" % (session, run_n, common.now_ms()))
        stdout, stderr = proc.communicate(timeout=30)
        self.assertEqual(proc.returncode, 0, stderr)
        with out.open() as f:
            rows = list(csv.DictReader(f))
        self.assertEqual(len(rows), 1)
        row = rows[0]
        self.assertEqual(list(row), tries.COLUMNS)
        self.assertEqual(row["outcome"], "woke+acked")
        self.assertEqual((row["case"], row["shape"], row["try"]), ("dry", "exit", "1"))
        self.assertLessEqual(int(row["turn_ms"]), int(row["ack_ms"]))
        self.assertNotIn(session, out.read_text())

    def test_refuses_a_run_label_acks_already_hold(self):
        session = "reuse000-0000-0000-0000-000000000000"
        self.write_inbox(session, str(self.tmp / "none.sock"), dummy_token())
        common.append_line(self.state / "acks.txt", "%s u2e-1 %d" % (session, common.now_ms()))
        r = self.py(HARNESS / "tries.py", "--session", session, "--case", "u2", "--run", "u2e",
                    "--tries", "1", "--gate-timeout", "1", "--out", str(self.state / "x.csv"))
        self.assertEqual(r.returncode, 2)
        self.assertIn("already holds run u2e", r.stderr)
        self.assertFalse((self.state / "x.csv").exists())
        self.assertFalse((self.state / "push.log").exists())

    def test_refuses_an_unknown_session(self):
        r = self.py(HARNESS / "tries.py", "--session", "nobody", "--case", "u2",
                    "--out", str(self.state / "x.csv"))
        self.assertEqual(r.returncode, 2)
        self.assertIn("no unique inbox", r.stderr)


class ListenMaskTests(unittest.TestCase):
    def test_masks_secret_keys(self):
        line = json.dumps({"type": "msg", "text": "ring u2-1", "Auth": "a", "api_key": "k",
                           "nested": {"password": "p", "sessionToken": "t", "x": 1}})
        out = json.loads(listen.mask(line, []))
        self.assertEqual((out["type"], out["text"], out["nested"]["x"]), ("msg", "ring u2-1", 1))
        for v in (out["Auth"], out["api_key"], out["nested"]["password"],
                  out["nested"]["sessionToken"]):
            self.assertTrue(v.startswith("<sha8:"), v)

    def test_first_line_masks_every_value(self):
        out = json.loads(listen.mask('{"type":"auth","who":"me","n":3}', [], first=True))
        self.assertEqual(set(out), {"type", "who", "n"})
        self.assertTrue(all(v.startswith("<sha8:") for v in out.values()))
        plain = listen.mask("hello there", [], first=True)
        self.assertNotIn("hello", plain)
        self.assertEqual(listen.mask("ring u2-1", []), "ring u2-1")

    def test_known_tokens_are_masked(self):
        t = dummy_token()
        self.assertNotIn(t, listen.mask("raw " + t, [t]))


class LogHookTests(StateCase):
    def setUp(self):
        super().setUp()
        self.plugin = self.tmp / "plugin"
        shutil.copytree(PLUGIN, self.plugin, ignore=shutil.ignore_patterns("state_path.txt"))
        (self.plugin / "state_path.txt").write_text(str(self.state) + "\n")

    def hook(self, payload, **env):
        e = dict(self.env, **env)
        t0 = time.time()
        r = subprocess.run([sys.executable, str(self.plugin / "log_hook.py")], input=payload,
                           env=e, capture_output=True, text=True, timeout=10)
        return r, time.time() - t0

    def test_writes_inbox_and_tokens_0600_and_prints_nothing(self):
        token = dummy_token()
        env = {"CLAUDE_CODE_MESSAGING_SOCKET": "/tmp/fake-inbox.sock",
               "CLAUDE_CODE_MESSAGING_TOKEN": token,
               "CLAUDE_CODE_HOST_SESSION_ID": "local_fake"}
        payload = json.dumps({"session_id": "sess-hook-0001", "hook_event_name": "Stop"})
        for _ in range(2):
            r, took = self.hook(payload, **env)
            self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
            self.assertLess(took, 1.5)
        inbox = self.state / "inbox" / "sess-hook-0001.json"
        self.assertEqual(stat.S_IMODE(inbox.stat().st_mode), 0o600)
        rec = json.loads(inbox.read_text())
        self.assertEqual(set(rec), {"socket", "token", "host_session_id", "updated_ms"})
        self.assertEqual((rec["socket"], rec["token"], rec["host_session_id"]),
                         ("/tmp/fake-inbox.sock", token, "local_fake"))
        tokens = self.state / "tokens.txt"
        self.assertEqual(stat.S_IMODE(tokens.stat().st_mode), 0o600)
        self.assertEqual(tokens.read_text().split(), [token])
        log = (self.state / "hooks.log").read_text()
        self.assertNotIn(token, log)
        self.assertIn("Stop sess-hook-0001 local_fake tok=%s" % common.sha8(token), log)

    def test_bad_stdin_still_exits_zero_silently(self):
        r, took = self.hook("not json")
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
        self.assertLess(took, 1.5)

    def test_missing_state_path_writes_nothing(self):
        (self.plugin / "state_path.txt").unlink()
        before = sorted(p.name for p in self.state.iterdir())
        r, _ = self.hook(json.dumps({"session_id": "s1", "hook_event_name": "Stop"}),
                         CLAUDE_CODE_MESSAGING_TOKEN=dummy_token())
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
        self.assertEqual(sorted(p.name for p in self.state.iterdir()), before)
        self.assertFalse((self.tmp / "state" / "hooks.log").exists())
        self.assertEqual(sorted(p.name for p in self.tmp.iterdir()), ["plugin", "state"])

    def test_unwritable_state_still_exits_zero_silently(self):
        (self.plugin / "state_path.txt").write_text("/dev/null/nope\n")
        r, _ = self.hook(json.dumps({"session_id": "s", "hook_event_name": "Stop"}))
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))



class UserMessageFormatTest(unittest.TestCase):
    def test_user_message_has_only_structural_fields(self):
        out = common.render("T0K", "ring x-1", {"body": "user-message"}).decode().splitlines()
        self.assertEqual(json.loads(out[0]), {"type": "auth", "token": "T0K"})
        msg = json.loads(out[1])
        self.assertEqual(set(msg), {"msgV", "msg_id", "type", "message"})
        self.assertEqual(msg["message"], {"role": "user", "content": "ring x-1"})
        self.assertEqual(len(out), 2)

    def test_user_message_rejects_text_key(self):
        with self.assertRaises(common.FormatError):
            common.validate_format({"body": "user-message", "text_key": "x"})

if __name__ == "__main__":
    unittest.main()
