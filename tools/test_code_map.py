"""代码地图的归类、摘要和查找。"""

import unittest
from unittest import mock

import code_map


class CodeMapTest(unittest.TestCase):
    def test_domain_uses_whole_stem_before_first_segment(self):
        self.assertEqual(code_map.domain("mw-mod-power"), "电力")
        self.assertEqual(code_map.domain("mw-space-mesh"), "画面")
        self.assertEqual(code_map.domain("mw-space-brand-new"), "物理与载具")
        self.assertIsNone(code_map.domain("mw-unheard"))

    def test_a_package_declares_its_own_domain(self):
        with mock.patch.dict(code_map.DECLARED, {"mw-unheard": "电力", "mw-wrong": "没有这个领域"}):
            self.assertEqual(code_map.domain("mw-unheard"), "电力")
            self.assertIsNone(code_map.domain("mw-wrong"))

    def test_summary_takes_first_sentence(self):
        text = "//! 读 [`Store`]。第二句。\n//!\n//! 下一段。\n"
        self.assertEqual(code_map.summary(text), "读 `Store`")
        self.assertEqual(code_map.summary("//! Reads a.json\n//! files. More.\n"), "Reads a.json files")

    def test_search_prefers_the_innermost_package(self):
        found = [("mw-scene", "client", "", ""), ("mw-play", "client/play", "", "一局游戏")]
        self.assertEqual(code_map.search(found, "client/play/src/lib.rs"), [found[1]])
        self.assertEqual(code_map.search(found, "一局"), [found[1]])

    def test_rows_reads_names_and_owners(self):
        listed = code_map.rows("| `mw-a` | x \\| y | [src/lib.rs](../a) | someone |\n")
        self.assertEqual(listed["mw-a"][0], "someone")


if __name__ == "__main__":
    unittest.main()
