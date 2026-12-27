"""tools/ci/yield_gate.py：谁要让路，什么时候失效。"""

import unittest
from datetime import datetime, timezone

import premerge

gate = premerge.yield_gate
NOW = datetime(2026, 1, 1, 12, 0, tzinfo=timezone.utc)


def fake(holders, files, mergeable=True, check="success", labels=(), closed=(), queued=()):
    """holders 是 {PR 号: (挂标签时间, 标题)}，files 是 {PR 号: 文件列表}；其余是让路对象的状态。"""
    def api(_repo, path):
        if path.startswith("issues?") and "state=closed" in path:
            return [{"closed_at": at, "pull_request": {}} for at in closed]
        if path.startswith("issues?"):
            return [{"number": n, "title": t, "pull_request": {}, "labels": [{"name": x} for x in labels]}
                    for n, (_, t) in holders.items()]
        if "check-runs" in path:
            return {"check_runs": [{"name": "names", "conclusion": check, "status": "completed", "started_at": ""}]}
        if path.count("/") == 1:
            return {"mergeable": mergeable, "head": {"sha": "abc"}}
        number = int(path.split("/")[1])
        if "/timeline" in path:
            return [{"event": "added_to_merge_queue", "created_at": "2026-01-01T11:50:00Z"}] if number in queued else []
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

    def test_a_holder_already_in_the_merge_queue_blocks_nobody(self):
        holders = {1: ("2026-01-01T11:45:00Z", "化工")}
        pull = {"title": "内容", "labels": []}
        self.assertIsNone(gate.blocked(fake(holders, self.FILES, queued=[1]), "o/r", 2, pull, NOW))

    def test_fixes_and_what_the_holder_waits_for_pass(self):
        holders = {1: ("2026-01-01T11:45:00Z", "【等 #2 先合】化工")}
        self.assertIsNone(self.blocked(2, holders))
        holders = {1: ("2026-01-01T11:45:00Z", "化工")}
        self.assertIsNone(self.blocked(2, holders, title="修：某处"))
        self.assertIsNone(self.blocked(2, holders, labels=["ci:urgent"]))

    def test_a_conflicted_or_red_holder_blocks_nobody_unless_urgent(self):
        holders = {1: ("2026-01-01T11:45:00Z", "化工")}
        pull = {"title": "内容", "labels": []}
        for state in ({"mergeable": False}, {"check": "failure"}):
            self.assertIsNone(gate.blocked(fake(holders, self.FILES, **state), "o/r", 2, pull, NOW))
            urgent = fake(holders, self.FILES, labels=["ci:urgent"], **state)
            self.assertIn("#1", gate.blocked(urgent, "o/r", 2, pull, NOW))
        running = fake(holders, self.FILES, check=None)
        self.assertIn("#1", gate.blocked(running, "o/r", 2, pull, NOW))

    def test_expires_and_later_labels_queue_behind(self):
        self.assertIsNone(self.blocked(2, {1: ("2026-01-01T11:30:00Z", "化工")}))
        holders = {3: ("2026-01-01T11:40:00Z", "先挂"), 1: ("2026-01-01T11:50:00Z", "后挂")}
        self.assertIsNone(self.blocked(2, holders))  # 轮到的是 3，它没改同一批文件。
        # 前一个 11:55 过期，后挂的从那时起算。
        holders = {3: ("2026-01-01T11:25:00Z", "先挂"), 1: ("2026-01-01T11:26:00Z", "后挂")}
        self.assertIn("12:25", self.blocked(2, holders))
        # 前一个 11:50 合掉了，排队的从那时起算。
        api = fake({1: ("2026-01-01T11:00:00Z", "后挂")}, self.FILES, closed=["2026-01-01T11:50:00Z"])
        self.assertIn("12:20", gate.blocked(api, "o/r", 2, {"title": "内容"}, NOW))


if __name__ == "__main__":
    unittest.main()
