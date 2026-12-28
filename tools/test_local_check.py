#!/usr/bin/env python3
"""tools/ci/local.py 的挑选规则。"""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))

import local  # noqa: E402
from local import SMALL  # noqa: E402

KNOWN = {"mw-play": ("client/play", set()), "mw-toy": ("crates/mw-toy", set())}


class Plan(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        tests = {f"other_{i}": "fn x() {}" for i in range(12)}
        tests |= {"vacuum_pull": "fn x() {}", "carrying": "use mw_toy::pull_nearby;",
                  "uses_kit": "mod kit;"}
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

    def test_picks_same_module_name_only(self):
        picked = self.plan(["client/play/src/vacuum.rs"])
        self.assertEqual(picked["mw-play"], ["vacuum_pull"])

    def test_changed_name_reaches_hosts_and_small_package_runs_whole(self):
        picked = self.plan(["crates/mw-toy/src/lib.rs"], ["pull_nearby"])
        self.assertEqual(picked["mw-toy"], ["small"])
        self.assertEqual(picked["mw-play"], ["carrying"])

    def test_changed_tests_and_helpers_run(self):
        picked = self.plan(["client/play/tests/kit/mod.rs", "client/play/tests/other_3.rs"])
        self.assertEqual(picked["mw-play"], ["other_3", "uses_kit"])

    def test_hall_registration_always_runs_the_print_test(self):
        for name in ["hall_print"] + [f"other_{i}" for i in range(SMALL)]:
            self.write(f"crates/mw-factory-host/tests/{name}.rs", "")
        known = {"mw-factory-host": ("crates/mw-factory-host", set())}
        for path in ("src/plants/toy.rs", "src/hall_print/toy.rs"):
            found = local.plan([f"crates/mw-factory-host/{path}"], set(), known, self.root)
            self.assertEqual(found["root"], [("mw-factory-host", ["hall_print"])])

    def test_cross_workspace_pack_rules_and_json_without_public_names(self):
        known = {**KNOWN, "mw-network": ("network", set()),
                 "mw-pack-host": ("apps/mw-pack-host", set()), "mw-sandbox": ("crates/mw-sandbox", set())}
        for test in ["pack_selection", "source_book", "ingredient_sources"]:
            self.write(f"client/play/tests/{test}.rs", "")
        for test in ["pack_handshake", "authority_packs"]:
            self.write(f"network/tests/{test}.rs", "")
        picked = local.plan(["apps/mw-pack-host/src/lib.rs"], set(), known, self.root)
        self.assertEqual(picked["network"], [("mw-network", ["authority_packs", "pack_handshake"])])
        self.assertEqual(picked["client"], [("mw-play", ["pack_selection"])])
        picked = local.plan(["crates/mw-sandbox/data/themes/ruins.json"], set(), known, self.root)
        self.assertEqual(picked, {"client": [("mw-play", ["ingredient_sources", "source_book"])]})
        self.assertEqual(local.plan(["client/play/src/sources_old/mod.rs"], set(), known, self.root), {})

    def test_state_regressions_take_priority_and_direct_test_is_kept(self):
        required = {"live_dimension", "live_dim_factory", "live_journal", "save_fault_concurrent_take"}
        for test in required | {f"state_{i}" for i in range(15)} | {"explicit"}:
            self.write(f"network/tests/{test}.rs", "")
        paths = ["network/src/authority/state.rs", "network/src/authority/state/dim_slot.rs",
                 "network/tests/explicit.rs"]
        picked = local.plan(paths, set(), {"mw-network": ("network", set())}, self.root)
        tests = picked["network"][0][1]
        self.assertTrue(required | {"explicit"} <= set(tests))
        self.assertEqual(len(tests), local.LIMIT + 1)

    def test_other_package_module_does_not_match_unrelated_manifest(self):
        for i in range(12):
            self.write(f"crates/mw-toy/tests/other_{i}.rs", "")
        self.write("crates/mw-toy/tests/vacuum_status.rs", "")
        picked = self.plan(["client/play/src/vacuum.rs", "crates/mw-toy/Cargo.toml"])
        self.assertEqual(picked, {"mw-play": ["vacuum_pull"]})

    def test_docs_only_change_runs_nothing(self):
        self.assertEqual(self.plan(["docs/a.png"]), {})

    def test_all_runs_every_test_of_changed_package(self):
        self.assertEqual(len(self.plan(["client/play/src/vacuum.rs"], everything=True)["mw-play"]), 15)

    def test_prechecks_cover_format(self):
        known = {"mw-coord": ("crates/mw-coord", set()), "mw-toy": ("crates/mw-toy", {"mw-coord"}),
                 "mw-play": ("client/play", {"mw-toy"}), "mw-chat": ("client/chat", set())}
        todo = local.prechecks(["crates/mw-toy/src/lib.rs"], known)
        self.assertEqual([w for w, _ in todo], ["root", "client"])
        self.assertEqual(len(local.prechecks(["client/chat/src/lib.rs"], known)), 1)
        self.assertEqual(local.prechecks(["docs/a.png"], known), [])

    def test_one_package_per_command(self):
        command = local.command("mw-play", ["a", "b"])
        self.assertEqual(command.count("-p"), 1)
        self.assertEqual(command[-4:], ["--test", "a", "--test", "b"])


if __name__ == "__main__":
    unittest.main()
