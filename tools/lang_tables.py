#!/usr/bin/env python3
"""内置语言表的读法：主表 `lang/<语言>.txt` 加按主题分的 `lang/<语言>/*.txt`。

新词条写主题文件，主表只减不增。已经写进主表的新词条用下面的命令挪走：

    python3 -B tools/lang_tables.py move <主题>
"""

import re
import sys

from project_files import ROOT

LANG_DIR = "assets/packs/default/lang"
LOCALES = ("zh_cn", "en_us")
# 一行词条的键。
KEY = r"(?m)^[ \t]*([a-z0-9_.:-]+)[ \t]*="


def lang_files(locale, root=ROOT):
    """这种语言的全部文件，主表在前。"""
    base = root / LANG_DIR
    return [base / f"{locale}.txt", *sorted((base / locale).glob("*.txt"))]


def read_lang(locale, root=ROOT):
    """拼起来的全部词条，和编进游戏的内容一致。"""
    texts = (path.read_text(encoding="utf-8") for path in lang_files(locale, root) if path.is_file())
    return "".join(text if text.endswith("\n") else text + "\n" for text in texts)


def merge_lang(locale, parse, root=ROOT):
    """逐个文件用 `parse(文本, 文件名)` 解析再合成一张，跨文件重复的键也报错。"""
    entries, errors = {}, []
    for path in lang_files(locale, root):
        name = path.relative_to(root).as_posix()
        found, bad = parse(path.read_text(encoding="utf-8"), name)
        errors.extend(bad)
        errors.extend(f"{name}: duplicate key '{key}'" for key in sorted(set(found) & set(entries)))
        entries.update(found)
    return entries, errors


def split_added(before, after):
    """把 `after` 里 `before` 没有的词条行拆出来，返回（留在主表的内容，挪走的行）。"""
    old = set(re.findall(KEY, before))
    kept, moved = [], []
    for line in after.splitlines(keepends=True):
        found = re.match(KEY, line)
        if found and found[1] not in old:
            moved.append(line.rstrip("\n") + "\n")
        else:
            kept.append(line)
    return "".join(kept), moved


def move(topic, before_of, root=ROOT):
    """把两张主表里新增的词条挪到 `lang/<语言>/<topic>.txt`，返回挪了多少行。"""
    count = 0
    for locale in LOCALES:
        main = root / LANG_DIR / f"{locale}.txt"
        before = before_of(f"{LANG_DIR}/{locale}.txt")
        if before is None:
            continue
        kept, moved = split_added(before, main.read_text(encoding="utf-8"))
        if not moved:
            continue
        target = root / LANG_DIR / locale / f"{topic}.txt"
        target.parent.mkdir(exist_ok=True)
        have = target.read_text(encoding="utf-8") if target.is_file() else ""
        target.write_text(have + "".join(moved), encoding="utf-8", newline="\n")
        main.write_text(kept, encoding="utf-8", newline="\n")
        count += len(moved)
    return count


def main(argv):
    if len(argv) != 2 or argv[0] != "move" or not re.fullmatch(r"[a-z0-9_]+", argv[1]):
        print(__doc__)
        return 2
    from test_frozen_tables import base_commit, git

    base = base_commit()
    if base is None:
        print("找不到基线：先 git fetch origin main。")
        return 1
    count = move(argv[1], lambda path: git("show", f"{base}:{path}"))
    print(f"挪了 {count} 行到 {LANG_DIR}/<语言>/{argv[1]}.txt")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
