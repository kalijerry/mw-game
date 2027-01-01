"""用 MW_DISTRICT_BRIDGE 复检大场地的原生存档与玩家控制器。"""
from os import environ
from pathlib import Path
import json
import struct
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest import TestCase, skipUnless

from tools.real_district.build import native
from tools.real_district.build.world import CODES, HEIGHT, PALETTE
from tools.real_district.production.walk import verify


@skipUnless(environ.get('MW_DISTRICT_BRIDGE'), '需要已编译的原生街区桥')
class NativeBoundsTest(TestCase):
    def test_non_centered_city_reads_both_sides_and_walks(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        bounds = (-8457, -1, 8460, 2)
        x0, z0, x1, z1 = bounds
        pillar = bytes([0]) * 63 + CODES['stone'] + bytes(HEIGHT - 64)
        tile = pillar * 256
        tiles = {(x, z): tile for x in range(x0 // 16, (x1 - 1) // 16 + 1)
                 for z in range(z0 // 16, (z1 - 1) // 16 + 1)}
        for x, z in [(x0, z0), (x1 - 1, z1 - 1)]:
            mark = bytearray(tile)
            mark[((z % 16) * 16 + x % 16) * HEIGHT + 203] = CODES['metal'][0]
            tiles[x // 16, z // 16] = mark
        world = SimpleNamespace(bounds=bounds, tiles=tiles, version='city')
        spawn = (x0, 64, 0)
        door = dict(id='door', x=x1 - 2, y=64, z=0, dx=-1, dz=0, interior=[[x1 - 1, 0]])
        boxes = [[x, 63, z, x, 64, z] for x, z in [(x0, z0), (x1 - 1, z1 - 1)]]
        with TemporaryDirectory() as tmp:
            base = Path(tmp, 'base')
            native.save(bridge, base, world, spawn, (f'{x}_{z}' for x, z in tiles))
            self.assertEqual(native.snapshots(bridge, base, boxes),
                             [dict(version='city', blocks=[[x, 63, z, 'stone']])
                              for x, _, z, *_ in boxes])
            self.assertEqual(native.snapshot(bridge, base, [x0, 200, z0, x1 - 1, 205, z1 - 1])['blocks'],
                             [[x0, 203, z0, 'metal'], [x1 - 1, 203, z1 - 1, 'metal']])
            walk, matched = verify(bridge, base, [door], spawn)
            self.assertEqual(matched, door)
            self.assertEqual(walk['steps'], x1 - x0 - 1)

    def test_far_coordinates_support_update_and_export(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        x, z = 1_049_000, -1_049_000
        bounds = (x, z, x + 1, z + 1)
        pillar = bytes(63) + CODES['stone'] + bytes(HEIGHT - 64)
        tile = bytearray(pillar * 256)
        marker = ((z % 16) * 16 + x % 16) * HEIGHT + 202
        tile[marker] = CODES['metal'][0]
        tiles = {(x // 16, z // 16): tile}
        world = SimpleNamespace(bounds=bounds, tiles=tiles, version='far')
        key = f'{x // 16}_{z // 16}'
        spawn, box = (x, 64, z), [x, 201, z, x, 203, z]
        with TemporaryDirectory() as tmp:
            base = Path(tmp, 'base')
            native.save(bridge, base, world, spawn, [key])
            self.assertEqual(native.snapshot(bridge, base, box)['blocks'], [[x, 202, z, 'metal']])
            update = Path(tmp, 'update')
            tile[marker] = 0
            native.save(bridge, update, world, spawn, [key], previous='base')
            self.assertEqual(native.snapshot(bridge, update, box)['blocks'], [])
            self.assertEqual(native.snapshot(bridge, base, box)['blocks'], [[x, 202, z, 'metal']])

    def test_huge_empty_extent_rejects_missing_columns_without_preallocation(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        palette = (' '.join(f'base:{name}' for name in PALETTE.values()) + '\n').encode()
        with TemporaryDirectory() as tmp:
            args = [bridge, 'import-packed', Path(tmp, 'huge'), '-', 'v', '0', '64', '0',
                    '--bounds', '-100000000000', '-100000000000', '100000000000', '100000000000']
            result = subprocess.run(args, input=palette, capture_output=True, timeout=15)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('街区有缺块', result.stderr.decode())
            args[-1] = '100000000001'
            result = subprocess.run(args, input=palette, capture_output=True, timeout=15)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('超出世界坐标范围', result.stderr.decode())

    def test_walk_accepts_large_door_catalog_and_preserves_index(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        blank = bytes(256 * HEIGHT)
        tiles = {(x, z): blank for x in range(-2, 2) for z in (-1, 0)}
        center = bytearray(blank)
        for x in range(5):
            center[x * HEIGHT + 63] = CODES['stone'][0]
        tiles[0, 0] = center
        world = SimpleNamespace(bounds=(-17, -1, 17, 1), tiles=tiles, version='doors')
        keys = [f'{x}_{z}' for x, z in tiles]
        far = ''.join(f'{i} 15 64 0 -1 0\n' for i in range(65_536))
        request = (far + '65536 3 64 0 -1 0\n').encode()
        with TemporaryDirectory() as tmp:
            base = Path(tmp, 'base')
            native.save(bridge, base, world, (0, 64, 0), keys)
            result = subprocess.run([bridge, 'walk', base], input=request, capture_output=True, check=True)
            report = json.loads(result.stdout)
            self.assertEqual(report['door_index'], 65_536)
            self.assertEqual(report['target'], [4.5, 64.0, 0.5])
            bad = subprocess.run([bridge, 'walk', base], input=request + b'65537 3 64 0 -1 1\n',
                                 capture_output=True)
            self.assertNotEqual(bad.returncode, 0)
            self.assertIn('入口门向无效', bad.stderr.decode())

    def test_packed_signed_columns_and_batch_readback(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        bounds = (-2049, -1, 2049, 1)
        blank = bytes(256 * HEIGHT)
        tiles = {(x, z): blank for x in range(-129, 129) for z in (-1, 0)}
        spawn = (-2049, 64, 0)
        world = SimpleNamespace(bounds=bounds, tiles=tiles, version='wide')
        west = bytearray(blank)
        west[15 * HEIGHT + 63] = CODES['stone'][0]
        west[15 * HEIGHT + 383] = CODES['metal'][0]
        east = bytearray(blank)
        east[63] = CODES['brick'][0]
        tiles[-129, 0], tiles[128, 0] = west, bytes(east)
        boxes = [[2048, 63, 0, 2048, 63, 0], [-2049, 383, 0, -2049, 383, 0],
                 [-2049, 64, 0, -2049, 64, 0], [2048, 63, 0, 2048, 63, 0]]
        expected = [[[2048, 63, 0, 'brick']], [[-2049, 383, 0, 'metal']], [],
                    [[2048, 63, 0, 'brick']]]
        with TemporaryDirectory() as tmp:
            base = Path(tmp, 'base')
            native.save(bridge, base, world, spawn, (f'{x}_{z}' for x, z in tiles))
            self.assertEqual(native.snapshots(bridge, base, boxes),
                             [dict(version='wide', blocks=blocks) for blocks in expected])
            west[15 * HEIGHT + 383] = 0
            world.version = 'updated'
            update = Path(tmp, 'update')
            native.save(bridge, update, world, spawn, ['-129_0'], previous='base')
            expected[1] = []
            self.assertEqual(native.snapshots(bridge, update, boxes),
                             [dict(version='updated', blocks=blocks) for blocks in expected])

    def test_build_walk_and_update_across_legacy_edge(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        bounds = (-513, -17, 513, 17)
        tiles = {(x, z): bytearray(256 * HEIGHT)
                 for x in range(-33, 33) for z in range(-2, 2)}

        def paint(x, z, y, material):
            offset = ((z % 16) * 16 + x % 16) * HEIGHT + y
            tiles[x // 16, z // 16][offset:offset + 1] = CODES[material]

        for x in range(-513, 513):
            paint(x, 0, 63, 'stone')
        paint(-513, 0, 63, 'metal')
        paint(512, 0, 63, 'brick')
        world = SimpleNamespace(bounds=bounds, tiles=tiles, version='base')
        spawn = (-513, 64, 0)
        door = dict(id='room', x=511, y=64, z=0, dx=-1, dz=0, interior=[[512, 0]])
        keys = [f'{x}_{z}' for x, z in tiles]
        with TemporaryDirectory() as tmp:
            base = Path(tmp, 'base')
            native.save(bridge, base, world, spawn, keys)
            self.assertTrue(any('record world.bounds -513,-17,513,17' in p.read_text(encoding='utf-8')
                                for p in base.glob('world.*.txt')))
            for x, material in [(-513, 'metal'), (512, 'brick')]:
                sample = native.snapshot(bridge, base, [x, 63, 0, x, 64, 0])
                self.assertEqual(sample['blocks'], [[x, 63, 0, material]])
            result = subprocess.run([bridge, 'export', base, '513', '63', '0', '513', '64', '0'],
                                    capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            walk, matched = verify(bridge, base, [door], spawn)
            self.assertEqual(matched, door)
            self.assertGreater(walk['steps'], 1000)
            self.assertEqual(walk['target'], [512.5, 64, 0.5])

            paint(511, 0, 63, 'metal')
            world.version = 'updated'
            update = Path(tmp, 'update')
            native.save(bridge, update, world, spawn, ['31_0'], previous='base')
            expected = dict(version='updated', blocks=[[511, 63, 0, 'metal'],
                                                       [512, 63, 0, 'brick']])
            self.assertEqual(native.snapshot(bridge, update, [511, 63, 0, 512, 63, 0]), expected)
            self.assertEqual(native.snapshot(bridge, base, [511, 63, 0, 511, 63, 0])['blocks'],
                             [[511, 63, 0, 'stone']])
            result = subprocess.run(
                [bridge, 'import', Path(tmp, 'bad-update'), 'base', 'v', '-513', '64', '0',
                 '--bounds', '-513', '-18', '513', '18'],
                input=b'', capture_output=True,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('场地边界与来源不符', result.stderr.decode())

    def test_incomplete_and_invalid_columns_are_rejected(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        palette = (' '.join(f'base:{name}' for name in PALETTE.values()) + '\n').encode()
        column = struct.pack('bb', -128, 0) + bytes(256 * HEIGHT)
        misplaced = struct.pack('bb', -128, 1)
        with TemporaryDirectory() as tmp:
            for i, (columns, reason) in enumerate([
                (column, '街区有缺块'),
                (column + column, '重复或错位的区块柱'),
                (misplaced, '重复或错位的区块柱'),
            ]):
                args = [bridge, 'import', Path(tmp, f'world-{i}'), '-', 'v', '-2048', '64', '0',
                        '--bounds', '-2048', '-1', '2048', '1']
                result = subprocess.run(args, input=palette + columns, capture_output=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(reason, result.stderr.decode())

    def test_invalid_packed_payload_is_rejected(self):
        bridge = Path(environ['MW_DISTRICT_BRIDGE']).resolve()
        palette = (' '.join(f'base:{name}' for name in PALETTE.values()) + '\n').encode()
        prefix = palette + struct.pack('<hhH', -129, 0, 1)
        with TemporaryDirectory() as tmp:
            invalid = [
                (bytes([1]) * 256, '体素柱字典索引越界'),
                (bytes(256) + struct.pack('<H', HEIGHT + 1), '体素柱高度越界'),
                (bytes(256) + b'\x01\x00\xff', '调色板索引越界'),
            ]
            for i, (payload, reason) in enumerate(invalid):
                args = [bridge, 'import-packed', Path(tmp, f'invalid-{i}'), '-', 'v', '-2049', '64', '0',
                        '--bounds', '-2049', '-1', '2049', '1']
                result = subprocess.run(args, input=prefix + payload, capture_output=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(reason, result.stderr.decode())
