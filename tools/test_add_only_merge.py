"""两边只往清单里添行时能自动合；改了同一行的仍要人来定。"""

import unittest

from merge_registries import add_both

BASE = "mod a;\nmod z;\n"


class AddOnlyMergeTest(unittest.TestCase):
    def test_both_additions_are_kept_with_main_first(self):
        merged = add_both(BASE, "mod a;\nmod mine;\nmod z;\n", "mod a;\nmod theirs;\nmod z;\n")
        self.assertEqual(merged, "mod a;\nmod theirs;\nmod mine;\nmod z;\n")

    def test_edits_to_the_same_line_are_left_alone(self):
        self.assertIsNone(add_both(BASE, "mod b;\nmod z;\n", "mod c;\nmod z;\n"))

    def test_unfinished_blocks_are_left_alone(self):
        self.assertIsNone(add_both(BASE, "mod a;\nf({\nmod z;\n", "mod a;\ng();\nmod z;\n"))


if __name__ == "__main__":
    unittest.main()
