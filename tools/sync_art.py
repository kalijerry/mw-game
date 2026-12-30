#!/usr/bin/env python3
"""把 `art/` 里的原件生成到游戏实际读的文件里。画师只交原件，这一步由维护方跑。

    python3 -B tools/sync_art.py            # 整个生成；之后用 git status 看改了什么
    python3 -B tools/sync_art.py --changed  # 每日同步用：只搬进上次同步后原件改动带来的成品变化
    python3 -B tools/sync_art.py --check    # 在临时工作树里整个试生成当前提交，列出没同步的文件

要 Pillow 和 numpy（版本见材质包一致性工作流），整个生成约三分钟。`art/synced.txt` 记着上次同步时的提交。"""
import subprocess
import sys
import tempfile
from pathlib import Path

import sync_art_delta

ROOT = Path(__file__).resolve().parent.parent
# 按顺序跑；手持器具和建筑清单各有自己的转回命令，其余由生成脚本直接读 art/。
STEPS = (("held_model.py", "apply"), ("gen_bodies.py",), ("gen_default_pack.py",), ("gen_modern_pack.py",))


MARK = "art/synced.txt"
PACKS = ("gen_default_pack.py", "gen_modern_pack.py")
# 原件目录 → 它波及的脚本。目录之间互不读对方的产物；建筑按改到的文件单独转回。
AFFECTS = {"items": ("held_model.py",), "machines": ("gen_bodies.py", *PACKS), "ships": ("gen_bodies.py", *PACKS),
           "blocks": PACKS, "textures": PACKS, "creatures": PACKS, "players": PACKS, "buildings": ()}

def commands(root, changed=None):
    """仓库 → 要依次执行的脚本及参数。`changed` 是改过的路径，不给就全部执行。"""
    needed, buildings = set(), sorted((root / "art" / "buildings").glob("*.bbmodel"))
    for path in changed or ():
        top, _, rest = path.partition("/")
        kind = rest.partition("/")[0]
        if top != "art" or path.endswith(".md") or path == MARK:
            continue
        if kind not in AFFECTS:
            return list(commands(root))
        needed.update(AFFECTS[kind])
    if changed is not None:
        buildings = [m for m in buildings if f"art/buildings/{m.name}" in changed]
    steps = [[f"tools/{script}", *args] for script, *args in STEPS if changed is None or script in needed]
    return steps + [["tools/blueprint_model.py", "import", str(model)] for model in buildings]


def git(root, *args):
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=True).stdout


def since_last(root):
    """上次同步后改过的路径和其中删掉的原件；没记过或找不到那个提交时是 `(None, [])`。"""
    try:
        last = (root / MARK).read_text("utf-8").strip()
        lines = git(root, "diff", "--name-status", "--no-renames", last, "HEAD").splitlines()
    except (OSError, subprocess.CalledProcessError):
        return None, []
    changes = [line.split("\t", 1) for line in lines]
    return {path for _, path in changes}, [p for state, p in changes if state == "D" and p.startswith("art/")]


def base(root):
    """记号记主干上的提交：同步分支自己的提交合并时会被压掉，下次就找不到了。"""
    try:
        return git(root, "merge-base", "HEAD", "origin/main")
    except subprocess.CalledProcessError:
        return git(root, "rev-parse", "HEAD")


def generate(root, changed=None):
    for command in commands(root, changed):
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
    elif args in ([], ["--changed"]):
        changed, removed = since_last(ROOT) if args else (None, [])
        head, unsure, kept = base(ROOT), [], []
        if changed is None:
            generate(ROOT)
        elif commands(ROOT, changed):
            unsure, kept = sync_art_delta.sync(ROOT, (ROOT / MARK).read_text("utf-8").strip(),
                                         lambda tree: generate(tree, changed))
        output = git(ROOT, "status", "--porcelain")
        if output:  # 成品没变就不挪记号，免得为它单开一个同步
            (ROOT / MARK).write_text(head, "utf-8")
        print(output or "没有变化。")
        if unsure:
            print("和现有成品合不到一起、保留原样的文件，要人工看：\n" + "\n".join(unsure))
        if kept:
            print("脚本离不开、没法对比的原件，它们的成品要人工核对：\n" + "\n".join(kept))
        if removed:
            print("删掉的原件，它单独生成过的成品要人工核对：\n" + "\n".join(removed))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
