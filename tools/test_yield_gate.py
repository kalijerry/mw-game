"""tools/ci/yield_gate.py：谁要让路，什么时候失效。"""

import unittest
from datetime import datetime, timezone

import premerge

gate = premerge.yield_gate
NOW = datetime(2026, 1, 1, 12, 0, tzinfo=timezone.utc)


def fake(holders, files, mergeable=True, check="success", done="2026-01-01T11:55:00Z", queued=()):
    """holders 是 {PR 号: (挂标签时间, 标题)}，files 是 {PR 号: 文件列表}；其余是让路对象的状态。"""
    def api(_repo, path):
        if path.startswith("issues?"):
            return [{"number": n, "title": t, "pull_request": {}} for n, (_, t) in holders.items()]
        if "check-runs" in path:
            run = {"name": "names", "conclusion": check, "started_at": "",
                   "status": "completed" if check else "in_progress", "completed_at": done if check else None}
            return {"check_runs": [run]}
        if path.count("/") == 1:
            return {"mergeable": mergeable, "head": {"sha": "abc"}}
        number = int(path.split("/")[1])
        if "/timeline" in path:
            return [{"event": "added_to_merge_queue"}] if number in queued else []
        if "/events" in path:
            return [{"event": "labeled", "label": {"name": gate.LABEL}, "created_at": holders[number][0]}]
        return [{"filename": f} for f in files[number]]
    return api


class YieldTest(unittest.TestCase):
    FILES = {1: ["a.rs", "b.rs"], 2: ["b.rs"], 3: ["c.rs"]}
    ONE = {1: ("2026-01-01T11:45:00Z", "化工")}

    def blocked(self, number, holders, title="内容", labels=(), **state):
        pull = {"title": title, "labels": [{"name": n} for n in labels]}
        return gate.blocked(fake(holders, self.FILES, **state), "o/r", number, pull, NOW)

    def test_content_touching_the_same_file_waits(self):
        self.assertIn("#1", self.blocked(2, self.ONE))
        self.assertIsNone(self.blocked(1, self.ONE))
        self.assertIsNone(self.blocked(3, self.ONE))

    def test_only_a_green_unconflicted_holder_blocks(self):
        for state in ({"mergeable": False}, {"mergeable": None}, {"check": "failure"}, {"check": None}):
            self.assertIsNone(self.blocked(2, self.ONE, **state), state)

    def test_blocks_for_ten_minutes_after_turning_green(self):
        self.assertIn("12:05", self.blocked(2, self.ONE))
        self.assertIsNone(self.blocked(2, self.ONE, done="2026-01-01T11:50:00Z"))
        # 检查早就过了的，从挂标签起算。
        holders = {1: ("2026-01-01T11:58:00Z", "化工")}
        self.assertIn("12:08", self.blocked(2, holders, done="2026-01-01T11:00:00Z"))

    def test_a_holder_already_in_the_merge_queue_blocks_nobody(self):
        self.assertIsNone(self.blocked(2, self.ONE, queued=[1]))

    def test_the_first_label_wins(self):
        holders = {3: ("2026-01-01T11:56:00Z", "先挂"), 1: ("2026-01-01T11:57:00Z", "后挂")}
        self.assertIsNone(self.blocked(2, holders))  # 轮到的是 3，它没改同一批文件。

    def test_fixes_and_what_the_holder_waits_for_pass(self):
        self.assertIsNone(self.blocked(2, {1: ("2026-01-01T11:45:00Z", "【等 #2 先合】化工")}))
        self.assertIsNone(self.blocked(2, self.ONE, title="修：某处"))
        self.assertIsNone(self.blocked(2, self.ONE, labels=["ci:urgent"]))


if __name__ == "__main__":
    unittest.main()
