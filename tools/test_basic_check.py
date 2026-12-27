"""PR 基本检查只挑改到的包和直接依赖它们的包。"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))
import basic  # noqa: E402

KNOWN = {
    "core": ("crates/core", set()),
    "middle": ("crates/middle", {"core"}),
    "far": ("crates/far", {"middle"}),
    "app": ("client/app", {"core"}),
    "server": ("network/server", set()),
}


class BasicCheckTest(unittest.TestCase):
    def test_changed_package_and_its_direct_dependents(self):
        changed = ["crates/core/src/lib.rs"]
        self.assertEqual(basic.affected(changed, KNOWN, "root"), ["core", "middle"])
        self.assertEqual(basic.affected(changed, KNOWN, "client"), ["app"])
        self.assertEqual(basic.affected(changed, KNOWN, "network"), [])

    def test_pr_checks_network_only_for_its_own_code(self):
        known = {"core": ("crates/core", set()), "server": ("network", {"core"})}
        shared = ["crates/core/src/lib.rs"]
        self.assertEqual(basic.affected(shared, known, "network", dependents=False), [])
        self.assertEqual(basic.affected(["network/src/lib.rs"], known, "network", dependents=False), ["server"])
        self.assertEqual(basic.affected(["rust-toolchain.toml"], known, "network", dependents=False), ["server"])

    def test_documents_and_data_compile_nothing(self):
        changed = ["crates/core/README.md", "crates/core/data/items.json", "docs/guides/collaboration.md"]
        self.assertEqual(basic.affected(changed, KNOWN, "root"), [])

    def test_queue_compiles_everything_and_skips_unit_tests(self):
        changed = ["crates/core/src/lib.rs"]
        self.assertEqual(basic.queue_commands(changed, KNOWN, "root", "lint"),
                         [["cargo", "check", "--locked", "--workspace", "--all-targets"]])
        self.assertEqual(basic.queue_commands(changed, KNOWN, "root", "test"), [])
        self.assertEqual(basic.queue_commands(["docs/guides/collaboration.md", "README.md"], KNOWN, "root", "lint"), [])

    def test_queue_keeps_the_content_smoke_tests(self):
        changed = ["crates/mw-content/data/items.json"]
        known = basic.packages()
        self.assertTrue(basic.queue_commands(changed, known, "root", "test"))
        self.assertTrue(basic.queue_commands(changed, known, "client", "test"))

    def test_toolchain_change_checks_the_whole_workspace(self):
        changed = ["client/rust-toolchain.toml"]
        self.assertEqual(basic.affected(changed, KNOWN, "client"), ["app"])
        self.assertEqual(basic.affected(changed, KNOWN, "root"), [])
        self.assertEqual(basic.affected(changed, KNOWN, "network"), [])
        root_changed = ["rust-toolchain.toml"]
        self.assertEqual(basic.affected(root_changed, KNOWN, "root"), ["core", "far", "middle"])
        self.assertEqual(basic.affected(root_changed, KNOWN, "network"), ["server"])
        self.assertEqual(basic.affected(root_changed, KNOWN, "client"), [])

    def test_factory_content_changes_also_assemble_the_server_factory(self):
        known = {"mw-content": ("crates/mw-content", set()), "mw-network": ("network", set())}
        data = ["crates/mw-content/data/shell_chem.json"]
        self.assertTrue(basic.server_smoke(data, known, []))
        self.assertFalse(basic.server_smoke(data, known, ["mw-network"]))
        self.assertFalse(basic.server_smoke(["crates/mw-world/src/lib.rs"], known, []))

    def test_recipe_data_changes_run_the_reachability_tests(self):
        data = ["crates/mw-content/data/shell_chem.json"]
        extra = basic.extra_checks(data, KNOWN, [], "client", "test")
        self.assertEqual([name for name, _ in extra], ["mw-play"])
        self.assertIn("magic_recipes", extra[0][1])
        root = basic.extra_checks(data, KNOWN, [], "root", "test")
        self.assertEqual([name for name, _ in root], ["mw-content", "mw-mod-machine"])
        for name, command in [*root, *extra]:
            folder = {"mw-play": "client/play"}.get(name, "crates/" + name)
            for flag, test in zip(command, command[1:]):
                if flag == "--test":
                    self.assertTrue((basic.ROOT / folder / "tests" / f"{test}.rs").is_file()
                                    or (basic.ROOT / folder / "tests" / test / "main.rs").is_file(), test)
        self.assertEqual(basic.extra_checks(data, KNOWN, [], "client", "lint"), [])
        self.assertEqual(basic.extra_checks(["crates/core/src/lib.rs"], KNOWN, [], "client", "test"), [])

    def test_pack_changes_compile_each_feature_alone(self):
        known = basic.packages()
        changed = ["crates/mw-packs/src/lib.rs"]
        commands = [c for _, c in basic.extra_checks(changed, known, ["mw-packs"], "root", "lint")]
        self.assertIn("", [c[-1] for c in commands])
        self.assertIn("blocks", [c[-1] for c in commands])
        self.assertTrue(all(c[1] == "check" and "--no-default-features" in c for c in commands))
        self.assertEqual(basic.extra_checks(changed, known, ["mw-packs"], "client", "lint"), [])
        self.assertEqual(basic.extra_checks(["crates/mw-packs/data/x.json"], known, [], "root", "lint"), [])

    def test_every_skipped_slow_test_still_exists(self):
        """测试改名后跳过名单会悄悄失效，PR 上就多跑几分钟（改了名要同步改 SLOW）。"""
        listed = basic.subprocess.run(["git", "ls-files", "*.rs"], cwd=basic.ROOT,
                                      capture_output=True, text=True, check=True).stdout.split()
        sources = {path: (basic.ROOT / path).read_text(encoding="utf-8") for path in listed}
        for name in basic.SLOW:
            parts = name.removesuffix("::").split("::")
            keyword = "mod" if name.endswith("::") else "fn"
            found = [path for path, text in sources.items() if f"{keyword} {parts[-1]}" in text
                     and (keyword == "mod" or parts[0] in Path(path).with_suffix("").parts)]
            if not found:
                lines = (basic.ROOT / "tools/ci/basic.py").read_text(encoding="utf-8").splitlines()
                line = next(n for n, text in enumerate(lines, 1) if f'"{name}"' in text)
                now = [path for path, text in sources.items() if f"{keyword} {parts[-1]}" in text]
                hint = f"现在在 {'、'.join(now)}，把名字改成新的模块路径" if now else "测试已经没有了就删掉这一项"
                self.fail(f"请改 tools/ci/basic.py 第 {line} 行：SLOW 里的 {name} 对不上现有测试。{hint}。")

    def test_graphics_is_optimized_only_for_desktop_tests(self):
        known = basic.packages()
        flag = basic.DESKTOP_HOT[1]
        self.assertIn(flag, basic.commands("test", ["mw-desktop"], known)[0])
        self.assertNotIn(flag, basic.commands("test", ["mw-play"], known)[0])

    def test_real_manifests_are_readable(self):
        known = basic.packages()
        self.assertIn("mw-play", known)
        self.assertIn("mw-play", basic.affected(["client/play/src/lib.rs"], known, "client"))


if __name__ == "__main__":
    unittest.main()
