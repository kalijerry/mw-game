"""补高只在旧回退的位置采用证据，恢复形状不改生成足迹。"""
from unittest import TestCase

from shapely.geometry import box

from tools.real_district.regions.height_context import ContextModel, ContextShape, audit_context
from tools.real_district.regions.height_context_geometry import district_window, height_context_for
from tools.real_district.regions.height_model import Neighbors, Shape
from tools.real_district.regions.heights import resolve


def plot(geometry, key, height=5):
    return dict(id=key, render_height=height, ring=list(geometry.exterior.coords), holes=[])


class ContextTest(TestCase):
    def test_recover_only_covered_edge_and_exclude_crossing_donors(self):
        spec = dict(extent_m=[100, 60])
        window = district_window(spec)
        left, right = box(-56, -6, -47, 6), box(46, -6, 65, 6)
        inside_edge, outside = box(-3, 25, 3, 37), box(-3, 40, 3, 50)
        buildings = [plot(g.intersection(window), key) for g, key in ((left, 'left'), (right, 'right'))]
        context = height_context_for(buildings, {5: [left, right], 17: [inside_edge, outside]},
                                     [box(-60, -60, 60, 60)], window)
        self.assertEqual(set(context.restored), {'left'})
        self.assertTrue(context.restored['left'].equals(left))
        self.assertEqual(len(context.outside), 1)
        self.assertTrue(next(iter(context.outside.values()))[0].equals(outside))
        placed, report = resolve(buildings, spec, context=context)
        self.assertEqual([p['ring'] for p in placed], [p['ring'] for p in buildings])
        rows = {r['id']: r for r in report['buildings']}
        self.assertEqual(rows['right']['context_status'], 'incomplete_footprint')
        self.assertEqual(rows['left']['context_footprint']['short_side_m'], 9)
        self.assertEqual(district_window(dict(extent_m=[100, 502])).bounds, (-50, -251, 50, 251))
        for bad in ([100, 3], [100, 16387], [-16386, 4096], [True, 4], None):
            with self.assertRaises(ValueError):
                district_window(dict(extent_m=bad))

    def test_calibration_cannot_use_held_out_height(self):
        geometries = {f'plot-{i}': box(11*i, 0, 11*i+10, 10) for i in range(10)}
        shapes = {key: ContextShape.of(g) for key, g in geometries.items()}
        old = {key: Shape.of(g) for key, g in geometries.items()}
        held_key = 'plot-9'
        training = {key: 14 for key in shapes if key != held_key}
        def verify(value):
            return audit_context(old, shapes, training, {held_key: value}, {}, Neighbors(old, {}))

        first, second = verify(14), verify(80)
        self.assertEqual(first[0], {'consensus'})
        self.assertEqual(first[:2], second[:2])
        self.assertEqual(first[3], second[3])
        self.assertEqual(first[4][held_key]['height_m'], 14)
        self.assertEqual(second[2]['context']['mae_m'], 66)

    def test_overlap_and_identical_donors_do_not_duplicate_evidence(self):
        target = ContextShape.of(box(0, 0, 10, 10))
        overlapping = {f'near-{i}': ContextShape.of(box(i, 0, i+10, 10)) for i in range(1, 5)}
        model = ContextModel(overlapping, dict.fromkeys(overlapping, 14), {})
        self.assertEqual(model.predict('target', target, 9), (None, 'insufficient_samples'))

    def test_supplement_only_applies_to_old_fallback(self):
        plots = [plot(box(15*i, 0, 15*i+10, 10), key, height)
                 for i, (key, height) in enumerate((('override', 5), ('stale', 5), ('raw', 15), ('hand', 5)))]
        _, initial = resolve(plots, {})
        entries = {r['id']: dict(kind='documented', reference='建筑层数登记 1', floors=4,
                                 footprint_sha256=r['footprint_sha256']) for r in initial['buildings']}
        entries['stale']['footprint_sha256'] = 'stale'
        _, report = resolve(plots, dict(building_heights={'hand': dict(entries['hand'], kind='measured', height_m=8)},
                                        supplemental_heights=entries))
        rows = {r['id']: r for r in report['buildings']}
        self.assertEqual(rows['override']['prior_method'], 'footprint_width')
        self.assertEqual(rows['override']['method'], 'supplemental_override')
        self.assertEqual(rows['override']['height_m'], 17)
        self.assertEqual(rows['stale']['supplemental_status'], 'invalid_or_stale')
        self.assertEqual(rows['stale']['height_m'], 9)
        self.assertEqual(rows['raw']['method'], 'render_height')
        self.assertEqual(rows['hand']['method'], 'measured')
        self.assertEqual(report['summary']['estimated'], 2)
