"""两边只往清单里添行时能自动合；改了同一行的仍要人来定。"""

import unittest

import json

from merge_registries import add_both, resolve, ICON_TABLE, PACKS_LIB

BASE = "mod a;\nmod z;\n"


class AddOnlyMergeTest(unittest.TestCase):
    def test_both_additions_are_kept_with_main_first(self):
        merged = add_both(BASE, "mod a;\nmod mine;\nmod z;\n", "mod a;\nmod theirs;\nmod z;\n")
        self.assertEqual(merged, "mod a;\nmod theirs;\nmod mine;\nmod z;\n")

    def test_edits_to_the_same_line_are_left_alone(self):
        self.assertIsNone(add_both(BASE, "mod b;\nmod z;\n", "mod c;\nmod z;\n"))

    def test_unfinished_blocks_are_left_alone(self):
        self.assertIsNone(add_both(BASE, "mod a;\nf({\nmod z;\n", "mod a;\ng();\nmod z;\n"))

    def test_page_reexports_merge_across_the_old_wrapped_form(self):
        head = '#[cfg(feature = "plant")]\n'
        base = head + "pub use site_page::{\n    a, c, e,\n};\n"
        ours = head + "pub use site_page::{\n    a, b, c, e,\n};\n"
        theirs = head + "pub use site_page::{\n    a,\n    c,\n    d,\n    e,\n};\n"
        merged = resolve(PACKS_LIB, base, ours, theirs)[PACKS_LIB]
        self.assertIn("    a,\n    b,\n    c,\n    d,\n    e,\n", merged)

    def test_icon_entries_that_sort_next_to_each_other(self):
        def table(*names):
            icons = [{"key": n, "texture": n} for n in names]
            return json.dumps({"format": 1, "cell": 16, "icons": icons}, indent=2) + "\n"

        merged = resolve(ICON_TABLE, table("a", "z"), table("a", "mine", "z"), table("a", "main", "z"))
        self.assertEqual(merged[ICON_TABLE], table("a", "main", "mine", "z"))

    def test_reexports_without_a_cfg_are_not_mixed_up(self):
        text = 'mod x;\npub use site_page::{a, b, c};\nfn f() {};\n#[cfg(y)]\npub use site_page::{d, e, f};\n'
        merged = resolve(PACKS_LIB, text, text, text)[PACKS_LIB]
        self.assertEqual([merged.count(f"    {n},\n") for n in "abcdef"], [1] * 6)


if __name__ == "__main__":
    unittest.main()
