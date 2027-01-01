"""来源分页、轮廓一致性和补足范围回归。"""
from hashlib import sha256
import json
import unittest

from shapely.geometry import box
from shapely import STRtree

from tools.real_district.regions.height_evidence import corrections, footprint
from tools.real_district.elevation import providers, snapshot
from tools.real_district.elevation.geometry import FootprintIndex, geographic, local
from tools.real_district.elevation.hk_levels import supports
from tools.real_district.elevation.recheck import reported_sites
from tools.real_district.elevation.review import review


def plot(key, geometry):
    return dict(id=key, ring=list(geometry.exterior.coords))


def report(buildings, methods):
    return dict(buildings=[dict(id=p['id'], method=method, footprint_sha256=footprint(p)[1],
                                height_m=14, baseline_m=14)
                           for p, method in zip(buildings, methods)])


class TestElevation(unittest.TestCase):
    def test_shared_podium_requires_covering_towers_of_similar_height(self):
        outline = box(0, 0, 10, 10)
        podium = providers.Feature('podium', outline, 15)
        west = providers.Feature('west', box(0, 0, 7, 10), 29)
        east = providers.Feature('east', box(7, 0, 10, 10), 30)
        records = [podium, west, east]
        tree = STRtree([row.geometry for row in records])
        levels = {'podium': (10, 25), 'west': (25, 54), 'east': (25, 55)}
        match = supports(outline, records, tree, levels, 43)
        self.assertEqual(match['features'], ['east', 'west', 'podium'])
        self.assertEqual(match['height_m'], 44.3)
        levels['east'] = (25, 62)
        self.assertEqual(supports(outline, records, tree, levels, 43)['reason'], 'cadastre_disagreement')

    def test_paris_requires_consistent_median_height(self):
        props = dict(n_sq_eb=1, h_min=5, h_med=8.4, h_max=13)
        self.assertEqual(providers.attributes('fr_apur', props), (1, True, 8.4, None))
        self.assertIsNone(providers.attributes('fr_apur', dict(props, h_max=8))[2])
        self.assertIsNone(providers.attributes('fr_apur', dict(props, h_med='8.4'))[2])

    def test_roof_can_be_confirmed_against_attached_podium_ground(self):
        tower = providers.Feature('tower', box(0, 0, 9, 10), 61)
        podium = providers.Feature('podium', box(2, 0, 10, 10), 14)
        records = [tower, podium]
        tree = STRtree([feature.geometry for feature in records])
        levels = {'tower': (19, 80), 'podium': (4, 18)}
        target = box(0, 0, 10, 10)
        match = supports(target, records, tree, levels, 75.95)
        self.assertEqual(match['features'], ['tower', 'podium'])
        self.assertEqual(match['height_m'], 76)
        self.assertEqual(supports(target, records, tree, levels, 48)['reason'], 'cadastre_disagreement')
        levels['podium'] = (4, 14)
        self.assertEqual(supports(target, records, tree, levels, 76)['reason'], 'cadastre_disagreement')

    def test_recheck_retains_empty_sites_and_rejects_duplicate_buildings(self):
        pending = dict(slug='aa', id='plot-00001', method='footprint_width')
        existing = dict(slug='bb', id='plot-00001', method='supplemental_override')
        baseline = dict(sites=[{'slug': 'aa'}, {'slug': 'bb'}], buildings=[pending, existing])
        self.assertEqual(reported_sites(baseline), {'aa': {'plot-00001': pending}, 'bb': {}})
        baseline['buildings'].append(pending)
        with self.assertRaises(ValueError):
            reported_sites(baseline)

    def test_only_old_width_can_use_correction(self):
        four = [box(i * 20, 0, i * 20 + 10, 10) for i in range(4)]
        buildings = [plot(str(i), geom) for i, geom in enumerate(four)]
        candidates = [providers.Feature(str(i), geom, 13) for i, geom in enumerate(four)]
        prior = report(buildings, ['footprint_width', 'neighbor', 'render_height', 'reserved'])
        output, audit = review(buildings, prior, candidates, 'survey')
        self.assertEqual(audit['reasons'], {'accepted': 1})
        self.assertEqual(output['0']['reference'], 'survey/0')
        fingerprints = {row['id']: row['footprint_sha256'] for row in prior['buildings']}
        self.assertEqual(corrections({'building_heights': output}, fingerprints)['0']['height_m'], 13)
        buildings[0] = plot('0', box(0, 0, 12, 10))
        with self.assertRaises(ValueError):
            review(buildings, prior, candidates, 'survey')

    def test_shape_and_competing_candidates(self):
        target = box(0, 0, 20, 10)
        group = providers.Feature('group', box(0, 0, 45, 10), 13)
        first = providers.Feature('first', target, 13)
        competing = providers.Feature('part', box(1, 0, 19, 10))
        reason = FootprintIndex([group]).match(target)[1]['reason']
        self.assertEqual(reason, 'shape_disagreement')
        reason = FootprintIndex([first, competing]).match(target)[1]['reason']
        self.assertEqual(reason, 'ambiguous')

    def test_duplicate_target_rejects_shared_source(self):
        target = box(0, 0, 20, 10)
        buildings = [plot('a', target), plot('b', target)]
        source = [providers.Feature('one', target, 8)]
        output, audit = review(buildings, report(buildings, ['footprint_width', 'neighbor']), source, 'test')
        self.assertFalse(output)
        self.assertEqual(audit['reasons'], {'shared_source_footprint': 1})

    def test_project_roundtrip(self):
        center = (22.3, 114.2)
        target = box(-10, -5, 20, 12)
        roundtrip = local(geographic(target, center), center)
        self.assertLess(roundtrip.hausdorff_distance(target), 1e-7)

    def test_snapshot_response_and_identity(self):
        center = [22.3, 114.2]
        page = {'type': 'FeatureCollection', 'numberMatched': 1, 'features': [{}]}
        raw = json.dumps(page)
        locked = dict(schema=1, region='hk', center=center,
                      pages=[dict(url=providers.query('hk', center), body=raw,
                                  sha256=sha256(raw.encode()).hexdigest())])
        self.assertEqual(snapshot.read(locked, 'hk', center), [page])
        with self.assertRaises(ValueError):
            snapshot.read(locked, 'hk', [center[0]+.1, center[1]])
        locked['pages'][0]['body'] += ' '
        with self.assertRaises(ValueError):
            snapshot.read(locked, 'hk', center)
        page['numberMatched'] = 2
        self.assertFalse(snapshot.finished(page, 0))


try:
    import numpy as np
    from rasterio import Affine
    from tools.real_district.elevation.raster_review import estimate
except ImportError:
    estimate = None

try:
    from tools.real_district.elevation.permits import recorded_floors
except ImportError:
    recorded_floors = None


@unittest.skipIf(recorded_floors is None, '未安装可选许可图制作依赖')
class TestPermits(unittest.TestCase):
    def test_requires_consistent_positive_floor(self):
        self.assertEqual(recorded_floors('101.0642.10F', 10), 10)
        self.assertIsNone(recorded_floors('101.0642.10F', 8))
        self.assertIsNone(recorded_floors('101.0642.10F', 0))
        self.assertIsNone(recorded_floors('101.0642.B1F', 1))


@unittest.skipIf(estimate is None, '未安装可选栅格制作依赖')
class TestRaster(unittest.TestCase):
    def test_floor_tag_requires_consistent_independent_roof(self):
        from tools.real_district.elevation.osm_levels import corroborate

        transform = Affine(.5, 0, 0, 0, -.5, 5)
        target = box(0, 0, 5, 5)
        grid = np.ma.array(np.full((10, 10), 3.5))
        self.assertEqual(corroborate(target, grid, transform)['reason'], 'accepted')
        grid[3:7, 3:7] = 15
        self.assertEqual(corroborate(target, grid, transform)['reason'], 'one_floor_not_confirmed')

    def test_interior_and_mixed_heights(self):
        grid = np.ma.array(np.full((10, 10), 15.0))
        transform = Affine(10, 0, 0, 0, -10, 100)
        self.assertEqual(estimate(box(12, 20, 19, 80), grid, transform)['reason'],
                         'insufficient_interior_cells')
        self.assertEqual(estimate(box(10, 10, 80, 80), grid, transform)['height_m'], 15)
        grid[:5] = 80
        self.assertEqual(estimate(box(10, 10, 80, 80), grid, transform)['reason'], 'mixed_heights')
