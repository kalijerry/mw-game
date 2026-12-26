"""离线验证滚动测试版的原生编译缓存，沿用实际校验和解包流程。"""

import hashlib
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile
import unittest


SCRIPT = Path(__file__).parent / "nightly/compiler_cache.sh"


class NightlyCache(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="nightly cache ")
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name).resolve()
        self.output = root / "env"
        self.workspace = root / "work"
        self.workspace.mkdir()
        self.marker = root / "started"
        self.env = dict(os.environ, RUNNER_OS="Windows", RUNNER_ARCH="X64", MW_WIN_CROSS="",
                        RUNNER_TEMP=str(root), WORK=str(self.workspace),
                        PATH=f"{root}:{os.environ['PATH']}",
                        GH_TOKEN="test", MARKER=str(self.marker), FAIL="")
        self.program(root / "cygpath", 'realpath "$2"')
        self.program(root / "gh", """
[[ "$*" == "release download -R mozilla/sccache v0.23.0 -p sccache-v0.23.0-x86_64-pc-windows-msvc.tar.gz" ]]
[[ "$GH_TOKEN" == test && "$FAIL" != download ]]
cp "$RUNNER_TEMP/archive" "$7"
if [[ "$FAIL" == digest ]]; then echo bad >> "$7"; fi
""")
        tool = root / "sccache.exe"
        self.program(tool, """
[[ -z "${GH_TOKEN:-}" && "$1" == --start-server ]]
[[ "$SCCACHE_DIR" == "$WORK/.nightly-cache" && "$SCCACHE_CACHE_SIZE" == 350M ]]
[[ "$FAIL" != startup ]]
touch "$MARKER"
""")
        archive = root / "archive"
        with tarfile.open(archive, "w:gz") as tar:
            tar.add(tool, "sccache-v0.23.0-x86_64-pc-windows-msvc/sccache.exe")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        code, count = re.subn(r"sha=[0-9a-f]{64}\b", f"sha={digest}", SCRIPT.read_text())
        self.assertEqual(count, 1)
        self.script = root / "setup.sh"
        self.script.write_text(code)

    @staticmethod
    def program(path, body):
        path.write_text("#!/bin/bash\nset -eu\n" + body + "\n")
        path.chmod(0o755)

    def execute(self, **env):
        return subprocess.run(["bash", str(self.script), str(self.output)], cwd=self.workspace,
                              env=dict(self.env, **env), check=True, text=True, capture_output=True).stdout

    def test_verified_wrapper_runs_outside_cache(self):
        self.execute()
        self.assertTrue(self.marker.exists())
        values = dict(line.split("=", 1) for line in self.output.read_text().splitlines())
        self.assertEqual(values["SCCACHE_DIR"], str(self.workspace / ".nightly-cache"))
        self.assertEqual(values["SCCACHE_CACHE_SIZE"], "350M")
        self.assertEqual(values["SCCACHE_IGNORE_SERVER_IO_ERROR"], "1")
        wrapper = Path(values["RUSTC_WRAPPER"])
        self.assertTrue(wrapper.is_absolute() and wrapper.is_file())
        self.assertFalse(wrapper.is_relative_to(self.workspace))

    def test_failure_keeps_original_compiler(self):
        for failure in ("download", "digest", "startup"):
            with self.subTest(failure=failure):
                self.assertIn("::warning::", self.execute(FAIL=failure))
                self.assertFalse(self.marker.exists())
                self.assertFalse(self.output.exists())

    def test_only_native_windows_x64(self):
        for env in (dict(RUNNER_OS="Linux"), dict(RUNNER_ARCH="ARM64"), dict(MW_WIN_CROSS="1")):
            with self.subTest(env=env):
                self.assertEqual(self.execute(**env), "")
                self.assertFalse(self.marker.exists())
                self.assertFalse(self.output.exists())
