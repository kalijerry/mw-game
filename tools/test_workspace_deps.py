"""核对根 Cargo.toml 未被引用工作区依赖的静态检查。"""

import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check_structure as checks
from check_workspace_deps import unused_workspace_dep_errors


def _write_manifest(root, rel_dir, text):
    directory = root / rel_dir
    directory.mkdir(parents=True, exist_ok=True)
    manifest = directory / "Cargo.toml"
    manifest.write_text(text, encoding="utf-8")
    return manifest


class WorkspaceDepsTests(unittest.TestCase):
    def test_accepts_normal_dev_build_target_and_renamed_refs(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            _write_manifest(
                root,
                ".",
                """[workspace]
members = ["crates/*", "apps/app"]

[workspace.dependencies]
dep-normal = { path = "crates/dep-normal" }
dep-features = { version = "1", features = ["a"] }
dep-dev = "1"
dep-build = "1"
dep-target-norm = "1"
dep-target-dev = "1"
dep-target-build = "1"
dep-root-alias = { package = "real-crate", version = "1" }
dep-member-pkg = "1"
""",
            )
            _write_manifest(
                root,
                "crates/dep-normal",
                """[package]
name = "dep-normal"
version = "0.1.0"
edition = "2021"

[dependencies]
dep-features = { workspace = true, features = ["b"] }

[dev-dependencies]
dep-dev.workspace = true

[build-dependencies]
dep-build = { workspace = true }
""",
            )
            _write_manifest(
                root,
                "apps/app",
                """[package]
name = "app"
version = "0.1.0"
edition = "2021"

[dependencies]
dep-normal.workspace = true
dep-root-alias.workspace = true
local-alias = { workspace = true, package = "dep-member-pkg" }

[target."cfg(unix)".dependencies]
dep-target-norm.workspace = true

[target.x86_64-unknown-linux-gnu.dev-dependencies]
dep-target-dev = { workspace = true }

[target."cfg(windows)".build-dependencies]
dep-target-build.workspace = true
""",
            )
            self.assertEqual(unused_workspace_dep_errors(root), [])

    def test_reports_unused_workspace_dependency(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            _write_manifest(
                root,
                ".",
                """[workspace]
members = ["crates/*"]

[workspace.dependencies]
used-dep = "1"
unused-dep = "1"
unused-non-ws = "1"
unused-ws-false = "1"
""",
            )
            _write_manifest(
                root,
                "crates/member",
                """[package]
name = "member"
version = "0.1.0"
edition = "2021"

[dependencies]
used-dep.workspace = true
unused-non-ws = "1"
unused-ws-false = { version = "1", workspace = false }
""",
            )
            errors = unused_workspace_dep_errors(root)
            self.assertEqual(
                errors,
                [
                    "Cargo.toml [workspace.dependencies] 中的 unused-dep 未被任何根工作区成员引用",
                    "Cargo.toml [workspace.dependencies] 中的 unused-non-ws 未被任何根工作区成员引用",
                    "Cargo.toml [workspace.dependencies] 中的 unused-ws-false 未被任何根工作区成员引用",
                ],
            )

    def test_respects_workspace_exclude(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            _write_manifest(
                root,
                ".",
                """[workspace]
members = ["crates/*"]
exclude = ["crates/excluded"]

[workspace.dependencies]
only-in-excluded = "1"
kept = "1"
""",
            )
            _write_manifest(
                root,
                "crates/excluded",
                """[package]
name = "excluded"
version = "0.1.0"
edition = "2021"

[dependencies]
only-in-excluded.workspace = true
""",
            )
            _write_manifest(
                root,
                "crates/active",
                """[package]
name = "active"
version = "0.1.0"
edition = "2021"

[dependencies]
kept.workspace = true
""",
            )
            errors = unused_workspace_dep_errors(root)
            self.assertEqual(
                errors,
                ["Cargo.toml [workspace.dependencies] 中的 only-in-excluded 未被任何根工作区成员引用"],
            )

    def test_root_package_and_empty_workspace_deps(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            _write_manifest(
                root,
                ".",
                """[package]
name = "root-app"
version = "0.1.0"
edition = "2021"

[workspace]
members = []

[workspace.dependencies]
root-dep = "1"

[dependencies]
root-dep.workspace = true
""",
            )
            self.assertEqual(unused_workspace_dep_errors(root), [])

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            _write_manifest(root, ".", '[workspace]\nmembers = ["crates/*"]\n')
            self.assertEqual(unused_workspace_dep_errors(root), [])

    def test_check_structure_main_fails_on_unused_workspace_dep(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            _write_manifest(
                root,
                ".",
                """[workspace]
members = ["crates/*"]

[workspace.dependencies]
orphan-dep = "1"
""",
            )
            stderr = io.StringIO()
            with (
                patch.object(checks, "ROOT", root),
                patch.object(checks, "WORKSPACES", ()),
                patch.object(checks, "entries", return_value=[]),
                patch.object(checks, "workspace_errors", return_value=[]),
                patch("sys.stderr", stderr),
            ):
                code = checks.main()
            self.assertEqual(code, 1)
            self.assertIn("orphan-dep", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
