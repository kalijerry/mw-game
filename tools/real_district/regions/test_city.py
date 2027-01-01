import json
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

import numpy as np
from PIL import Image, ImageChops

from ..build.preview import draw
from ..build.progress import tracking
from . import city, terrain


def polygon(left, front, right, back):
    return dict(ring=[(left, front), (right, front), (right, back), (left, back)], holes=[])


def road(kind, bridge, line):
    return {'line': line, 'kind': kind, 'subclass': '', 'class': 'minor', 'bridge': bridge}


def fixture():
    buildings = [dict(id=key, height=height, **polygon(left, 6, right, 34))
                 for key, height, left, right in [('west', 27, -795, -730),
                                                  ('center', 17, -21, 21),
                                                  ('east', 13, 743, 797)]]
    buildings.append(dict(id='center-upper', height=13, **polygon(11, 23, 33, 40)))
    roads = [road('road', False, [(-810, 0), (810, 0)]),
             road('road', True, [(-15, -50), (-15, 50)]),
             road('walk', False, [(-810, 36), (810, 36)])]
    data = dict(extent_m=(1_600, 90), buildings=buildings, roads=roads,
                green=[polygon(-50, -35, 30, -10)],
                water=[polygon(-22, -38, 12, -11), polygon(760, -32, 798, -11)])
    elevation = np.broadcast_to(np.arange(1_600, dtype='f') * .01, (90, 1_600)).copy()
    return data, elevation


class CityTest(TestCase):
    def test_workers_match_whole_world_and_resume_verified_cores(self):
        data, elevation = fixture()
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            expected, expected_doors, expected_lamps = terrain.make(data, elevation, .5)
            try:
                hashes = expected.hashes()
                draw(expected, root / 'baseline.png')
            finally:
                expected.close()
            for workers, folder, corrupt in ((1, 'single', False), (2, 'parallel', False),
                                              (2, 'parallel', True)):
                progress = []
                if corrupt:
                    # 破坏一块，其余地块应复用。
                    with blocks[0].open('r+b') as stream:
                        stream.write(b'damaged')
                with tracking(lambda text, value: progress.append((text, value))):
                    world, doors, lamps = city.make(data, elevation, .5, cache=root / folder, workers=workers)
                try:
                    self.assertEqual(world.hashes(), hashes)
                    self.assertEqual((doors, lamps), (expected_doors, expected_lamps))
                    self.assertEqual(len(doors), len({row['id'] for row in doors}))
                    self.assertEqual(world.roads[-15, -13], 'road')
                    self.assertEqual(world.roads[-19, -13], 'walk')
                    self.assertEqual(world.ground(0, -13), world.ground(790, -13))
                    draw(world, root / 'parallel.png')
                    with Image.open(root / 'baseline.png') as baseline, Image.open(root / 'parallel.png') as current:
                        self.assertIsNone(ImageChops.difference(baseline, current).getbbox())
                    world.paint(0, 0, 220, 220, 'light')
                    self.assertNotEqual(world.hashes()['0_0'], hashes['0_0'])
                finally:
                    world.close()
                blocks = sorted((root / folder).rglob('*.block'))
                self.assertEqual(len(blocks), 8)
                percentages = [value for _, value in progress]
                self.assertEqual(percentages, sorted(percentages))
                self.assertEqual(percentages[-1], 42)
                if corrupt:
                    self.assertTrue(any('已复用 7' in text for text, _ in progress))
            self.assertEqual(list(root.rglob('.work-*')), [])

    def test_reuse_is_bound_to_gain_and_frozen_input(self):
        data, elevation = fixture()
        from .city_ground import identity
        original = identity(data, elevation, .5)
        self.assertEqual(identity(json.loads(json.dumps(data)), elevation, .5), original)
        self.assertNotEqual(identity(data, elevation, .4), original)
        elevation[0, 0] = 200
        self.assertNotEqual(identity(data, elevation, .5), original)
