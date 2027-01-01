"""用 MW_DISTRICT_BRIDGE 指向已编译的 district，复现实走和碰撞拒绝。"""
from os import environ
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase, skipUnless

from ..build import native
from ..build.world import HEIGHT, World
from . import checks, storage


@skipUnless(environ.get('MW_DISTRICT_BRIDGE'), '需要已编译的原生街区桥')
class NativeWalkTest(TestCase):
    def test_jump_through_door_and_reject_obstructed_approach(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        spawn = (0, 64, 0)
        door = dict(id='room', x=4, y=65, z=0, dx=-1, dz=0, interior=[[5, 0]])
        world = World(version='walk-fixture')
        for x in range(6):
            y = 63 if x < 2 else 64
            world.paint(x, 0, y, y, 'stone')
        for z in (-1, 1):
            for x in range(3, 6):
                world.paint(x, z, 65, 67, 'stone')
        blank = bytes(256 * HEIGHT)
        for z in range(-16, 16):
            for x in range(-16, 16):
                world.tiles.setdefault((x, z), blank)
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            passed = root / 'pass'
            passed.mkdir()
            native.save(bridge, passed / 'world', world, spawn, world.hashes(), name='Walk test')
            info = dict(spawn=spawn, access=dict(door='room'), files=storage.index(passed / 'world'))
            checks.audit(passed, bridge, world, [door], info)
            walk = storage.read(passed / 'audit.json')['walk']
            self.assertTrue(walk['ok'])
            self.assertEqual(walk['jumps'], 1)
            self.assertGreater(walk['ticks'], 0)
            self.assertEqual(walk['door'], 'room')
            self.assertEqual(walk['spawn'], [0.5, 64, 0.5])
            self.assertAlmostEqual(walk['feet'][0], 5.5, delta=0.15)

            # 压低上台阶的起跳空间。门洞本身仍然通畅。
            world.paint(1, 0, 66, 66, 'stone')
            blocked = root / 'fail'
            blocked.mkdir()
            native.save(bridge, passed / 'blocked', world, spawn, ['0_0'], previous='world', name='Blocked walk test')
            (passed / 'blocked').rename(blocked / 'world')
            info['files'] = storage.index(blocked / 'world')
            self.assertEqual(checks.openings(world, [door]), ['room'])
            with self.assertRaisesRegex(ValueError, r'\[1,66,0\].*waypoint_timeout'):
                checks.audit(blocked, bridge, world, [door], info)
            self.assertFalse((blocked / 'audit.json').exists())
            self.assertEqual(storage.index(blocked / 'world'), info['files'])
