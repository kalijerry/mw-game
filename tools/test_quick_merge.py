"""tools/ci/quick_merge.py 的判断规则与合并前上限门禁。"""

import io
import subprocess
import unittest
from unittest import mock

import premerge


def check(name, conclusion, started="2026-01-01T00:00:00Z"):
    return {"name": name, "conclusion": conclusion, "status": "completed" if conclusion else "in_progress",
            "started_at": started}


class QuickMergeTest(unittest.TestCase):
    def quick(self, runs, pull=None, files=("README.md",), merging=True, fake_run=None):
        def fake_api(_repo, path):
            if "check-runs" in path:
                return {"check_runs": runs}
            return [{"filename": f} for f in files]

        done = subprocess.CompletedProcess([], 0, "", "")
        pull = {"head": {"sha": "abc"}, "mergeable": True} | (pull or {})
        runner = mock.MagicMock(side_effect=fake_run) if fake_run else mock.MagicMock(return_value=done)
        with mock.patch("sys.stdout", new_callable=io.StringIO) as buf:
            code = premerge.quick_merge.quick(fake_api, runner, "o/r", 42, pull, merging, [])
        return code, runner.call_args_list, buf.getvalue()

    def test_green_and_clean_merges_the_checked_commit_without_building(self):
        code, calls, _ = self.quick([check("names", "success")])
        self.assertEqual(code, 0)
        self.assertEqual(len(calls), 1)
        self.assertIn("sha=abc", calls[0].args)
        code, calls, _ = self.quick([check("names", "success")], merging=False)
        self.assertEqual((code, calls), (0, []))

    def test_red_conflicted_or_unchecked_code_is_not_merged(self):
        self.assertEqual(self.quick([check("names", "failure")])[:2], (2, []))
        self.assertEqual(self.quick([check("names", "success")], {"mergeable": False})[:2], (2, []))
        self.assertEqual(self.quick([check("names", "success")], files=["crates/a/src/lib.rs"])[:2], (2, []))

    def test_files_too_long_after_merging_are_caught(self):
        def fake_run(*args, **_kwargs):
            out = {"merge-tree": "tree0\n", "show": "x\n" * 301}.get(args[1], "")
            return subprocess.CompletedProcess([], 0, out, "")

        over = premerge.quick_merge.too_long(fake_run, 42, ["a.rs", "notes.md"])
        self.assertEqual(over, ["a.rs（301 行、602 字节）"])

    def test_a_simultaneous_merge_is_retried(self):
        busy = subprocess.CompletedProcess([], 1, "", "Base branch was modified")
        ok = subprocess.CompletedProcess([], 0, "", "")
        answers = iter([busy, ok])
        done = premerge.quick_merge.merge(lambda *a, **k: next(answers), ["x"], wait=0)
        self.assertEqual(done.returncode, 0)

    def test_too_long_fetches_explicit_main_ref_and_matches_case_insensitive_suffix(self):
        seen = []

        def fake_run(*args, **_kwargs):
            seen.append(args)
            if args[:2] == ("git", "merge-tree"):
                return subprocess.CompletedProcess(args, 0, "tree42\n", "")
            if args[:2] == ("git", "show"):
                return subprocess.CompletedProcess(args, 0, "x\n" * 301, "")
            return subprocess.CompletedProcess(args, 0, "", "")

        over = premerge.quick_merge.too_long(fake_run, 42, ["a.RS", "notes.md"])
        self.assertEqual(over, ["a.RS（301 行、602 字节）"])
        self.assertEqual(
            seen[0],
            ("git", "fetch", "-q", "--force", "origin", "refs/heads/main:refs/premerge/main-42", "pull/42/head:refs/premerge/42"),
        )
        self.assertEqual(seen[1], ("git", "merge-tree", "--write-tree", "refs/premerge/main-42", "refs/premerge/42"))
        self.assertEqual(seen[2], ("git", "show", "tree42:a.RS"))

    def test_merge_tree_conflict_or_error_blocks_quick_merge(self):
        cases = [
            subprocess.CompletedProcess([], 1, "tree0\nCONFLICT (content): Merge conflict in a.rs\n", ""),
            subprocess.CompletedProcess([], 128, "", "fatal: not a valid object name"),
            subprocess.CompletedProcess([], 0, "   \n", ""),
        ]
        for merge_result in cases:
            def fake_run(*args, result=merge_result, **_kwargs):
                if args[:2] == ("git", "rev-parse"):
                    return subprocess.CompletedProcess(args, 0, "abc\n", "")
                if args[:2] == ("git", "merge-tree"):
                    return result
                return subprocess.CompletedProcess(args, 0, "", "")

            code, calls, _ = self.quick([check("基本检查", "success")], files=["a.rs"], fake_run=fake_run)
            self.assertEqual(code, 2)
            self.assertFalse(any(c.args[0] == "gh" for c in calls))

    def test_head_sha_mismatch_blocks_quick_merge(self):
        def fake_run(*args, **_kwargs):
            if args[:2] == ("git", "rev-parse"):
                return subprocess.CompletedProcess(args, 0, "def\n", "")
            return subprocess.CompletedProcess(args, 0, "", "")

        code, calls, out = self.quick([check("基本检查", "success")], files=["a.rs"], fake_run=fake_run)
        self.assertEqual(code, 2)
        self.assertIn("新提交", out)
        self.assertFalse(any(c.args[0] == "gh" for c in calls))

    def test_retry_after_base_modified_rechecks_and_blocks_if_now_too_long(self):
        show_outputs = iter(["x\n" * 300, "x\n" * 301])
        merge_calls = []

        def fake_run(*args, **_kwargs):
            if args[0] == "gh":
                merge_calls.append(args)
                return subprocess.CompletedProcess(args, 1, "", "Base branch was modified")
            if args[:2] == ("git", "rev-parse"):
                return subprocess.CompletedProcess(args, 0, "abc\n", "")
            if args[:2] == ("git", "merge-tree"):
                return subprocess.CompletedProcess(args, 0, "tree0\n", "")
            if args[:2] == ("git", "show"):
                return subprocess.CompletedProcess(args, 0, next(show_outputs), "")
            return subprocess.CompletedProcess(args, 0, "", "")

        with mock.patch("quick_merge.time.sleep"):
            code, _, out = self.quick([check("基本检查", "success")], files=["a.rs"], fake_run=fake_run)
        self.assertEqual(code, 2)
        self.assertEqual(len(merge_calls), 1)
        self.assertIn("301 行", out)

    def test_retry_after_base_modified_succeeds_when_recheck_passes(self):
        merge_results = iter([
            subprocess.CompletedProcess([], 1, "", "Base branch was modified"),
            subprocess.CompletedProcess([], 0, "", ""),
        ])
        merge_calls = []

        def fake_run(*args, **_kwargs):
            if args[0] == "gh":
                merge_calls.append(args)
                return next(merge_results)
            if args[:2] == ("git", "rev-parse"):
                return subprocess.CompletedProcess(args, 0, "abc\n", "")
            if args[:2] == ("git", "merge-tree"):
                return subprocess.CompletedProcess(args, 0, "tree0\n", "")
            if args[:2] == ("git", "show"):
                return subprocess.CompletedProcess(args, 0, "x\n" * 300, "")
            return subprocess.CompletedProcess(args, 0, "", "")

        with mock.patch("quick_merge.time.sleep"):
            code, _, _ = self.quick([check("基本检查", "success")], files=["a.rs"], fake_run=fake_run)
        self.assertEqual(code, 0)
        self.assertEqual(len(merge_calls), 2)


if __name__ == "__main__":
    unittest.main()
