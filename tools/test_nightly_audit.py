"""离线检查滚动版自查报告合并与发布，不启动游戏或连接发布服务。"""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

TOOLS = Path(__file__).resolve().parent / "nightly"
PARTS = ("audit-world", "audit-blocks-a", "audit-blocks-b")
SHA = "a" * 40
NAME = "mw-audit-report"


class NightlyAudit(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.parts = self.root / "audit parts"
        self.archive = self.root / f"{NAME}.zip"

    def prepare(self, failures=()):
        for group in PARTS:
            folder = self.parts / group
            folder.mkdir(parents=True)
            failed = group in failures
            line = "**FAIL**" if failed else "ok"
            (folder / "REPORT.md").write_text(
                f"# 自查报告\n\n失败 {int(failed)} 项。\n\n## {group}\n- {line}　检查 {group}\n",
                encoding="utf-8")
            (folder / f"{group}.png").write_bytes(group.encode())

    def merge(self):
        script = TOOLS / "audit_report.py"
        self.assertTrue(script.is_file(), script)
        return subprocess.run([sys.executable, "-B", script, self.parts, SHA],
                              cwd=self.root, capture_output=True, text=True)

    def check_report(self, failures):
        self.prepare(failures)
        result = self.merge()
        self.assertEqual(result.returncode, int(bool(failures)), result.stderr)
        with zipfile.ZipFile(self.archive) as z:
            self.assertEqual(z.read(f"{NAME}/BUILD.txt").decode().strip(), f"commit {SHA}")
            report = z.read(f"{NAME}/REPORT.md").decode()
            self.assertEqual(report.count("# 自查报告"), 1)
            self.assertIn(f"失败 {len(failures)} 项。", report)
            self.assertEqual(report.count("**FAIL**"), len(failures))
            for group in PARTS:
                self.assertIn(f"检查 {group}", report)
                self.assertEqual(z.read(f"{NAME}/{group}.png"), group.encode())

    def test_success(self):
        self.check_report(())

    def test_failures_still_include_all_groups(self):
        self.check_report((PARTS[0], PARTS[2]))

    def test_missing_group_prevents_zip(self):
        self.prepare()
        (self.parts / PARTS[1]).rename(self.root / "omitted")
        self.assertNotEqual(self.merge().returncode, 0)
        self.assertFalse(self.archive.exists())

    def test_missing_report_prevents_zip(self):
        self.prepare()
        (self.parts / PARTS[2] / "REPORT.md").unlink()
        self.assertNotEqual(self.merge().returncode, 0)
        self.assertFalse(self.archive.exists())

    def test_duplicate_image_prevents_zip(self):
        self.prepare()
        (self.parts / PARTS[1] / f"{PARTS[0]}.png").write_bytes(b"duplicate")
        self.assertNotEqual(self.merge().returncode, 0)
        self.assertFalse(self.archive.exists())

    @unittest.skipUnless(os.name == "posix", "需要 bash")
    def test_publish_only_current_commit_and_note_only_failures(self):
        gh = self.root / "gh"
        gh.write_text("""#!/bin/bash
case "$*" in
    'release view nightly --json targetCommitish --jq .targetCommitish') echo "$CURRENT" ;;
    'release view nightly --json body --jq .body') echo 原发布说明 ;;
    'release upload nightly mw-audit-report.zip --clobber') echo upload >> actions ;;
    'release edit nightly --notes-file '*) cat "$5" >> actions ;;
    *) exit 99 ;;
esac
""", encoding="utf-8")
        gh.chmod(0o755)
        # 限定离线命令，防止意外走进安装依赖或下载程序的分支。
        for command in ("bash", "cat", "dirname"):
            (self.root / command).symlink_to(shutil.which(command))
        self.archive.touch()
        actions = self.root / "actions"
        for current, status in [(SHA, 0), (SHA, 1), ("b" * 40, 0), ("b" * 40, 1)]:
            with self.subTest(current=current, status=status):
                actions.write_text("")
                env = dict(os.environ, CURRENT=current, PATH=str(self.root))
                subprocess.run(["bash", TOOLS / "audit.sh", "publish", SHA, str(status)],
                               cwd=self.root, env=env, check=True)
                result = actions.read_text(encoding="utf-8")
                if current == SHA and status:
                    self.assertEqual(result.count("upload"), 1)
                    self.assertIn("原发布说明", result)
                    self.assertIn("失败", result)
                    self.assertIn(self.archive.name, result)
                else:
                    self.assertEqual(result, "upload\n" if current == SHA else "")
