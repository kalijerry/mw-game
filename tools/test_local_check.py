#!/usr/bin/env python3
"""tools/ci/local.py 的挑选规则。"""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))

import local  # noqa: E402

KNOWN = {"mw-play": ("client/play", set()), "mw-toy": ("crates/mw-toy", set())}


class Plan(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        tests = {f"other_{i}": "fn x() {}" for i in range(12)}
        tests |= {"vacuum_pull": "fn x() {}", "carrying": "use mw_toy::pull_nearby;",
                  "block_items": "", "uses_kit": "mod kit;", "wiring_replay": ""}
        for name, text in tests.items():
            self.write(f"client/play/tests/{name}.rs", text)
        self.write("client/play/tests/kit/mod.rs", "")
        self.write("crates/mw-toy/tests/small.rs", "")

    def write(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")

    def plan(self, files, names=(), **kw):
        found = local.plan(files, set(names), KNOWN, self.root, **kw)
        return {p: t for packages in found.values() for p, t in packages}

    def test_picks_same_module_name_and_smoke_only(self):
        picked = self.plan(["client/play/src/vacuum.rs"])
        self.assertEqual(picked["mw-play"], ["block_items", "vacuum_pull", "wiring_replay"])

    def test_changed_name_reaches_hosts_and_small_package_runs_whole(self):
        picked = self.plan(["crates/mw-toy/src/lib.rs"], ["pull_nearby"])
        self.assertEqual(picked["mw-toy"], ["small"])
        self.assertEqual(picked["mw-play"], ["carrying"])

    def test_changed_tests_and_helpers_run_without_smoke(self):
        picked = self.plan(["client/play/tests/kit/mod.rs", "client/play/tests/other_3.rs"])
        self.assertEqual(picked["mw-play"], ["other_3", "uses_kit"])

    def test_docs_only_change_runs_nothing(self):
        self.assertEqual(self.plan(["docs/a.png"]), {})

    def test_all_runs_every_test_of_changed_package(self):
        self.assertEqual(len(self.plan(["client/play/src/vacuum.rs"], everything=True)["mw-play"]), 17)

    def test_prechecks_cover_format_and_wide_coordinates(self):
        known = {"mw-coord": ("crates/mw-coord", set()), "mw-toy": ("crates/mw-toy", {"mw-coord"}),
                 "mw-play": ("client/play", {"mw-toy"}), "mw-chat": ("client/chat", set())}
        todo = local.prechecks(["crates/mw-toy/src/lib.rs"], known)
        self.assertEqual([w for w, _ in todo], ["root", "root", "client", "client"])
        self.assertIn("mw-coord/wide", todo[-1][1])
        self.assertEqual(len(local.prechecks(["client/chat/src/lib.rs"], known)), 1)
        self.assertEqual(local.prechecks(["docs/a.png"], known), [])

    def test_one_package_per_command(self):
        command = local.command("mw-play", ["a", "b"])
        self.assertEqual(command.count("-p"), 1)
        self.assertEqual(command[-4:], ["--test", "a", "--test", "b"])


if __name__ == "__main__":
    unittest.main()
