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


if __name__ == "__main__":
    unittest.main()
