#!/usr/bin/env python3
"""把 `art/` 里的原件生成到游戏实际读的文件里。画师只交原件，这一步由维护方跑。

    python3 -B tools/sync_art.py            # 生成；之后用 git status 看改了什么
    python3 -B tools/sync_art.py --check    # 在临时工作树里试生成当前提交，列出没同步的文件

要 Pillow 和 numpy（版本见材质包一致性工作流），约三分钟。"""
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# 按顺序跑；手持器具和建筑清单各有自己的转回命令，其余由生成脚本直接读 art/。
STEPS = (("held_model.py", "apply"), ("gen_bodies.py",), ("gen_default_pack.py",), ("gen_modern_pack.py",))


def commands(root):
    """仓库 → 要依次执行的脚本及参数。"""
    for script, *args in STEPS:
        yield [f"tools/{script}", *args]
    for model in sorted((root / "art" / "buildings").glob("*.bbmodel")):
        yield ["tools/blueprint_model.py", "import", str(model)]


def git(root, *args):
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=True).stdout


def generate(root):
    for command in commands(root):
        done = subprocess.run([sys.executable, "-W", "ignore", "-B", *command], cwd=root, capture_output=True,
                              text=True)
        if done.returncode:
            sys.exit(f"{' '.join(command)} 失败：\n{done.stdout[-2000:]}{done.stderr[-4000:]}")


def stale(root):
    """当前提交里没跟上原件的文件。在临时工作树里生成，不动手头的改动。"""
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder) / "tree"
        git(root, "worktree", "add", "-q", "--detach", str(copy), "HEAD")
        try:
            generate(copy)
            return git(copy, "status", "--porcelain", "--untracked-files=all").splitlines()
        finally:
            git(root, "worktree", "remove", "--force", str(copy))


def main(args):
    if args == ["--check"]:
        changed = stale(ROOT)
        if changed:
            print("\n".join(changed))
            sys.exit(f"{len(changed)} 个文件和原件不一致，运行 tools/sync_art.py 后提交。")
        print("成品和原件一致。")
    elif not args:
        generate(ROOT)
        print(git(ROOT, "status", "--short") or "没有变化。")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
