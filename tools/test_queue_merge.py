"""tools/ci/queue_merge.py 的判断规则。"""

import io
import subprocess
import unittest
from unittest import mock

import premerge

queue_merge = premerge.queue_merge


def check(conclusion):
    return {"name": "names", "conclusion": conclusion, "status": "completed", "started_at": "2026-01-01T00:00:00Z"}


class QueueMergeTest(unittest.TestCase):
    def queue(self, runs=None, pull=None, merging=True, codes=(0,), states=({"state": "closed", "merged": True},), timelines=([],)):
        states, timelines = list(states), list(timelines)

        def fake_api(_repo, path):
            if "check-runs" in path:
                return {"check_runs": runs or [check("success")]}
            if "timeline" in path:
                return timelines.pop(0) if len(timelines) > 1 else timelines[0]
            return states.pop(0) if len(states) > 1 else states[0]

        runner = mock.MagicMock(side_effect=[subprocess.CompletedProcess([], code, "", "no") for code in codes])
        pull = {"head": {"sha": "abc"}, "mergeable": True} | (pull or {})
        with mock.patch("sys.stdout", new_callable=io.StringIO):
            code = queue_merge.queue(fake_api, runner, "o/r", 42, pull, merging, [], sleep=lambda _s: None)
        return code, runner.call_count

    def test_queue_is_read_from_the_branch_rules(self):
        self.assertTrue(queue_merge.enabled(lambda *_: [{"type": "deletion"}, {"type": "merge_queue"}], "o/r"))
        self.assertFalse(queue_merge.enabled(lambda *_: [{"type": "deletion"}], "o/r"))

    def test_red_or_conflicted_is_not_queued(self):
        self.assertEqual(self.queue([check("failure")]), (2, 0))
        self.assertEqual(self.queue(pull={"mergeable": False}), (2, 0))
        self.assertEqual(self.queue(merging=False), (0, 0))

    def test_success_means_merged_and_cloud_endpoint_is_the_fallback(self):
        self.assertEqual(self.queue(), (0, 1))
        self.assertEqual(self.queue(codes=(1, 0)), (0, 2))
        self.assertEqual(self.queue(codes=(1, 1)), (2, 2))

    def test_evicted_or_still_waiting_is_not_success(self):
        waiting = ({"state": "open", "merged": False},)
        evicted = ([], [{"event": "removed_from_merge_queue"}])
        self.assertEqual(self.queue(states=waiting, timelines=evicted), (2, 1))
        self.assertEqual(self.queue(states=waiting), (2, 1))


if __name__ == "__main__":
    unittest.main()
