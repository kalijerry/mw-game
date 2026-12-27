"""tools/merge_generated.py 的分类规则。"""

import unittest

import merge_generated as tool


class PlanTest(unittest.TestCase):
    def test_hand_written_conflicts_stop_the_run(self):
        generated, rest, _ = tool.plan(["tools/gen_default_pack.py", tool.PACKS[1]])
        self.assertEqual((generated, rest), ([tool.PACKS[1]], ["tools/gen_default_pack.py"]))

    def test_walk_table_follows_the_block_table(self):
        self.assertTrue(tool.plan([tool.PACKS[0]])[2])
        self.assertTrue(tool.plan([tool.WALK[0]])[2])
        self.assertFalse(tool.plan([tool.PACKS[1]])[2])


    def test_overview_numbers_no_longer_conflict(self):
        block = "<!-- arch-overview:start -->\n| 包 | {} |\n<!-- arch-overview:end -->"
        line = "包数、依赖边数随时在变，不写在这里。"
        base = "# 总览\n\n一。\n\n二。\n\n三。\n\n" + block.format(1) + "\n"
        ours = base.replace("| 包 | 1 |", "| 包 | 2 |").replace("一。", "一改。")
        theirs = base.replace(block.format(1), line).replace("三。", "三改。")
        merged = tool.merge_overview(base, ours, theirs)
        self.assertEqual(merged, "# 总览\n\n一改。\n\n二。\n\n三改。\n\n" + line + "\n")


if __name__ == "__main__":
    unittest.main()
