"""几张旧总表只减不增：新条目写主题文件，几条线才不会撞在一起。"""

import json
import unittest

from project_files import ROOT

DATA = ROOT / "crates/mw-content/data"
# 2026-12-27 时的条数。删了条目可以顺手调小，不许调大。
LIMITS = {"names-zh.json": 2816, "disposal.json": 58, "fluids.json": 161}


def size(value):
    """表里所有数组元素和叶子条目的总数。"""
    if isinstance(value, dict):
        return sum(size(v) for v in value.values()) if any(isinstance(v, (dict, list)) for v in value.values()) else len(value)
    return len(value) if isinstance(value, list) else 1


class FrozenTablesTest(unittest.TestCase):
    def test_old_tables_do_not_grow(self):
        for name, limit in LIMITS.items():
            count = size(json.loads((DATA / name).read_text(encoding="utf-8")))
            self.assertLessEqual(
                count, limit,
                f"data/{name} 又加了条目。新条目写 data/topics/<主题>.json（见那里的 README），不要加进这张总表。")


if __name__ == "__main__":
    unittest.main()
