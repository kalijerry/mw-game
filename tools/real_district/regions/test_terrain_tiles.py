from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

import numpy as np
from PIL import Image, ImageChops

from ..build.preview import draw
from ..build.tile_store import TileStore
from ..build.world import CODES, HEIGHT, World
from .landcover import area_spans
from .terrain import ground, polygons
from .terrain_tiles import GRASS, TerrainTiles


class TerrainTileTest(TestCase):
    def test_large_area_materializes_only_requested_columns(self):
        bounds = (-4096, -320, 4096, 320)
        size = (bounds[2] - bounds[0]) * (bounds[3] - bounds[1])
        source = TerrainTiles(bounds, b'\x40' * size, bytes([GRASS]) * size, 60)
        world = World(bounds=bounds)
        world.use_terrain(source)
        self.addCleanup(world.close)
        self.assertEqual(len(world.tiles), size // 256)
        self.assertEqual(world.get(-4096, 64, 319), 'grass')
        self.assertEqual(world.get(-4097, 64, 319), 'air')
        self.assertEqual(source._tile.cache_info().currsize, 0)
        self.assertEqual(world.tiles[255, -20][64], CODES['grass'][0])
        self.assertEqual(source._tile.cache_info().currsize, 1)
        self.assertIsNone(world.tiles._file)

    def test_edits_survive_eviction_and_external_assignment_invalidates_hash(self):
        bounds = (-16, 0, 32, 16)
        size = 48 * 16
        source = TerrainTiles(bounds, b'\x40' * size, bytes([GRASS]) * size, 60)
        world = World(bounds=bounds)
        with TemporaryDirectory() as folder:
            world.tiles = TileStore(source, capacity=1, compressed_limit=0, scratch=folder)
            try:
                baseline = world.hashes()
                world.paint(-1, 0, 65, 67, 'brick')
                world.paint(0, 0, 66, 68, 'metal')
                self.assertEqual(len(world.tiles._hot), 1)
                self.assertEqual(world.get(-1, 66, 0), 'brick')
                self.assertEqual(world.get(0, 66, 0), 'metal')
                world.paint(-1, 0, 65, 67, 'air')
                world.paint(0, 0, 66, 68, 'air')
                self.assertEqual(world.hashes(), baseline)
                replacement = bytearray(world.tiles[1, 0])
                replacement[HEIGHT - 1] = CODES['light'][0]
                world.tiles[1, 0] = replacement
                replacement[0] = 0
                self.assertEqual(world.get(16, 0, 0), 'bedrock')
                self.assertNotEqual(world.hashes()['1_0'], baseline['1_0'])
                self.assertEqual(world.hashes()['1_0'], sha256(world.tiles[1, 0]).hexdigest())
            finally:
                world.close()
            self.assertEqual(list(Path(folder).iterdir()), [])

    def test_signed_scanline_spans_match_cell_coverage_with_holes(self):
        bounds = (-19, -17, 18, 21)
        area = dict(ring=[(-25, -23), (22, -2.5), (18, 16.5), (-17, 30)],
                    holes=[[(-7.5, -9), (-1.5, -9), (-1.5, 7), (-7.5, 7)],
                           [(0.5, 1), (10.5, 1), (7.5, 13)]])
        spans = {(x, z) for z, start, stop in area_spans(area, bounds) for x in range(start, stop)}
        self.assertEqual(spans, polygons([area], bounds))

    def test_preview_matches_raw_columns_with_bridges_and_partial_tiles(self):
        bounds = (-19, -15, 19, 15)
        area = dict(ring=[(-24, -5), (24, -5), (24, 5), (-24, 5)], holes=[])
        bridge = {'kind': 'road', 'class': 'minor', 'subclass': '', 'bridge': True,
                  'line': [(0, -16), (0, 16)]}
        data = dict(extent_m=(38, 30), water=[area], green=[], roads=[bridge])
        world = World(bounds=bounds)
        ground(world, data, np.zeros((30, 38)), 0.5)
        self.addCleanup(world.close)
        self.assertEqual(world.get(-18, 60, 0), 'water')
        self.assertEqual(world.get(0, 64, 0), 'asphalt')
        world.paint_profile(-1, -1, 65, ((0, CODES['glass'] * 6), (10, CODES['metal'])))
        world.paint(17, 3, 67, 70, 'leaves')
        raw = World(bounds=bounds)
        raw.tiles.update(world.tiles)
        with TemporaryDirectory() as folder:
            a, b = (Path(folder) / f'{name}.png' for name in ('packed', 'raw'))
            draw(world, a)
            draw(raw, b)
            with Image.open(a) as packed, Image.open(b) as unpacked:
                self.assertIsNone(ImageChops.difference(packed, unpacked).getbbox())
