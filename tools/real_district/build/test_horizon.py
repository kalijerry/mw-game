"""城市远景使用带坐标的定长页。"""
from pathlib import Path
from types import SimpleNamespace
import os
import subprocess
from tempfile import TemporaryDirectory
import unittest

from .horizon import CELL, Horizon, PAGE, enabled, sample
from .world import HEIGHT


class TestHorizon(unittest.TestCase):
    def test_footprint_and_thin_posts(self):
        tile = bytearray(256*HEIGHT)
        for x, z, n in [(1, 1, 120), (2, 1, 85), (1, 2, 84), (2, 2, 65)]:
            tile[(16*z+x)*HEIGHT+n-1] = 3
        tile[-1] = 7
        self.assertEqual(CELL.unpack(sample(bytes(tile))), (85 | 3 << 9,)+(0,)*15)

    def test_negative_page_and_edit_survive(self):
        self.assertFalse(enabled((-250,-250,250,250)))
        self.assertTrue(enabled((-8704,-1152,8704,1152)))
        bounds = (-130, -128, 130, 128)
        with TemporaryDirectory() as tmp:
            target = Path(tmp)/'world'
            target.mkdir()
            before, after = CELL.pack(*[19]*16), CELL.pack(*[83]*16)
            with Horizon(Path(tmp)/'base', bounds, True) as writer:
                writer.put(-9, -1, before)
                writer.put(-8, -1, before)
                writer.put(8, 0, after)
            with Horizon(target, bounds, False) as writer:
                writer.put(-8, -1, after)
            writer.finish(target)
            data = (target/'city.horizon').read_bytes()
            self.assertEqual(len(data), 9*PAGE)
            self.assertEqual(data[2*PAGE-32:2*PAGE], before)
            self.assertEqual(data[3*PAGE-256:3*PAGE-224], after)
            self.assertEqual(data[8*PAGE:8*PAGE+32], after)
            self.assertFalse((target.parent/'city.horizon').exists())

    @unittest.skipUnless(os.environ.get('MW_DISTRICT_BRIDGE'), '需要已编译的建档工具')
    def test_city_and_polish_read_back(self):
        from . import native
        bridge = os.environ['MW_DISTRICT_BRIDGE']
        if b'city-v1' not in subprocess.run([bridge, 'capabilities'], capture_output=True).stdout.split():
            self.skipTest('旧建档工具不支持分层存档')
        tile = bytearray((bytes(63)+bytes([2])+bytes(HEIGHT-64))*256)
        world = SimpleNamespace(bounds=(0,0,16,16), version='skyline', tiles={(0,0):tile})
        with TemporaryDirectory() as tmp:
            dest = Path(tmp)
            native.save(bridge, dest/'base', world, (2,64,2), ['0_0'], city=True)
            for x,z in [(1,1), (1,2)]:
                tile[(z*16+x)*HEIGHT+103] = 2
            native.save(bridge, dest/'world', world, (2,64,2), ['0_0'], 'base', city=True)
            cell = (dest/'world'/'city.horizon').read_bytes()[PAGE:PAGE+CELL.size]
            self.assertEqual(CELL.unpack(cell)[0], 104 | 2 << 9)
            box = (1,103,1,1,103,1)
            self.assertEqual(native.snapshot(bridge,dest/'base',box)['blocks'], [])
            self.assertEqual(native.snapshot(bridge,dest/'world',box)['blocks'], [[1,103,1,'stone']])

    def test_reject_missing_page(self):
        with TemporaryDirectory() as tmp:
            bounds = (-128, -128, 128, 128)
            root = Path(tmp)
            with Horizon(root/'base', bounds, True):
                pass
            with (root/'city.horizon').open('r+b') as f:
                f.truncate(PAGE)
            with self.assertRaisesRegex(ValueError, '缺失'):
                with Horizon(root/'world', bounds, False) as writer:
                    writer.put(-1, -1, CELL.pack(*[10]*16))
