"""可选桌面渲染库的来源检查不需要编译器、显卡或网络。"""
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from project_files import ROOT


HERE = ROOT / "client/native"
SPEC = spec_from_file_location("renderer_source", HERE / "renderer_source.py")
source = module_from_spec(SPEC)
SPEC.loader.exec_module(source)


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], encoding="utf-8").strip()


def checkout(root, algorithm):
    root.mkdir()
    git(root, "init", "-q", f"--object-format={algorithm}")
    (root / "file").write_bytes(b"fixture")
    git(root, "add", "file")
    git(root, "-c", "user.name=fixture", "-c", "user.email=test@localhost",
        "commit", "--no-gpg-sign", "-qm", "test")
    return git(root, "rev-parse", "HEAD")


class SourceTest(unittest.TestCase):
    def test_repository_pins_the_mirror_even_without_checkout(self):
        pins = json.loads((HERE / "renderer.lock").read_text(encoding="utf-8"))
        self.assertRegex(pins["sha1"], "^[a-f0-9]{40}$")
        self.assertRegex(pins["sha256"], "^[a-f0-9]{64}$")
        self.assertEqual(git(HERE, "ls-files", "--stage", "--", "renderer"),
                         f"160000 {pins['sha256']} 0\trenderer")
        self.assertEqual(git(ROOT, "config", "-f", ".gitmodules", "submodule.renderer.path"),
                         "client/native/renderer")

        decision = (ROOT / "docs/decisions/0020-render-host.md").read_text(encoding="utf-8")
        for revision in pins.values():
            self.assertIn(f"`{revision}`", decision)

    def test_external_checkout_and_dirty_or_wrong_versions(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            here = root / "native"
            other = root / "local renderer"
            here.mkdir()
            pinned = checkout(other, "sha1")
            lock = here / "renderer.lock"
            lock.write_text(json.dumps({"sha1": pinned}))
            self.assertEqual(source.check(other, offline=True, here=here)["sha1"], pinned)
            (other / "local").touch()
            with self.assertRaises(SystemExit):
                source.check(other, offline=True, here=here)
            self.assertTrue((other / "local").exists())
            (other / "local").unlink()
            lock.write_text(json.dumps({"sha1": "0" * 40}))
            with self.assertRaises(SystemExit):
                source.check(other, offline=True, here=here)
            self.assertEqual(git(other, "rev-parse", "HEAD"), pinned)

    def test_offline_missing_and_mismatched_gitlink(self):
        with tempfile.TemporaryDirectory() as tmp:
            here = Path(tmp).resolve()
            git(here, "init", "-q", "--object-format=sha256")
            module = here / "renderer"
            external = here / "separate"
            pinned = checkout(external, "sha256")
            git(here, "update-index", "--add", "--cacheinfo", f"160000,{pinned},renderer")
            lock = here / "renderer.lock"
            lock.write_text(json.dumps({"sha256": pinned}))
            with self.assertRaisesRegex(SystemExit, "submodule update"):
                source.check(module, offline=True, here=here)
            self.assertFalse(module.exists())
            external.rename(module)
            self.assertEqual(source.check(module, offline=True, here=here)["sha256"], pinned)
            lock.write_text(json.dumps({"sha256": "0" * 64}))
            with self.assertRaisesRegex(SystemExit, "renderer.lock"):
                source.check(module, offline=False, here=here)
            self.assertEqual(git(module, "rev-parse", "HEAD"), pinned)
