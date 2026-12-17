import contextlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check_names as names


class NamingTests(unittest.TestCase):
    rules = {6: {names.fingerprint("zq403x")}, 3: {names.fingerprint("q8y")}}

    def test_variants(self):
        for sample in ("Zq403X", "ＺＱ４０３Ｘ", "Z-q 40_3X", "zq\u200b403x",
                       "%7Aq403x", "zq&#52;03x", "示例Q-8-Y工作站"):
            with self.subTest(sample=sample):
                self.assertTrue(names.matches(sample, self.rules))

    def test_normal_identifier(self):
        for sample in ("mw-game", "订单回放", "aq8y1", "q8yellow", "mq8y"):
            self.assertFalse(names.matches(sample, self.rules))

    def test_report_omits_match(self):
        log = io.StringIO()
        with contextlib.redirect_stderr(log):
            self.assertEqual(names.check("输入", "第一行\nzq403x", self.rules), 1)
        self.assertNotIn("zq403x", log.getvalue())
        self.assertIn("第 2 行", log.getvalue())

    def test_file_path_and_body(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "zq403x.md").write_text("q8y", encoding="utf-8")
            log = io.StringIO()
            with patch.object(names, "ROOT", root), contextlib.redirect_stderr(log):
                self.assertEqual(names.project(self.rules), 2)
            self.assertNotIn("zq403x", log.getvalue())

    def test_event_fields(self):
        change = {"title": "甲", "body": "乙", "head": {"ref": "丙"}}
        event = {"pull_request": change}
        self.assertEqual([s for _, s in names.event_text(event)], ["甲", "乙", "丙"])
        event["comment"] = {"body": "丁"}
        self.assertEqual(list(names.event_text(event)), [("body", "丁")])
        for obj in ("release", "issue", "review"):
            self.assertEqual(list(names.event_text({obj: {"body": "戊"}})), [("body", "戊")])
        self.assertEqual(list(names.event_text({"commits": [{"message": "己"}]})), [("提交", "己")])

    def test_active_rules_and_project_language(self):
        rules = names.read_rules(names.RULES)
        self.assertFalse(names.matches("mw-game 第一人称体素工业沙盒", rules))
        self.assertIn(3, rules)


if __name__ == "__main__":
    unittest.main()
