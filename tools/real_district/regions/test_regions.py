from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

import numpy as np
from PIL import Image

from tools.real_district import edits
from tools.real_district.build.preview import draw
from tools.real_district.build.world import World
from tools.real_district.regions.acquire import filename, tiles, verify
from tools.real_district.regions.pipeline import WorkCopy, route
from tools.real_district.regions.terrain import make, polygons, streets


class RegionTest(TestCase):
    def test_offline_pin(self):
        center = [48.853, 2.344]
        with TemporaryDirectory() as tmp:
            cache = Path(tmp)
            files = []
            for t, url in tiles(center):
                name = filename(t, url)
                (cache / name).write_bytes(b'data')
                files.append(dict(file=name, url=url, size=4, sha256=sha256(b'data').hexdigest()))
            manifest = dict(center=center, files=files)
            self.assertEqual(len(list(verify(cache, center, manifest))), len(files))
            (cache / files[0]['file']).write_bytes(b'lost')
            with self.assertRaises(ValueError):
                list(verify(cache, center, manifest))

    def test_courtyard_and_bridge(self):
        square = dict(ring=[[-10,-10],[10,-10],[10,10],[-10,10]],
                      holes=[[[-1,-1],[1,-1],[1,1],[-1,1]]])
        river = polygons([square])
        self.assertEqual(len(river), 396)
        line = dict(line=[[-20, 0], [20, 0]], kind='road', subclass='', bridge=True)
        line['class'] = 'minor'
        roads, deck = streets([line], river)
        self.assertIn((5, 0), deck)
        self.assertEqual(roads[5, 0], 'road')
        self.assertEqual(roads[5, 9], 'water')

    def test_rectangle_continues_past_old_boundary_and_clips_both_axes(self):
        building = dict(id='shop', ring=[(238, 2), (280, 2), (280, 19), (238, 19)], height=12)
        water = dict(ring=[(310, 24), (362, 24), (362, 48), (310, 48)], holes=[])
        road = dict(line=[(-400, -4), (400, -4)], kind='road', subclass='', bridge=False)
        road['class'] = 'minor'
        data = dict(extent_m=[704, 80], buildings=[building], roads=[road], green=[], water=[water])
        world, doors, _ = make(data, np.zeros((80, 704)), 1)
        self.assertEqual(world.bounds, (-352, -40, 352, 40))
        self.assertEqual(len(world.surface), 704 * 80)
        self.assertEqual(len(doors), 1)
        for x in (249, 250, 351):
            self.assertEqual(world.get(x, 64, -4), 'asphalt')
        self.assertEqual(world.get(290, 64, 22), 'grass')
        for x in (249, 250, 279):
            self.assertNotEqual(world.get(x, 76, 9), 'air')
        self.assertEqual(world.get(351, 60, 39), 'water')
        self.assertEqual(world.get(352, 60, 39), 'air')
        self.assertEqual(world.get(351, 60, 40), 'air')
        self.assertNotIn((352, -4), world.roads)
        with TemporaryDirectory() as tmp:
            image = Path(tmp) / 'preview.png'
            draw(world, image)
            with Image.open(image) as preview:
                self.assertEqual(preview.size, (704, 80))

    def test_undo_and_reapply(self):
        w = World('original')
        copy = WorkCopy(w)
        copy.paint(0, 0, 1, 2, 'water')
        copy.paint(0, 0, 2, 2, 'brick')
        patch = copy.patch()
        self.assertEqual(edits.apply(w, patch, reverse=True), 2)
        self.assertEqual(w.get(0, 2, 0), 'air')
        self.assertEqual(edits.apply(w, patch), 2)
        self.assertEqual(w.get(0, 2, 0), 'brick')
        with self.assertRaises(ValueError):
            edits.apply(World('different'), patch)

    def test_route_requires_clear_entrance(self):
        w = World()
        for x in range(6):
            w.surface[x, 0] = 64
            w.paint(x, 0, 64, 64, 'stone')
        w.roads[0, 0] = 'walk'
        doors = [dict(id='shop', x=4, y=65, z=0, dx=-1, dz=0)]
        self.assertEqual(route(w, doors)[1]['steps'], 5)
        w.paint(4, 0, 66, 66, 'stone')
        with self.assertRaises(ValueError):
            route(w, doors)
