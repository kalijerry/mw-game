"""只把「原件改动带来的那部分」成品变化搬进当前工作区。

整个生成会连带改掉别人手工登记在成品目录里的东西，所以每日同步不直接用整个生成的结果：在两棵临时工作树里
各生成一次：一棵用现在的原件，一棵用上次同步时的原件，脚本都是现在的，两者的差才是原件带来的，三方合并进来。"""
import re
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def git(root, *args, text=True):
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=text).stdout


def blob(root, tree, path):
    """那棵树里这个文件的内容；没有就是 `None`。"""
    done = subprocess.run(["git", "-C", str(root), "cat-file", "blob", f"{tree}:{path}"], capture_output=True)
    return done.stdout if done.returncode == 0 else None


def merged(ours, base, theirs):
    """按行三方合并；合不起来返回 `None`。"""
    with tempfile.TemporaryDirectory() as folder:
        files = [Path(folder) / name for name in ("ours", "base", "theirs")]
        for file, content in zip(files, (ours, base, theirs)):
            file.write_bytes(content)
        done = subprocess.run(["git", "merge-file", "-p", *map(str, files)], capture_output=True)
    return done.stdout if done.returncode == 0 else None


def resolve(path, ours, base, theirs):
    """`(新内容或 None 表示删掉, 要不要人看)`。`ours` 现在的成品，`base`/`theirs` 旧、新原件各生成的结果。"""
    if theirs is None:
        return (None, False) if ours == base else (ours, ours is not None)
    if ours is None or ours in (base, theirs) or base is None or path.endswith(".png"):
        return theirs, False
    both = merged(ours, base, theirs)
    return (ours, True) if both is None else (both, False)


def apply(root, before, after):
    """把两棵树之间（`art/` 以外）的差搬进 `root`，返回合不进去、留着原样的文件。"""
    unsure = []
    names = git(root, "diff", "--name-only", "--no-renames", "-z", before, after, "--", ".", ":!art")
    for path in filter(None, names.split("\0")):
        target = root / path
        ours = target.read_bytes() if target.is_file() else None
        content, ask = resolve(path, ours, blob(root, before, path), blob(root, after, path))
        if ask:
            unsure.append(path)
        if content is None:
            target.unlink(missing_ok=True)
        elif content != ours:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(content)
    return unsure


def keep(root, old, error):
    """旧树缺了脚本非要不可的原件时，把现在的那份放回去；返回放回的路径，没有可放的返回空。"""
    wanted = [p for p in dict.fromkeys(re.findall(r"art/[\w./-]+\.bbmodel", error))
              if not (old / p).exists() and (root / p).is_file()]
    for path in wanted:
        sidecar = str(Path(path).with_suffix(".json"))
        git(old, "checkout", "-q", "HEAD", "--", path, *([sidecar] if (root / sidecar).is_file() else []))
    return wanted


def baseline(root, old, generate):
    """生成旧树，返回为了让脚本跑通而保持现状的原件。"""
    kept = []
    while True:
        try:
            generate(old)
            return kept
        except SystemExit as error:
            more = keep(root, old, str(error))
            if not more:
                raise
            kept += more
            git(old, "checkout", "-q", "HEAD", "--", ".", ":!art")
            git(old, "clean", "-fdq", "--", ".", ":!art")


def sync(root, last, generate):
    """`generate(树根)` 在那棵树里跑生成脚本。`last` 是上次同步记下的提交。

    旧树只把原件退回 `last`，脚本和现在一样，别人改脚本带来的差别不会混进来。
    返回（合不进去的成品，没退回、它们的成品要人工核对的原件）。"""
    with tempfile.TemporaryDirectory() as folder:
        now, old = Path(folder) / "now", Path(folder) / "old"
        try:
            for tree in (now, old):
                git(root, "worktree", "add", "-q", "--detach", str(tree), "HEAD")
            shutil.rmtree(old / "art")
            git(old, "checkout", "-q", last, "--", "art")
            with ThreadPoolExecutor(2) as pool:
                before = pool.submit(baseline, root, old, generate)
                pool.submit(generate, now).result()
                kept = before.result()
            trees = []
            for tree in (old, now):
                git(tree, "add", "-A")
                trees.append(git(tree, "write-tree").strip())
            return apply(root, *trees), kept
        finally:
            for tree in (now, old):
                if tree.exists():
                    git(root, "worktree", "remove", "--force", str(tree))
