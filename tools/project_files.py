"""供检查工具共用的源码树遍历。显式报告链接，不跟随链接读取内容。"""

import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
WORKSPACES = (Path("."), Path("network"), Path("client"))


def entries(root):
    for folder, dirs, files in os.walk(root):
        base = Path(folder)
        excluded = {".git", "__pycache__"}
        if base.relative_to(root) in WORKSPACES:
            excluded.add("target")
        # 仅跳过工作区自己的构建目录，源码中同名子目录照常检查。
        dirs[:] = sorted(set(dirs) - excluded)
        for name in dirs:
            if (base / name).is_symlink():
                yield base / name
        for name in sorted(files):
            path = base / name
            if path.is_symlink() or path.is_file():
                yield path


def changed(root, base, full_if=()):
    """相对 base 分叉点改过和新增的文件（含未提交、未跟踪的，不含删除的和链接）。

    full_if 里的文件改了，或算不出改动（没有那个提交、不是仓库）时返回 None，由调用方查全部。
    """
    def git(*args):
        return subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=True).stdout

    try:
        fork = git("merge-base", base, "HEAD").strip()
        names = set(git("diff", "--name-only", "-z", "--no-renames", fork).split("\0"))
        names |= set(git("ls-files", "-z", "--others", "--exclude-standard").split("\0"))
    except (OSError, subprocess.CalledProcessError):
        return None
    if names & set(full_if):
        return None
    paths = (root / name for name in sorted(names) if name)
    return [path for path in paths if path.is_file() and not path.is_symlink()]
