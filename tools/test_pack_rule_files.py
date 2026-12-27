"""按主题分文件的图标规则：写法和重名检查。"""

import tempfile
import unittest
from pathlib import Path

import pack_rule_files


class TopicRulesTest(unittest.TestCase):
    def rules(self, **files):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "item").mkdir()
            for name, text in files.items():
                (Path(folder) / "item" / f"{name}.txt").write_text(text, encoding="utf-8")
            return pack_rule_files.topic_rules("item", Path(folder))

    def test_files_are_read_in_name_order_without_comments(self):
        self.assertEqual(self.rules(b="# 说明\n\nbeta | dust water\n", a="alpha|gamma | rod coal\n"),
                         ["alpha|gamma | rod coal", "beta | dust water"])

    def test_wildcards_and_repeated_names_are_refused(self):
        for files in ({"a": "gear_.* | gear iron"}, {"a": "gear"}, {"a": "x | dust a", "b": "x | dust b"}):
            with self.assertRaises(ValueError):
                self.rules(**files)

    def test_repository_files_parse(self):
        for kind in ("item", "tech"):
            pack_rule_files.topic_rules(kind)


if __name__ == "__main__":
    unittest.main()
