"""仓库检查只遍历游戏自身源码，子模块边界来自索引。"""

from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from project_files import entries, submodule_paths


class SubmoduleBoundary(unittest.TestCase):
    def test_only_gitlinks_are_external(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            foreign = root / "client/lib with space"
            local = root / "client/regular"
            for d in (foreign, local):
                d.mkdir(parents=True)
                (d / "source.py").touch()
            (local / ".git").mkdir()
            (root / ".gitmodules").write_text('[submodule "lib"]\n\tpath = client/lib with space\n')
            # 仅添加声明、放一个同名目录或把嵌套仓库放进去都不能隐藏自己的文件。
            self.assertIn(foreign / "source.py", set(entries(root)))
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            self.assertIn(foreign / "source.py", set(entries(root)))
            oid = subprocess.check_output(["git", "hash-object", "--stdin"], cwd=root, input=b"").strip().decode()
            subprocess.run(["git", "update-index", "--add", "--cacheinfo",
                            f"160000,{oid},client/lib with space"], cwd=root, check=True)
            self.assertEqual(submodule_paths(root), {foreign})
            files = set(entries(root))
            self.assertNotIn(foreign / "source.py", files)
            self.assertIn(local / "source.py", files)
            self.assertIn(root / ".gitmodules", files)
            with patch("project_files.subprocess.run", side_effect=OSError):
                self.assertIn(foreign / "source.py", set(entries(root)))
