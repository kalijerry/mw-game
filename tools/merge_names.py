#!/usr/bin/env python3
"""中文名称表 names-zh.json 的整理与冲突解决。

用法（在仓库根目录）：python3 -B tools/merge_names.py
  合主干时这个文件冲突：按键把两边的改动合起来并 git add，之后照常处理其余冲突、提交。
  没有冲突：把文件整理成一条一行、按键排序。
两边把同一个键改成不同的值时报出这些键，不写文件。
"""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAMES = "crates/mw-content/data/names-zh.json"


def render(table):
    """一条一行、按键排序：两个分支各加各的名字时落在不同位置，少撞冲突。"""
    lines = [f"{json.dumps(key, ensure_ascii=False)}: {json.dumps(table[key], ensure_ascii=False)}"
             for key in sorted(table)]
    return "{\n" + ",\n".join(lines) + "\n}\n"


def combine(base, ours, theirs):
    """按键三方合并，返回（结果，两边改得不一样的键）。"""
    merged, clashes = {}, []
    for key in base.keys() | ours.keys() | theirs.keys():
        old, mine, other = base.get(key), ours.get(key), theirs.get(key)
        if mine != old and other != old and mine != other:
            clashes.append(key)
        value = mine if mine != old else other
        if value is not None:
            merged[key] = value
    return merged, sorted(clashes)


def stage(number):
    """合并冲突时索引里的版本：1 共同祖先、2 本分支、3 合进来的一边；没有返回 None。"""
    done = subprocess.run(["git", "show", f":{number}:{NAMES}"], cwd=ROOT, capture_output=True, encoding="utf-8")
    return json.loads(done.stdout) if done.returncode == 0 else None


def main():
    path = ROOT / NAMES
    ours, theirs = stage(2), stage(3)
    conflicted = ours is not None and theirs is not None
    if conflicted:
        table, clashes = combine(stage(1) or {}, ours, theirs)
        if clashes:
            print("两边改得不一样，手工决定：" + "、".join(clashes))
            return 1
    else:
        table = json.loads(path.read_text(encoding="utf-8"))
    path.write_text(render(table), encoding="utf-8", newline="\n")
    if conflicted:
        subprocess.run(["git", "add", NAMES], cwd=ROOT, check=True)
    print(f"{NAMES} 已{'合并' if conflicted else '整理'}，共 {len(table)} 条")
    return 0


if __name__ == "__main__":
    sys.exit(main())
