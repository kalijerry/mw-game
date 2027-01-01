"""底图投影、图块绘制及缓存回退的可复现验收用例。"""
from gzip import compress
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

import mapbox_vector_tile
from PIL import ImageColor

from tools.real_district.atlas import meters_per_pixel, project, render, unproject
from tools.real_district.atlas import paint, tiles


def rectangle(left, top, right, bottom):
    return [[left, top], [right, top], [right, bottom], [left, bottom], [left, top]]


def layer(layer_name, kind, coords, **tags):
    feature = {'geometry': {'type': kind, 'coordinates': coords}, 'properties': tags}
    return {'name': layer_name, 'features': [feature]}


def encode(*layers):
    return compress(mapbox_vector_tile.encode(list(layers), default_options={'extents': 256, 'y_coord_down': True}))


def water(left=0, right=256):
    return layer('water', 'Polygon', [rectangle(left, 0, right, 256)], **{'class': 'river'})


class ProjectionTest(TestCase):
    def test_round_trip_and_bounds(self):
        for zoom in (2, 13, 19):
            with self.subTest(zoom=zoom):
                lat, lon = 25.0561, 121.51
                x, y = project(lat, lon, zoom)
                self.assertAlmostEqual(unproject(x, y, zoom)[0], lat)
                self.assertAlmostEqual(unproject(x, y, zoom)[1], lon)
                self.assertEqual(project(0, 0, zoom), (128 << zoom, 128 << zoom))
                self.assertEqual(project(90, -180, zoom), (0, 0))
                self.assertAlmostEqual(unproject(257 << zoom, -20, zoom)[0], 85.05112878)
                self.assertAlmostEqual(unproject(257 << zoom, -20, zoom)[1], -178.59375)
        self.assertAlmostEqual(meters_per_pixel(0, 14), 9.5546285)
        self.assertAlmostEqual(meters_per_pixel(60, 14), meters_per_pixel(0, 15))


class AtlasTest(TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cache = Path(tmp.name)

    def assert_color(self, image, xy, color):
        self.assertEqual(image.getpixel(xy), ImageColor.getrgb(color))

    def test_offline_layers_holes_and_overzoom(self):
        plot = layer('building', 'Polygon', [rectangle(16, 16, 52, 52), rectangle(24, 24, 44, 44)])
        park = layer('landcover', 'Polygon', [rectangle(57, 0, 105, 42)], **{'class': 'wood'})
        road = layer('transportation', 'LineString', [[4, 72], [106, 72]], **{'class': 'primary'})
        place = layer('place', 'Point', [168, 104], name='Place', **{'class': 'suburb'})
        self.cache.joinpath('14-8192-8192.pbf').write_bytes(encode(water(105), plot, park, road, place))
        with patch.object(tiles, 'urlopen', side_effect=AssertionError('offline network')):
            image, missing = render(self.cache, unproject(2_097_280, 2_097_280, 14), 14, (256, 256))
            zoomed, detailed_missing = render(
                self.cache, unproject(2_097_280 + 18 - 128, 2_097_280 + 18 - 128, 14), 19, (64, 64))
        self.assertEqual((missing, detailed_missing), (0, 0))
        self.assert_color(image, (18, 18), paint.BUILDING)
        self.assert_color(image, (32, 32), paint.LAND)
        self.assert_color(image, (76, 18), paint.GREEN['wood'])
        self.assert_color(image, (76, 72), paint.ROADS['primary'][1])
        self.assert_color(image, (122, 37), paint.WATER)
        self.assert_color(zoomed, (32, 32), paint.BUILDING)
        label_crop = image.crop((144, 90, 193, 118))
        self.assertGreater(len(label_crop.getcolors()), 2)

    def test_partial_offline_world_and_corrupt_tile(self):
        self.cache.joinpath('0-0-0.pbf').write_bytes(encode(water()))
        self.cache.joinpath('4-8-8.pbf').write_bytes(b'broken')
        base, missing = render(self.cache, (0, 0), 2, (128, 128))
        partial, still_missing = render(self.cache, (0, 0), 5, (128, 128))
        self.assertEqual((missing, still_missing), (0, 4))
        self.assert_color(base, (64, 64), paint.WATER)
        self.assert_color(partial, (64, 64), paint.WATER)
        high, missing = render(self.cache, (0, 0), 18, (128, 128))
        self.assertEqual(missing, 4)
        self.assert_color(high, (64, 64), paint.MISSING)

    def test_wrap_and_clip_at_tile_boundary(self):
        self.cache.joinpath('14-16383-8192.pbf').write_bytes(encode(water(-30, 300)))
        self.cache.joinpath('14-0-8192.pbf').write_bytes(encode(water(24, 60)))
        center = unproject(0, (8192 << 8) + 32, 14)
        image, missing = render(self.cache, center, 14, (72, 48))
        self.assertEqual(missing, 0)
        self.assert_color(image, (35, 24), paint.WATER)
        self.assert_color(image, (36, 24), paint.LAND)
        self.assert_color(image, (62, 24), paint.WATER)

    def test_zooming_out_reuses_local_child(self):
        self.cache.joinpath('14-8192-8192.pbf').write_bytes(encode(water()))
        self.cache.joinpath('0-0-0.pbf').write_bytes(encode(water()))
        center = unproject(1_048_640, 1_048_640, 13)
        with patch.object(tiles, 'urlopen', side_effect=AssertionError('coverage already cached')):
            image, missing = render(self.cache, center, 13, (100, 100), online=True)
        self.assertEqual(missing, 0)
        self.assert_color(image, (50, 50), paint.WATER)

    def test_online_budget_and_reuse(self):
        payload = encode(water())
        with patch.object(tiles, 'urlopen', side_effect=lambda *a, **kw: BytesIO(payload)) as network:
            online, missing = render(self.cache, (0, 0), 5, (880, 540), online=True)
        self.assertEqual(network.call_count, 4)
        self.assertGreater(missing, 0)
        self.assertEqual(len(list(self.cache.glob('*.pbf'))), 4)
        self.assertTrue(self.cache.joinpath('0-0-0.pbf').is_file())
        offline, offline_missing = render(self.cache, (0, 0), 5, (880, 540))
        self.assertEqual(offline_missing, missing)
        self.assertEqual(online.tobytes(), offline.tobytes())
