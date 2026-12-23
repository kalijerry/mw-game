"""tools/premerge.py 的判断规则。"""

from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest
from unittest import mock

import premerge
from premerge import crossing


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


if __name__ == "__main__":
    unittest.main()
