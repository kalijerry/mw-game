"""station_merge.py 单元测试。"""

import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import station_merge as sm


def _git(cwd: Path, *args: str) -> None:
    subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True)


def _init_repo_with_worktree(tmp: Path) -> tuple[Path, Path]:
    main_root, wt_root = tmp / "main-repo", tmp / "linked-wt"
    main_root.mkdir()
    _git(main_root, "init", "-b", "main")
    _git(main_root, "config", "user.name", "tester")
    _git(main_root, "config", "user.email", "tester@example.invalid")
    (main_root / "tools" / "ci").mkdir(parents=True)
    (main_root / "tools" / "premerge.py").write_text("print('stub')\n", encoding="utf-8")
    (main_root / "tools" / "ci" / "premerge_lock.py").write_text("# lock stub\n", encoding="utf-8")
    _git(main_root, "add", ".")
    _git(main_root, "commit", "-m", "init")
    _git(main_root, "worktree", "add", "-b", "feat/wt", str(wt_root), "main")
    return main_root.resolve(), wt_root.resolve()


class StationMergeTests(unittest.TestCase):
    def test_main_repo_paths_from_linked_worktree(self):
        with tempfile.TemporaryDirectory() as raw:
            main_root, wt_root = _init_repo_with_worktree(Path(raw))
            main_git, resolved_main = sm.main_repo_paths(main_root)
            wt_git, resolved_wt = sm.main_repo_paths(wt_root)
            self.assertEqual((resolved_main, resolved_wt), (main_root, main_root))
            self.assertEqual((main_git, wt_git), (main_root / ".git", main_root / ".git"))

    @unittest.skipIf(sm.fcntl is None, "需要 POSIX fcntl")
    def test_probe_lock_missing_held_and_released(self):
        with tempfile.TemporaryDirectory() as raw:
            common_git = Path(raw) / ".git"
            common_git.mkdir()
            lock_path = common_git / "premerge.lock"
            missing = sm.probe_lock(common_git)
            self.assertEqual((missing["locked"], missing["holder"], lock_path.exists()), (False, None, False))

            holder = (
                "import fcntl, json, sys\n"
                "with open(sys.argv[1], 'w+', encoding='utf-8') as fh:\n"
                "    fcntl.flock(fh.fileno(), fcntl.LOCK_EX)\n"
                "    fh.write(json.dumps({'pid': 42, 'pr': 101, 'mode': 'merge'})); fh.flush()\n"
                "    print('LOCKED', flush=True); sys.stdin.readline()\n"
                "    fcntl.flock(fh.fileno(), fcntl.LOCK_UN)\n"
            )
            with subprocess.Popen([sys.executable, "-c", holder, str(lock_path)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
                try:
                    self.assertEqual(proc.stdout.readline().strip(), "LOCKED")
                    held = sm.probe_lock(common_git)
                    self.assertTrue(held["locked"])
                    self.assertEqual(held["holder"], {"pid": 42, "pr": 101, "mode": "merge"})
                    proc.stdin.write("\n")
                    proc.stdin.flush()
                    proc.wait(timeout=5)
                finally:
                    if proc.poll() is None:
                        proc.kill()
                        proc.wait(timeout=5)

            released = sm.probe_lock(common_git)
            self.assertFalse(released["locked"])
            self.assertEqual(released["holder"], {"pid": 42, "pr": 101, "mode": "merge"})

    def test_list_live_premerge_procs_filters_self_grep_and_tests(self):
        ps_out = "\n".join([
            "  PID ELAPSED COMMAND",
            f"{os.getpid():5d}   00:01 python3 -B tools/premerge.py 1 --merge",
            "  201   00:05 grep premerge.py",
            "  202   00:09 python3 -B tools/test_premerge.py",
            "  203   01:12 python3 -B /repo/tools/premerge.py 345 --merge",
        ])
        fake = subprocess.CompletedProcess(["ps"], 0, stdout=ps_out, stderr="")
        with mock.patch.object(sm.subprocess, "run", return_value=fake):
            procs = sm.list_live_premerge_procs()
        self.assertEqual(procs, [{"pid": 203, "etime": "01:12", "command": "python3 -B /repo/tools/premerge.py 345 --merge"}])

    def test_merge_no_wait_busy_lock_returns_75(self):
        with tempfile.TemporaryDirectory() as raw:
            main_root, _ = _init_repo_with_worktree(Path(raw))
            busy = {"locked": True, "lock_path": str(main_root / ".git" / "premerge.lock"), "holder": {"pr": 88}}
            with mock.patch.object(sm, "main_repo_paths", return_value=(main_root / ".git", main_root)), \
                 mock.patch.object(sm, "probe_lock", return_value=busy), \
                 mock.patch.object(sm, "list_live_premerge_procs", return_value=[]), \
                 mock.patch.object(sm.subprocess, "run") as mock_run:
                self.assertEqual(sm.main(["merge", "99", "--no-wait"]), 75)
                mock_run.assert_not_called()

    def test_merge_no_wait_external_proc_returns_75(self):
        with tempfile.TemporaryDirectory() as raw:
            main_root, _ = _init_repo_with_worktree(Path(raw))
            free = {"locked": False, "lock_path": str(main_root / ".git" / "premerge.lock"), "holder": None}
            ext = [{"pid": 777, "etime": "02:30", "command": "python3 -B tools/premerge.py 12 --merge"}]
            with mock.patch.object(sm, "main_repo_paths", return_value=(main_root / ".git", main_root)), \
                 mock.patch.object(sm, "probe_lock", return_value=free), \
                 mock.patch.object(sm, "list_live_premerge_procs", return_value=ext), \
                 mock.patch.object(sm.subprocess, "run") as mock_run:
                self.assertEqual(sm.main(["merge", "99", "--no-wait"]), 75)
                mock_run.assert_not_called()

    def test_merge_invokes_main_root_entry_and_respects_cargo_jobs(self):
        with tempfile.TemporaryDirectory() as raw:
            main_root, _ = _init_repo_with_worktree(Path(raw))
            expected_script = str(main_root / "tools" / "premerge.py")
            with mock.patch.object(sm, "main_repo_paths", return_value=(main_root / ".git", main_root)), \
                 mock.patch.dict(os.environ, {}, clear=True), \
                 mock.patch.object(sm.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as mock_run:
                self.assertEqual(sm.main(["merge", "123", "--known-red", "材质包"]), 0)
            args, kwargs = mock_run.call_args
            self.assertEqual(args[0], [sys.executable, "-B", expected_script, "123", "--merge", "--known-red", "材质包"])
            self.assertEqual((kwargs["cwd"], kwargs["env"]["PREMERGE_CARGO_JOBS"]), (main_root, "10"))

            with mock.patch.object(sm, "main_repo_paths", return_value=(main_root / ".git", main_root)), \
                 mock.patch.dict(os.environ, {"CARGO_BUILD_JOBS": "4"}, clear=True), \
                 mock.patch.object(sm.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as mock_run:
                self.assertEqual(sm.main(["merge", "123", "--jobs", "12"]), 0)
            _, kwargs = mock_run.call_args
            self.assertEqual(kwargs["env"]["CARGO_BUILD_JOBS"], "4")
            self.assertNotIn("PREMERGE_CARGO_JOBS", kwargs["env"])

    def test_status_json_output(self):
        with tempfile.TemporaryDirectory() as raw:
            main_root, _ = _init_repo_with_worktree(Path(raw))
            free = {"locked": False, "lock_path": str(main_root / ".git" / "premerge.lock"), "holder": None}
            buf = io.StringIO()
            with mock.patch.object(sm, "main_repo_paths", return_value=(main_root / ".git", main_root)), \
                 mock.patch.object(sm, "probe_lock", return_value=free), \
                 mock.patch.object(sm, "list_live_premerge_procs", return_value=[]), \
                 mock.patch("sys.stdout", buf):
                self.assertEqual(sm.main(["status", "--format", "json"]), 0)
            data = json.loads(buf.getvalue())
            self.assertEqual((data["main_root"], data["has_lock_support"], data["live_premerge_procs"]), (str(main_root), True, []))


if __name__ == "__main__":
    unittest.main()
