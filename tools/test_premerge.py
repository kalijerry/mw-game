"""tools/premerge.py 的判断规则。"""

import io
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

import premerge
from premerge import crossing, premerge_lock


def check(name, conclusion, started="2026-01-01T00:00:00Z"):
    return {"name": name, "conclusion": conclusion, "status": "completed" if conclusion else "in_progress",
            "started_at": started}


class PremergeTest(unittest.TestCase):
    def test_nothing_to_compile_when_one_side_has_no_code(self):
        self.assertEqual(premerge.workspaces([], ["crates/a/src/lib.rs"]), ["root", "client", "network"])
        self.assertEqual(premerge.workspaces(["CONTRIBUTING.md"], ["client/a.rs"]), ["client", "network"])
        self.assertEqual(premerge.workspaces(["crates/a/src/lib.rs"], ["README.md"]), [])

    def test_packages_using_world_coordinates_are_compiled_at_both_widths(self):
        known = {"mw-coord": ("crates/mw-coord", set()), "mw-net": ("client/net", {"mw-coord"}),
                 "mw-play": ("client/play", {"mw-net"}),
                 "mw-chat": ("client/chat", set())}
        with mock.patch.object(premerge.basic, "packages", return_value=known), \
                mock.patch.object(premerge, "cargo_check", side_effect=lambda _, c: "mw-coord/wide" not in c) as ran:
            self.assertFalse(premerge.compile_check("client"))
            self.assertFalse(premerge.compile_check("client", ["mw-play", "mw-chat"]))
            self.assertEqual(ran.call_args.args[1], premerge.basic.wide_command(["mw-play"], known))
            self.assertTrue(premerge.compile_check("client", ["mw-chat"]))

    def test_shared_crates_reach_every_workspace(self):
        both = premerge.workspaces(["client/play/src/lib.rs"], ["crates/a/src/lib.rs"])
        self.assertEqual(both, ["root", "client", "network"])

    def test_client_and_network_are_checked_together(self):
        self.assertEqual(premerge.workspaces(["client/a.rs"], ["client/b.rs"]), ["client", "network"])
        self.assertEqual(premerge.workspaces(["network/a.rs"], ["network/b.rs"]), ["client", "network"])

    def test_shaders_are_validated_when_both_sides_touch_them(self):
        a, b = "client/graphics/src/voxel/shaders/sky.wgsl", "client/graphics/src/voxel/shaders/top/air.wgsl"
        self.assertTrue(premerge.shaders_touched([b, "README.md"]))
        self.assertFalse(premerge.shaders_touched(["client/graphics/src/lib.rs"]))

    def test_unfinished_failed_or_missing_checks_block(self):
        self.assertTrue(premerge.not_green([]))
        dead = {"name": "play-tests", "conclusion": "cancelled", "status": "completed", "started_at": ""}
        self.assertEqual(premerge.not_green([dead]), [])
        self.assertTrue(premerge.not_green([check("a", None)]))
        self.assertTrue(premerge.not_green([check("a", "success"), check("b", "failure")]))
        self.assertFalse(premerge.not_green([check("a", "success"), check("b", "skipped")]))

    def test_known_red_only_lets_finished_failures_through(self):
        waiting = ["基本检查 (client, lint)（failure）", "基本检查 (client, test)（in_progress）", "names（failure）"]
        red, left = premerge.split_red(waiting, ["基本检查 (client, lint)", "基本检查 (client, test)"])
        self.assertEqual(red, waiting[:1])
        self.assertEqual(left, waiting[1:])

    def test_only_commits_without_basic_checks_are_built_locally(self):
        self.assertTrue(premerge.unchecked([check("names", "success")]))
        self.assertFalse(premerge.unchecked([check("基本检查 (root, lint)", "success")]))

    def test_only_the_last_run_of_a_check_counts(self):
        old, new = "2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"
        self.assertFalse(premerge.not_green([check("a", "success", new), check("a", "cancelled", old)]))
        self.assertTrue(premerge.not_green([check("a", "failure", new), check("a", "success", old)]))


class CombineTest(unittest.TestCase):
    def test_unchanged_files_keep_their_times_between_rounds(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)

            def git(*args, cwd=root):
                who = ["-c", "user.name=t", "-c", "user.email=t@localhost"]
                done = subprocess.run(["git", *who, *args], cwd=cwd, capture_output=True, text=True, check=True)
                return done.stdout.strip()

            def commit(name, text):
                (root / name).write_text(text, encoding="utf-8")
                git("add", name)
                git("commit", "-qm", name)
                return git("rev-parse", "HEAD")

            git("init", "-q", "-b", "main")
            base = commit("a.rs", "a")
            git("checkout", "-qb", "pr")
            head = commit("pr.rs", "p")
            git("checkout", "-q", "main")
            later = commit("b.rs", "b")
            tree = root.parent / (root.name + "-tree")
            with mock.patch.object(premerge, "ROOT", root), mock.patch.object(premerge, "TREE", tree), \
                    mock.patch.object(premerge.run, "__kwdefaults__", {"cwd": root, "check": True}), \
                    mock.patch.object(premerge.git, "__kwdefaults__", {"cwd": root, "check": True}):
                self.addCleanup(shutil.rmtree, tree, True)
                self.assertTrue(premerge.combine(base, head))
                before = (tree / "pr.rs").stat().st_mtime_ns
                time.sleep(0.05)
                self.assertTrue(premerge.combine(later, head))
                self.assertEqual((tree / "pr.rs").stat().st_mtime_ns, before)
                self.assertTrue((tree / "b.rs").exists())


class CrossingTest(unittest.TestCase):
    KNOWN = {"world": ("crates/world", set()), "rules": ("crates/rules", {"world"}),
             "play": ("client/play", {"rules"}), "chat": ("client/chat", set())}

    def targets(self, moved, own, exists=lambda f: True):
        return crossing.targets(moved, own, self.KNOWN, exists)

    def test_unrelated_changes_need_no_compile(self):
        self.assertEqual(self.targets(["client/chat/src/lib.rs"], ["client/play/src/lib.rs"]), {})
        self.assertEqual(self.targets(["README.md"], ["client/play/src/lib.rs"]), {})

    def test_only_the_downstream_end_is_compiled(self):
        down = {"client": ["play"]}
        # play 隔了一层，基本检查编不到，主干没碰相关代码也要编。
        self.assertEqual(self.targets(["client/chat/src/lib.rs"], ["crates/world/src/lib.rs"]), down)
        self.assertEqual(self.targets(["crates/world/src/lib.rs"], ["client/play/src/lib.rs"]), down)
        self.assertEqual(self.targets(["client/play/tests/a.rs"], ["crates/world/src/lib.rs"]), down)
        self.assertEqual(self.targets(["crates/rules/src/lib.rs"], ["crates/rules/data/a.json"]),
                         {"root": ["rules"]})

    def test_cases_that_cannot_be_narrowed_compile_everything(self):
        self.assertIsNone(self.targets(["Cargo.lock"], ["client/play/Cargo.toml"]))
        self.assertIsNone(self.targets([".cargo/config.toml"], ["client/play/src/lib.rs"]))
        self.assertIsNone(self.targets(["assets/a.json"], ["client/play/src/lib.rs"], lambda f: False))

    def test_main_is_known_tested_up_to_the_first_basic_run(self):
        runs = [{"name": "x", "path": "workflows/basic.yml", "created_at": "2026-01-01T10:05:00Z"}]
        self.assertEqual(crossing.tested_from(runs), "2026-01-01T10:03:00+00:00")
        self.assertIsNone(crossing.tested_from([]))


class QuickMergeTest(unittest.TestCase):
    def quick(self, runs, pull=None, files=("README.md",), merging=True):
        def fake_api(_repo, path):
            if "check-runs" in path:
                return {"check_runs": runs}
            return [{"filename": f} for f in files]

        done = subprocess.CompletedProcess([], 0, "", "")
        pull = {"head": {"sha": "abc"}, "mergeable": True} | (pull or {})
        with mock.patch.object(premerge, "run", return_value=done) as ran, \
                mock.patch("sys.stdout", new_callable=io.StringIO):
            return premerge.quick_merge.quick(fake_api, ran, "o/r", 42, pull, merging, []), ran.call_args_list

    def test_green_and_clean_merges_the_checked_commit_without_building(self):
        code, calls = self.quick([check("names", "success")])
        self.assertEqual(code, 0)
        self.assertEqual(len(calls), 1)
        self.assertIn("sha=abc", calls[0].args)
        self.assertEqual(self.quick([check("names", "success")], merging=False), (0, []))

    def test_red_conflicted_or_unchecked_code_is_not_merged(self):
        self.assertEqual(self.quick([check("names", "failure")]), (2, []))
        self.assertEqual(self.quick([check("names", "success")], {"mergeable": False}), (2, []))
        self.assertEqual(self.quick([check("names", "success")], files=["crates/a/src/lib.rs"]), (2, []))

    def test_a_simultaneous_merge_is_retried(self):
        busy = subprocess.CompletedProcess([], 1, "", "Base branch was modified")
        ok = subprocess.CompletedProcess([], 0, "", "")
        answers = iter([busy, ok])
        done = premerge.quick_merge.merge(lambda *a, **k: next(answers), ["x"], wait=0)
        self.assertEqual(done.returncode, 0)


class PremergeLockTest(unittest.TestCase):
    def test_shared_paths_match_between_main_and_linked_worktree(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            main = base / "main"
            linked = base / "linked"
            main.mkdir()
            who = ["-c", "user.name=t", "-c", "user.email=t@localhost"]
            subprocess.run(["git", "init", "-q", "-b", "main"], cwd=main, check=True)
            (main / "a.txt").write_text("a", encoding="utf-8")
            subprocess.run(["git", *who, "add", "a.txt"], cwd=main, check=True)
            subprocess.run(["git", *who, "commit", "-qm", "init"], cwd=main, check=True)
            subprocess.run(["git", "worktree", "add", "-q", "--detach", str(linked), "HEAD"], cwd=main, check=True)
            self.assertEqual(premerge_lock.shared_paths(main), ((main / ".git").resolve(), main.resolve()))
            self.assertEqual(premerge_lock.shared_paths(linked), premerge_lock.shared_paths(main))
            plain = base / "plain"
            plain.mkdir()
            self.assertEqual(premerge_lock.shared_paths(plain), ((plain / ".git").resolve(), plain.resolve()))

    def test_queue_lock_serializes_processes(self):
        worker = (
            "import sys, time\n"
            "from pathlib import Path\n"
            "sys.path.insert(0, sys.argv[1])\n"
            "import premerge_lock\n"
            "common_git, log, tag, pr, merging, hold = Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4], int(sys.argv[5]), sys.argv[6] == '1', float(sys.argv[7])\n"
            "with premerge_lock.queue_lock(common_git, pr, merging):\n"
            "    with log.open('a', encoding='utf-8') as f:\n"
            "        f.write(f'{tag}:enter\\n')\n"
            "    time.sleep(hold)\n"
            "    with log.open('a', encoding='utf-8') as f:\n"
            "        f.write(f'{tag}:exit\\n')\n"
        )
        ci_dir = str(Path(__file__).resolve().parent / "ci")
        with tempfile.TemporaryDirectory() as folder:
            common_git = Path(folder) / ".git"
            log = Path(folder) / "events.log"
            p1 = subprocess.Popen([sys.executable, "-B", "-c", worker, ci_dir, str(common_git), str(log), "first", "101", "1", "0.4"],
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            deadline = time.monotonic() + 5.0
            while not (log.exists() and "first:enter" in log.read_text(encoding="utf-8")):
                self.assertLess(time.monotonic(), deadline)
                time.sleep(0.02)
            p2 = subprocess.Popen([sys.executable, "-B", "-c", worker, ci_dir, str(common_git), str(log), "second", "102", "0", "0.05"],
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            out1, err1 = p1.communicate(timeout=10)
            out2, err2 = p2.communicate(timeout=10)
            self.assertEqual((p1.returncode, p2.returncode), (0, 0), err1 + err2)
            self.assertEqual(out1, "")
            self.assertIn("排队等待", out2)
            self.assertIn("pr=#101", out2)
            self.assertIn("mode=merge", out2)
            self.assertEqual(log.read_text(encoding="utf-8").splitlines(),
                             ["first:enter", "first:exit", "second:enter", "second:exit"])
            self.assertTrue((common_git / "premerge.lock").exists())
            with mock.patch("sys.stdout", new_callable=io.StringIO) as buf:
                with premerge_lock.queue_lock(common_git, 103, False):
                    pass
                self.assertEqual(buf.getvalue(), "")

    def test_cargo_env_sets_target_and_respects_existing_jobs(self):
        root = Path("/tmp/shared-repo")
        clean = {}
        env = premerge_lock.cargo_env(root, ".", clean)
        self.assertEqual(env["CARGO_TARGET_DIR"], str(root / "." / "target"))
        self.assertEqual(env["CARGO_TERM_COLOR"], "never")
        self.assertNotIn("CARGO_BUILD_JOBS", env)
        self.assertEqual(clean, {})
        self.assertEqual(premerge_lock.cargo_env(root, "client", {"PREMERGE_CARGO_JOBS": "2"})["CARGO_BUILD_JOBS"], "2")
        kept = premerge_lock.cargo_env(root, "client", {"PREMERGE_CARGO_JOBS": "2", "CARGO_BUILD_JOBS": "6"})
        self.assertEqual(kept["CARGO_BUILD_JOBS"], "6")

    def test_main_refuses_merge_when_max_rounds_exhausted_and_main_moves(self):
        with tempfile.TemporaryDirectory() as folder:
            shas = iter(["1111111111a", "2222222222b", "3333333333c"])

            def fake_api(_repo, path):
                if path == "pulls/42":
                    return {"state": "open"}
                if "check-runs" in path:
                    return {"check_runs": [check("names", "success")]}
                raise AssertionError(f"unexpected api call: {path}")

            with mock.patch.object(premerge, "SHARED_GIT", Path(folder) / ".git"), \
                    mock.patch.object(premerge, "MAX_ROUNDS", 2), \
                    mock.patch.object(premerge, "repo_name", return_value="owner/repo"), \
                    mock.patch.object(premerge, "api", side_effect=fake_api), \
                    mock.patch.object(premerge, "fetch", side_effect=lambda _n: (next(shas), "head0000000")), \
                    mock.patch.object(premerge, "combine", return_value=True), \
                    mock.patch.object(premerge, "git", return_value=""), \
                    mock.patch.object(premerge, "workspaces", return_value=[]), \
                    mock.patch.object(premerge, "examine", return_value=True), \
                    mock.patch.object(premerge, "run", side_effect=AssertionError("must not merge")), \
                    mock.patch.object(sys, "argv", ["premerge.py", "42", "--merge", "--full"]), \
                    mock.patch("sys.stdout", new_callable=io.StringIO) as buf:
                self.assertEqual(premerge.main(), 2)
                self.assertIn("重新检查", buf.getvalue())


if __name__ == "__main__":
    unittest.main()
