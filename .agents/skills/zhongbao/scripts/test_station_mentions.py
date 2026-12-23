"""station_mentions.py 单元测试。"""

import argparse
import io
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

import station_mentions as sm


class MentionMatchTests(unittest.TestCase):
    def test_case_and_boundaries(self):
        self.assertTrue(sm.has_mention("@HOTXIANG 请看一下", "HOTXIANG"))
        self.assertTrue(sm.has_mention("ping @hotxiang，这里有回归", "HOTXIANG"))
        self.assertTrue(sm.has_mention("(@HOTXIANG) 补充复现步骤", "HOTXIANG"))
        self.assertFalse(sm.has_mention("@HOTXIANG2 你好", "HOTXIANG"))
        self.assertFalse(sm.has_mention("mail foo@HOTXIANG.example", "HOTXIANG"))
        self.assertFalse(sm.has_mention("没有提及", "HOTXIANG"))

    def test_strips_fenced_code_and_blockquotes(self):
        text = "```text\n@HOTXIANG inside code\n```\n> @HOTXIANG quoted line\n普通正文"
        self.assertFalse(sm.has_mention(text, "HOTXIANG"))
        mixed = "> @HOTXIANG old quote\n@HOTXIANG 真正新提及"
        self.assertTrue(sm.has_mention(mixed, "HOTXIANG"))


class CollectAndClassifyTests(unittest.TestCase):
    def test_four_sources_skip_self_and_classify_buckets(self):
        def fake_api(endpoint):
            base = endpoint.split("?")[0]
            if base.endswith("/issues/comments"):
                return [
                    {"id": 10, "issue_url": "https://api.example/issues/1", "user": {"login": "alice"},
                     "body": "@HOTXIANG old ping", "created_at": "2026-12-23T01:00:00Z", "html_url": "u1"},
                    {"id": 11, "issue_url": "https://api.example/issues/1", "user": {"login": "alice"},
                     "body": "@HOTXIANG new ping", "created_at": "2026-12-23T05:00:00Z", "html_url": "u2"},
                    {"id": 12, "issue_url": "https://api.example/issues/2", "user": {"login": "HOTXIANG"},
                     "body": "@HOTXIANG self note", "created_at": "2026-12-23T06:00:00Z", "html_url": "u3"},
                ]
            if base.endswith("/issues"):
                return [
                    {"number": 2, "title": "PR title", "state": "open", "labels": [{"name": "blocked"}],
                     "pull_request": {}, "user": {"login": "bob"}, "body": "cc @HOTXIANG",
                     "created_at": "2026-12-23T02:00:00Z", "html_url": "pr2"},
                    {"number": 3, "title": "Escalated", "state": "open", "labels": [],
                     "user": {"login": "carol"}, "body": "@HOTXIANG can we take over?",
                     "created_at": "2026-12-23T02:10:00Z", "html_url": "i3"},
                    {"number": 4, "title": "Queued", "state": "open", "labels": [],
                     "user": {"login": "dave"}, "body": "@HOTXIANG please fix",
                     "created_at": "2026-12-23T02:20:00Z", "html_url": "i4"},
                    {"number": 5, "title": "Done", "state": "closed", "labels": [],
                     "user": {"login": "eve"}, "body": "@HOTXIANG thanks",
                     "created_at": "2026-12-23T02:30:00Z", "html_url": "i5"},
                ]
            if base.endswith("/pulls/comments"):
                return [
                    {"id": 20, "pull_request_url": "https://api.example/pulls/6", "user": {"login": "frank"},
                     "body": "@HOTXIANG inline note", "created_at": "2026-12-23T03:00:00Z", "html_url": "rc20"},
                ]
            if base.endswith("/notifications"):
                return [
                    {"reason": "mention", "subject": {"type": "PullRequest", "url": "https://api.example/pulls/7"}},
                ]
            if base.endswith("/pulls/7/reviews"):
                return [
                    {"id": 30, "user": {"login": "grace"}, "body": "@HOTXIANG review body",
                     "submitted_at": "2026-12-23T04:00:00Z", "html_url": "rv30"},
                ]
            if base.endswith("/issues/1"):
                return {"number": 1, "title": "Issue 1", "state": "open", "labels": [],
                        "html_url": "i1"}
            if base.endswith("/issues/6"):
                return {"number": 6, "title": "Inline PR", "state": "open", "labels": [],
                        "pull_request": {}, "html_url": "pr6"}
            if base.endswith("/issues/7"):
                return {"number": 7, "title": "Review PR", "state": "open", "labels": [],
                        "pull_request": {}, "html_url": "pr7"}
            if base.endswith("/issues/1/comments"):
                return [{"id": 99, "user": {"login": "HOTXIANG"}, "created_at": "2026-12-23T03:30:00Z"}]
            return []

        with mock.patch.object(sm, "api_json", side_effect=fake_api):
            mentions, cache = sm.collect_mentions("org/repo", "HOTXIANG", "2026-12-23T00:00:00Z", 2)
            handled = {
                "body:3": {"status": "escalated", "note": "wait user", "handled_at": "2026-12-23T03:00:00Z"},
                "body:4": {"status": "queued", "note": "priority", "handled_at": "2026-12-23T03:00:00Z"},
                "body:5": {"status": "ignored", "note": "fyi", "handled_at": "2026-12-23T03:00:00Z"},
            }
            res = sm.classify_mentions("org/repo", "HOTXIANG", mentions, cache, handled, 2)

        self.assertEqual([m["mention_key"] for m in res["already_replied"]], ["comment:10"])
        self.assertEqual(
            [m["mention_key"] for m in res["pending_mentions"]],
            ["body:2", "review_comment:20", "review:30", "comment:11"],
        )
        self.assertEqual([m["mention_key"] for m in res["escalated_mentions"]], ["body:3"])
        self.assertEqual([m["mention_key"] for m in res["queued_mentions"]], ["body:4"])
        self.assertEqual(res["handled_count"], 1)


class AckAndReplyTests(unittest.TestCase):
    def _reply_args(self, state, **overrides):
        base = dict(mention_key="comment:1", issue=10, body="已收到，马上排查", body_file=None,
                    status="replied", note="test", force=False, dry_run=False, state=str(state), self_login="HOTXIANG")
        base.update(overrides)
        return argparse.Namespace(**base)

    def test_ack_and_reply_dry_run_and_duplicate_block(self):
        with tempfile.TemporaryDirectory() as tmp:
            state = Path(tmp) / "mentions.json"
            ok = subprocess.CompletedProcess([], 0, "", "")
            with mock.patch.object(sm, "repo_name", return_value="org/repo"), \
                 mock.patch.object(sm, "repo_root", return_value=Path(tmp)), \
                 mock.patch.object(sm, "run_cmd", return_value=ok) as m_run:
                buf = io.StringIO()
                with mock.patch("sys.stdout", buf):
                    sm.cmd_reply(self._reply_args(state, dry_run=True))
                self.assertTrue(json.loads(buf.getvalue())["dry_run"])
                self.assertFalse(state.exists())
                m_run.assert_not_called()

                ack_args = argparse.Namespace(mention_key="comment:1", status="replied", issue=10,
                                              note="done", reply_url="https://example/c1",
                                              state=str(state), self_login="HOTXIANG")
                with mock.patch("sys.stdout", io.StringIO()):
                    sm.cmd_ack(ack_args)
                with self.assertRaises(SystemExit):
                    sm.cmd_reply(self._reply_args(state))

    def test_reply_aborts_on_name_check_failure_and_allows_force(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            checker = root / "tools" / "check_names.py"
            checker.parent.mkdir(parents=True)
            checker.write_text("# stub\n", encoding="utf-8")
            state = root / "mentions.json"

            def fail_check(*args, **kwargs):
                return subprocess.CompletedProcess(args, 1, "", "bad name")

            with mock.patch.object(sm, "repo_name", return_value="org/repo"), \
                 mock.patch.object(sm, "repo_root", return_value=root), \
                 mock.patch.object(sm, "run_cmd", side_effect=fail_check):
                with self.assertRaises(SystemExit):
                    sm.cmd_reply(self._reply_args(state))
            self.assertFalse(state.exists())

            def ok_run(*args, **kwargs):
                return subprocess.CompletedProcess(args, 0, "https://example/c2\n", "")

            with mock.patch.object(sm, "repo_name", return_value="org/repo"), \
                 mock.patch.object(sm, "repo_root", return_value=root), \
                 mock.patch.object(sm, "run_cmd", side_effect=ok_run):
                sm.save_state(state, {"repo": "org/repo", "login": "HOTXIANG", "handled": {
                    "comment:1": {"status": "replied", "issue": 10, "note": "", "reply_url": "", "handled_at": ""}
                }})
                buf = io.StringIO()
                with mock.patch("sys.stdout", buf):
                    sm.cmd_reply(self._reply_args(state, force=True))
                data = json.loads(buf.getvalue())
                self.assertTrue(data["replied"])
                self.assertEqual(data["reply_url"], "https://example/c2")


if __name__ == "__main__":
    unittest.main()
