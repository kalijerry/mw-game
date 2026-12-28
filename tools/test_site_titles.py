"""站点窗口的标题按种类键查 `ui.site.title.<kind>`；缺了窗口上会直接显示键名。"""

from pathlib import Path
import re
import unittest

from check_i18n import parse_lang_text
from lang_tables import merge_lang

ROOT = Path(__file__).resolve().parent.parent
PAGES = ROOT / "crates/mw-packs/src"
# 页面种类的两种写法：结构体字段 `kind: "x".into()` 和各页面自己的 `page("x", …)`。
KIND = re.compile(r'(?:kind: "([a-z0-9_]+)"\.into\(\)|\bpage\(\s*"([a-z0-9_]+)")')
# 这两种用方块自己的名字当标题。
OWN_NAME = {"piece", "part"}


def site_kinds() -> set[str]:
    files = [PAGES / "site_page.rs", *PAGES.glob("site_page/**/*.rs")]
    found = set()
    for file in files:
        for pair in KIND.findall(file.read_text(encoding="utf-8")):
            found.add(pair[0] or pair[1])
    return found - OWN_NAME


class SiteTitles(unittest.TestCase):
    def test_every_site_page_kind_has_a_title(self):
        kinds = site_kinds()
        self.assertIn("launch", kinds)
        for locale in ("zh_cn", "en_us"):
            entries, _ = merge_lang(locale, parse_lang_text)
            missing = sorted(k for k in kinds if f"ui.site.title.{k}" not in entries)
            self.assertEqual(missing, [], locale)


if __name__ == "__main__":
    unittest.main()
