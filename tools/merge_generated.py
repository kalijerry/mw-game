#!/usr/bin/env python3
"""合并主干时生成文件冲突：不手工解，重新生成。

    git merge origin/main          报冲突
    （先解完其他文件）
    python3 -B tools/merge_generated.py

默认材质包的方块表和图标表由 gen_default_pack.py、gen_modern_pack.py 写出（要 Pillow 和 numpy），
走格表由客户端测试 walk_shapes 写出（要编译客户端）。生成完把这些文件记为已解决，提交由你来做。

宿主依赖名单和玩法包特性清单改成了一行一个。分支上按旧写法改过的、撞了的，这里一并挪过去。

`Cargo.lock` 撞了的取主干版本再按合好的清单补齐，先解完各 `Cargo.toml`。

代码地图、内容总表和总览里的模块数字已经不进仓库。分支上改过它们、和主干撞了的，这里直接处理掉。
"""

import io
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import merge_registries as registries

ROOT = Path(__file__).resolve().parents[1]
BLOCK_TABLE = "network/src/authority/block_table/"
WALK = (BLOCK_TABLE + "walk_links.txt", BLOCK_TABLE + "walk_shapes.txt")
PACKS = ("assets/packs/default/blocks.json", "assets/packs/default/models/icons.json")
# 主干已经删掉、改为现做的文件。
DROPPED = ("docs/code-map.md", "docs/design/content/volume/table.md")
OVERVIEW = "docs/overview/README.md"
# 总览里原来那段带标记的模块数字。
NUMBERS = re.compile(r"<!-- arch-overview:start -->.*?<!-- arch-overview:end -->", re.S)


def git(*args, binary=False):
    return subprocess.run(["git", "-c", "core.quotepath=off", *args], cwd=ROOT, capture_output=True,
                          text=not binary, check=True).stdout


def plan(unmerged):
    """冲突文件分成：(能重新生成的, 要先手工解的, 要不要重写走格表)。"""
    pack = [f for f in unmerged if f in PACKS or (f.startswith("assets/packs/") and f.endswith(".png"))]
    walk = [f for f in unmerged if f in WALK]
    rest = [f for f in unmerged if f not in pack and f not in walk]
    # 方块表变了，走格表也可能跟着变。
    return pack + walk, rest, bool(walk) or PACKS[0] in pack


def merge_overview(base, ours, theirs):
    """主干删掉了数字段：两边旧版本里的那段换成主干现在的那一行再三方合并。合不干净返回 None。"""
    marker = "包数、依赖边数随时在变"
    line = next((x for x in theirs.splitlines() if x.startswith(marker)), None)
    if line is None:
        return None
    with tempfile.TemporaryDirectory() as tmp:
        paths = []
        for name, text in (("ours", ours), ("base", base), ("theirs", theirs)):
            path = Path(tmp) / name
            path.write_text(NUMBERS.sub(lambda _: line, text), encoding="utf-8", newline="\n")
            paths.append(str(path))
        done = subprocess.run(["git", "merge-file", "-p", *paths], capture_output=True)
    return done.stdout.decode("utf-8") if done.returncode == 0 else None


def settle_docs(unmerged):
    """处理不再进仓库的文档冲突，返回剩下的冲突文件。"""
    left = []
    for path in unmerged:
        if path in DROPPED:
            git("rm", "-q", "--cached", "--", path)
            print(f"{path} 已不进仓库，按删除处理")
            continue
        if path == OVERVIEW:
            merged = merge_overview(*(git("show", f":{stage}:{path}") for stage in (1, 2, 3)))
            if merged is not None:
                (ROOT / path).write_text(merged, encoding="utf-8", newline="\n")
                git("add", "--", path)
                print(f"{path} 已合好")
                continue
        left.append(path)
    return left


def put(path, text):
    (ROOT / path).write_text(text, encoding="utf-8", newline="\n")
    git("add", "--", path)
    print(f"{path} 已合好")


def settle_registries(unmerged):
    """解登记表冲突，返回剩下的冲突文件。"""
    left = []
    for path in unmerged:
        solved = None
        if path.startswith(registries.HOST_DIR) or path in registries.HANDLED:
            sides = [git("show", f":{stage}:{path}") for stage in (1, 2, 3)]
            if path.startswith(registries.HOST_DIR):
                solved = {path: registries.merge_names(*sides)}
            else:
                solved = registries.resolve(path, *sides)
        if solved is None:
            left.append(path)
            continue
        for name, value in solved.items():
            if isinstance(value, tuple):
                added, removed = value
                names = set((ROOT / name).read_text(encoding="utf-8").split()) | added
                value = "".join(f"{x}\n" for x in sorted(names - removed))
            put(name, value)
    return left


def settle_locks(unmerged):
    """锁文件冲突：取主干版本，让构建工具按合好的清单补齐。返回剩下的冲突文件。

    清单本身还没解完时原样返回，免得按带冲突标记的清单去算。
    """
    locks = [f for f in unmerged if Path(f).name == "Cargo.lock"]
    if any(Path(f).name == "Cargo.toml" for f in unmerged):
        return unmerged
    for path in locks:
        git("checkout", "--theirs", "--", path)
        subprocess.run(["cargo", "metadata", "--format-version", "1"], cwd=(ROOT / path).parent,
                       stdout=subprocess.DEVNULL, check=True)
        git("add", "--", path)
        print(f"{path} 已按清单重新算好")
    return [f for f in unmerged if f not in locks]


def same_picture(path):
    """和暂存区里的图像素相同，只是压缩写法不同。"""
    from PIL import Image

    old = Image.open(io.BytesIO(git("show", f":{path}", binary=True))).convert("RGBA")
    new = Image.open(ROOT / path).convert("RGBA")
    return old.size == new.size and old.tobytes() == new.tobytes()


def main():
    unmerged = git("diff", "--name-only", "--diff-filter=U").splitlines()
    generated, rest, walk = plan(settle_locks(settle_registries(settle_docs(unmerged))))
    if rest:
        print("先手工解完这些文件并 git add，再运行本工具：\n  " + "\n  ".join(rest))
        return 1
    if not generated:
        print("没有需要重新生成的冲突文件。")
        return 0
    # 先取主干版本，免得冲突标记让生成脚本读不了。
    for path in generated:
        git("checkout", "--theirs", "--", path)
    for tool in ("tools/gen_default_pack.py", "tools/gen_modern_pack.py"):
        print(f"运行 {tool}", flush=True)
        subprocess.run([sys.executable, "-B", tool], cwd=ROOT, check=True)
    if walk:
        print("重写走格表（编译客户端，要几分钟）", flush=True)
        subprocess.run(["cargo", "test", "-q", "--locked", "-p", "mw-play", "--test", "walk_shapes"],
                       cwd=ROOT / "client", env={**os.environ, "MW_WRITE_SHAPES": "1"}, check=True)
    changed = git("diff", "--name-only").splitlines()
    noise = [f for f in changed if f.endswith(".png") and f not in generated and same_picture(f)]
    if noise:
        git("checkout", "-q", "--", *noise)
    new = git("ls-files", "--others", "--exclude-standard", "--", "assets/packs").splitlines()
    touched = sorted({*generated, *git("diff", "--name-only").splitlines(), *new})
    git("add", "--", *touched)
    print(f"已重新生成并暂存 {len(touched)} 个文件。检查后 git commit。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
