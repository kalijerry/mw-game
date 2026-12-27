"""tools/merge_names.py 的合并规则，以及仓库里名称表的格式。"""

import json
import unittest

import merge_names


class MergeNamesTest(unittest.TestCase):
    def test_both_sides_keep_their_additions_and_deletions(self):
        base = {"a": "甲", "b": "乙"}
        merged, clashes = merge_names.combine(base, {"a": "甲", "c": "丙"}, base | {"d": "丁", "a": "子"})
        self.assertEqual((merged, clashes), ({"a": "子", "c": "丙", "d": "丁"}, []))
        self.assertEqual(merge_names.combine(base, base | {"a": "子"}, base | {"a": "丑"})[1], ["a"])

    def test_repository_table_is_one_sorted_entry_per_line(self):
        text = (merge_names.ROOT / merge_names.NAMES).read_text(encoding="utf-8").replace("\r\n", "\n")
        self.assertTrue(text == merge_names.render(json.loads(text)),
                        "名称表要一条一行、按键排序：运行 python3 -B tools/merge_names.py")


if __name__ == "__main__":
    unittest.main()
