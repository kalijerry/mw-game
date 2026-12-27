"""tools/ci/yield_gate.py：谁要让路，什么时候失效。"""

import unittest
from datetime import datetime, timezone

import premerge

gate = premerge.yield_gate
NOW = datetime(2026, 1, 1, 12, 0, tzinfo=timezone.utc)


def fake(holders, files):
    """holders 是 {PR 号: (挂标签时间, 标题)}，files 是 {PR 号: 文件列表}。"""
    def api(_repo, path):
        if path.startswith("issues?"):
            return [{"number": n, "title": t, "pull_request": {}} for n, (_, t) in holders.items()]
        number = int(path.split("/")[1])
        if "/events" in path:
            return [{"event": "labeled", "label": {"name": gate.LABEL}, "created_at": holders[number][0]}]
        return [{"filename": f} for f in files[number]]
    return api


class YieldTest(unittest.TestCase):
    FILES = {1: ["a.rs", "b.rs"], 2: ["b.rs"], 3: ["c.rs"]}

    def blocked(self, number, holders, title="内容", labels=()):
        pull = {"title": title, "labels": [{"name": n} for n in labels]}
        return gate.blocked(fake(holders, self.FILES), "o/r", number, pull, NOW)

    def test_content_touching_the_same_file_waits(self):
        holders = {1: ("2026-01-01T11:45:00Z", "化工")}
        self.assertIn("#1", self.blocked(2, holders))
        self.assertIn("12:15", self.blocked(2, holders))
        self.assertIsNone(self.blocked(1, holders))
        self.assertIsNone(self.blocked(3, holders))

    def test_fixes_and_what_the_holder_waits_for_pass(self):
        holders = {1: ("2026-01-01T11:45:00Z", "【等 #2 先合】化工")}
        self.assertIsNone(self.blocked(2, holders))
        holders = {1: ("2026-01-01T11:45:00Z", "化工")}
        self.assertIsNone(self.blocked(2, holders, title="修：某处"))
        self.assertIsNone(self.blocked(2, holders, labels=["ci:urgent"]))

    def test_expires_and_only_the_earliest_counts(self):
        self.assertIsNone(self.blocked(2, {1: ("2026-01-01T11:30:00Z", "化工")}))
        holders = {3: ("2026-01-01T11:40:00Z", "先挂"), 1: ("2026-01-01T11:50:00Z", "后挂")}
        self.assertIsNone(self.blocked(2, holders))


if __name__ == "__main__":
    unittest.main()
