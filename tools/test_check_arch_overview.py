"""工作区模块概览核对脚本的单元测试（合成夹具 + 真实仓库一致性检查）。"""

from pathlib import Path
import os
import tempfile
import unittest

import check_arch_overview as checker
from project_files import ROOT


def _write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def _make_fixture(root):
    _write(
        root / "Cargo.toml",
        """[workspace]
members = ["crates/mw-*", "apps/mw-cli"]

[workspace.dependencies]
mw-core = { path = "crates/mw-core" }
""",
    )
    _write(
        root / "crates/mw-core/Cargo.toml",
        '[package]\nname = "mw-core"\nversion = "0.1.0"\n',
    )
    _write(
        root / "crates/mw-mod-demo/Cargo.toml",
        """[package]
name = "mw-mod-demo"
version = "0.1.0"

[dependencies]
mw-core.workspace = true

[dev-dependencies]
mw-cli = { path = "../../apps/mw-cli" }
""",
    )
    _write(
        root / "apps/mw-cli/Cargo.toml",
        """[package]
name = "mw-cli"
version = "0.1.0"

[dependencies]
mw-mod-demo = { path = "../../crates/mw-mod-demo" }
""",
    )
    _write(
        root / "network/Cargo.toml",
        """[package]
name = "mw-network"
version = "0.1.0"

[dependencies]
mw-core = { path = "../crates/mw-core" }
""",
    )
    _write(
        root / "client/Cargo.toml",
        """[workspace]
members = ["app"]

[package]
name = "mw-scene"
version = "0.1.0"
""",
    )
    _write(
        root / "client/app/Cargo.toml",
        """[package]
name = "mw-app"
version = "0.1.0"

[dependencies]
mw-scene = { path = ".." }
mw-network = { path = "../../network" }
""",
    )
    _write(root / "ARCHITECTURE.md", "# 架构\n- `mw-core` 是核心。\n")
    _write(root / "ROADMAP.md", "# 路线\n独立服务端已接入。\n")
    _write(
        root / "docs/overview/README.md",
        f"# 总览\n{checker.START_MARKER}\n旧内容\n{checker.END_MARKER}\n",
    )


class ArchOverviewTest(unittest.TestCase):
    def test_counts_workspaces_packages_mods_and_edges(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _make_fixture(root)
            m = checker.collect_metrics(root)
            self.assertEqual(m["workspaces"], 3)
            self.assertEqual(
                m["ws_counts"],
                {
                    ".": 3,
                    "network": 1,
                    "client": 2,
                },
            )
            self.assertEqual(m["total_packages"], 6)
            self.assertEqual(m["by_dir"], {"crates": 2, "apps": 1, "client": 2, "network": 1})
            self.assertEqual(m["wiring_mods"], 1)
            self.assertEqual(m["normal_edges"], 5)
            self.assertEqual(m["other_edges"], 1)
            self.assertEqual(m["total_edges"], 6)

    def test_detects_drift_forbidden_phrases_and_duplicate_bullets(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _make_fixture(root)
            # 初始概览块过期，应报错。
            self.assertTrue(any("漂移" in e for e in checker.errors(root)))
            # 更新后应通过。
            checker.update_overview(root)
            self.assertEqual(checker.errors(root), [])
            # 注入过时表述与重复条目，应全部检出。
            _write(
                root / "ARCHITECTURE.md",
                "# 架构\n尚未交付联机版本。\n- `mw-core` 是核心。\n- `mw-core` 是重复。\n",
            )
            found = checker.errors(root)
            self.assertTrue(any("尚未交付联机版本" in e for e in found))
            self.assertTrue(any("重复登记 `mw-core`" in e for e in found))

    def test_live_repository_overview_is_synced(self):
        errors = checker.errors(ROOT)
        # 模块数字在多个 PR 并行时必然漂移，只在主干每天的定时检查里要求对齐。
        if not os.environ.get("MW_CHECK_OVERVIEW"):
            errors = [e for e in errors if "模块概览数字已漂移" not in e]
        self.assertEqual(errors, [])


if __name__ == "__main__":
    unittest.main()
