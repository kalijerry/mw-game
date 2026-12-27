import tempfile
import unittest
from pathlib import Path

import lang_tables


class LangTablesTest(unittest.TestCase):
    def test_topic_files_are_read_after_the_main_table(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lang = root / lang_tables.LANG_DIR
            (lang / "zh_cn").mkdir(parents=True)
            (lang / "zh_cn.txt").write_text("a = 甲", encoding="utf-8")
            (lang / "zh_cn" / "x.txt").write_text("b = 乙\n", encoding="utf-8")
            self.assertEqual(lang_tables.read_lang("zh_cn", root), "a = 甲\nb = 乙\n")

    def test_new_lines_move_to_the_topic_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lang = root / lang_tables.LANG_DIR
            lang.mkdir(parents=True)
            (lang / "zh_cn.txt").write_text("a = 新甲\nb = 乙\nc = 丙\n", encoding="utf-8")
            (lang / "en_us.txt").write_text("a = one\n", encoding="utf-8")
            moved = lang_tables.move("x", lambda path: "a = 甲\nc = 丙\n", root)
            self.assertEqual(moved, 1)
            self.assertEqual((lang / "zh_cn.txt").read_text(encoding="utf-8"), "a = 新甲\nc = 丙\n")
            self.assertEqual((lang / "zh_cn" / "x.txt").read_text(encoding="utf-8"), "b = 乙\n")
            self.assertFalse((lang / "en_us").exists())


if __name__ == "__main__":
    unittest.main()
