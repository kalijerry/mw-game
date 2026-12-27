"""方块表、图标表的新条目写小文件；读表一律走统一函数。"""

import json
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

import pack_tables
from project_files import ROOT

# 直接读主表的写法。读默认包请用 mw_pack_index（Rust）或 pack_tables（Python）。
DIRECT = re.compile(
    r'(?:\bread\w*|include_str!|\btext|\bjson)\s*\((?:(?!\)\?)[^;{}]){0,200}?(?:blocks|icons)\.json"'
    r'|(?:blocks|icons)\.json"\)*\s*\.\s*read_text')
# check_icons 要读主表本身来报格式错误，条目仍经 read_icons。
ALLOWED = ("tools/pack_tables.py", "tools/check_icons.py", "tools/test_pack_tables.py", "crates/mw-pack-index/")


class PackTablesTest(unittest.TestCase):
    def test_nothing_reads_the_main_tables_directly(self):
        files = subprocess.run(["git", "ls-files", "*.rs", "*.py"], cwd=ROOT, check=True,
                               capture_output=True, text=True).stdout.split()
        bad = [f for f in files
               if not f.startswith(ALLOWED) and (ROOT / f).is_file()
               and DIRECT.search((ROOT / f).read_text(encoding="utf-8"))]
        self.assertEqual(bad, [], "主表只有一部分条目。改用 mw_pack_index::blocks_json / icons_json，"
                                  "或 tools/pack_tables.py 的 read_blocks / read_icons。")

    def test_the_pattern_catches_the_usual_spellings(self):
        for text in ('read("blocks.json")', 'include_str!("../a/blocks.json")',
                     'fs::read_to_string(dir.join("models/icons.json"))',
                     '(PACK / "blocks.json").read_text()'):
            self.assertRegex(text, DIRECT)

    def test_new_keys_get_their_own_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            old = next(iter(json.loads(
                (pack_tables.COMMITTED / "blocks.json").read_text(encoding="utf-8"))["blocks"]))
            stale = Path(tmp) / "blocks/gone.json"
            stale.parent.mkdir()
            stale.write_text("{}", encoding="utf-8")
            pack_tables.write_blocks(tmp, {old: {"model": "a"}, "base:brand_new": {"model": "b"}})
            main = json.loads((Path(tmp) / "blocks.json").read_text(encoding="utf-8"))["blocks"]
            self.assertEqual(list(main), [old])
            self.assertEqual(sorted(p.name for p in stale.parent.iterdir()), ["brand_new.json"])
            self.assertEqual(sorted(pack_tables.read_blocks(tmp)), sorted([old, "base:brand_new"]))


if __name__ == "__main__":
    unittest.main()
