"""几张旧总表只减不增：新条目写主题文件，几条线才不会撞在一起。

只拦本 PR 自己新增的条目（和它的基线比），不记总数：总数上限会让先后合入的两个 PR 把主干弄红。
主干上的运行没有基线可比，直接跳过。
"""

import json
import re
import subprocess
import unittest

from lang_tables import KEY, LANG_DIR, LOCALES
from project_files import ROOT

DATA = "crates/mw-content/data/"
TOPICS = "新条目写 data/topics/<主题>.json"
TABLES = ("names-zh.json", "disposal.json", "fluids.json")
# 旧登记清单：(文件, 认出一条的写法，第一组是它的身份, 新条目写哪里)。
LISTS = (
    ("client/play/src/sources/given.rs", r'"([^"]+)" [A-Z]\w+ "[^"]+";', TOPICS + " 的 given"),
    ("crates/mw-content/src/chem_extra.rs", r'include_str!\("(\.\./data/[^"]+)"\)', TOPICS + " 的 fluid_recipes"),
    ("crates/mw-content/src/content_shell.rs", r'include_str!\("(\.\./data/[^"]+)"\)', TOPICS + " 的 machines 和 fluid_recipes"),
    *(
        (f"{LANG_DIR}/{locale}.txt", KEY, f"新词条写 {LANG_DIR}/{locale}/<主题>.txt（已经写了就运行 python3 -B tools/lang_tables.py move <主题>）")
        for locale in LOCALES
    ),
)


def table_entries(text):
    """总表里每个条目的身份：对象的键，数组里的元素。"""
    found = set()

    def walk(value, path):
        if isinstance(value, dict):
            for key, child in value.items():
                found.add((path, key))
                walk(child, f"{path}/{key}")
        elif isinstance(value, list):
            found.update((path, json.dumps(item, sort_keys=True, ensure_ascii=False)) for item in value)

    walk(json.loads(text), "")
    return found


def added(before, after, entry=None):
    """`after` 比 `before` 多出的条目；`entry` 为空时按 JSON 总表认。"""
    read = table_entries if entry is None else (lambda text: set(re.findall(entry, text)))
    return sorted(read(after) - read(before))


def git(*args):
    done = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, encoding="utf-8")
    return done.stdout if done.returncode == 0 else None


def base_commit(run=git):
    """本次改动的基线；没有可比的返回 None。

    本机取和远端主干的分叉点。检查机上的 PR 检出是“基线 + 本分支”的合并提交，没有远端主干引用，
    取第一个父提交；主干上的运行分叉点就是自己，比不出新增。
    """
    found = run("merge-base", "HEAD", "origin/main")
    if found:
        return found.strip()
    return "HEAD^1" if run("rev-parse", "--verify", "-q", "HEAD^2") else None


class FrozenTablesTest(unittest.TestCase):
    def test_this_change_adds_nothing_to_the_old_tables(self):
        base = base_commit()
        if base is None:
            self.skipTest("没有基线可比")
        files = [(DATA + name, None, TOPICS + "（见那里的 README）") for name in TABLES] + list(LISTS)
        for path, entry, where in files:
            before = git("show", f"{base}:{path}")
            if before is None:
                continue
            new = added(before, (ROOT / path).read_text(encoding="utf-8"), entry)
            self.assertEqual(new, [], f"{path} 又加了条目。{where}，不要加进这张旧表。")

    def test_new_entries_are_recognised(self):
        self.assertEqual(added('{"a": "甲"}', '{"a": "乙", "b": "丙"}'), [("", "b")])
        self.assertEqual(added('{"x": ["a"]}', '{"x": ["b"]}'), [("/x", '"b"')])
        entry = LISTS[0][1]
        self.assertEqual(added('"a" World "w";', '"a" Mob "m"; "b" World "w";', entry), ["b"])

    def test_the_base_is_the_fork_point_or_the_first_parent(self):
        self.assertEqual(base_commit(lambda *a: "abc\n"), "abc")
        self.assertEqual(base_commit(lambda *a: None if a[0] == "merge-base" else "def"), "HEAD^1")
        self.assertIsNone(base_commit(lambda *a: None))


if __name__ == "__main__":
    unittest.main()
