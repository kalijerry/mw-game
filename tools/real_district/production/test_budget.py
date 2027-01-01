"""按选区对齐后的区块柱与当前资源核验。"""
from pathlib import Path
from unittest import TestCase
from unittest.mock import patch

from . import budget


class BudgetTest(TestCase):
    def test_limits_depend_on_resources(self):
        self.assertEqual(budget.budget((5120,1280)).columns,25600)
        self.assertEqual(budget.budget((4000,4000)).columns,62500)
        self.assertEqual(budget.budget((4098,1024)).columns,129*2*64)
        root = Path('.')
        with patch.object(budget,'disk_usage') as volume, patch.object(budget,'available_memory') as ram:
            ram.return_value = 40*2**30
            volume.return_value.free = 128*2**30
            budget.check_resources(root,(4096,4096))
            ram.return_value = 100*2**20
            with self.assertRaisesRegex(ValueError,'内存'):
                budget.check_resources(root,(4096,4096))
            ram.return_value = None
            volume.return_value.free = 0
            with self.assertRaisesRegex(ValueError,'制作盘'):
                budget.check_resources(root,(4096,4096))
