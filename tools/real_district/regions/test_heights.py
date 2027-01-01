"""建筑高度的来源优先级、缺测回退和评估隔离。"""
from unittest import TestCase

from tools.real_district.regions.height_model import Neighbors, Shape
from tools.real_district.regions.heights import evaluate, resolve


def rectangle(key, x, height=5):
    return dict(id=key, render_height=height,
                ring=[[x, 0], [x + 10, 0], [x + 10, 10], [x, 10]], holes=[])


def record(report):
    return {row['id']: row for row in report['buildings']}


class HeightTest(TestCase):
    def test_source_priority_and_report(self):
        plots = [rectangle('raw', 0, 18), rectangle('survey', 20, 12),
                 rectangle('floors', 40), rectangle('missing', 60),
                 rectangle('reserve', 80, 65), rectangle('estimate', 100)]
        manifest = dict(reserve={'reserve': [85, 5]})
        _, original = resolve(plots, manifest)
        keys = record(original)
        manifest['building_heights'] = {
            'survey': dict(footprint_sha256=keys['survey']['footprint_sha256'],
                           kind='measured', reference='测点记录 1', height_m=4.2, floors=1),
            'floors': dict(footprint_sha256=keys['floors']['footprint_sha256'],
                           kind='documented', reference='楼层登记 2', floors=4),
            'estimate': dict(footprint_sha256=keys['estimate']['footprint_sha256'],
                             kind='estimate', reference='轮廓照片 3', height_m=9.5),
        }
        builds, report = resolve(plots, manifest)
        self.assertEqual([b['id'] for b in builds], [p['id'] for p in plots])
        rows = record(report)
        self.assertEqual(rows['raw']['method'], 'render_height')
        self.assertEqual((builds[1]['height'], builds[1]['height_source']), (4, 'measured'))
        self.assertEqual(rows['survey']['input_render_height_m'], 12)
        self.assertEqual(rows['survey']['evidence']['height_m'], 4.2)
        self.assertEqual((builds[2]['height'], builds[2]['floors']), (17, 4))
        self.assertEqual(rows['missing']['height_m'], 9)
        self.assertEqual(rows['reserve']['method'], 'reserved')
        self.assertIsNone(rows['reserve']['height_m'])
        self.assertEqual(rows['estimate']['confidence'], 'low')
        summary = report['summary']
        self.assertEqual([summary[k] for k in ('source', 'measured', 'estimated', 'reserved')], [1, 1, 3, 1])
        self.assertEqual(summary['missing_render_height'], 3)

    def test_rejects_bad_or_stale_correction(self):
        plots = [rectangle('plot', 0)]
        _, report = resolve(plots, {})
        key = record(report)['plot']['footprint_sha256']
        row = dict(footprint_sha256=key, kind='measured', reference='测点记录 1', height_m=8)
        for bad in (dict(row, reference=' '), dict(row, height_m=True),
                    dict(row, height_m=float('nan')), dict(row, floors=80),
                    dict(row, height_m=None, floors=4), dict(row, footprint_sha256='stale')):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                resolve(plots, dict(building_heights={'plot': bad}))
        with self.assertRaisesRegex(ValueError, '轮廓'):
            resolve([rectangle('plot', 1)], dict(building_heights={'plot': row}))
        with self.assertRaisesRegex(ValueError, '轮廓'):
            resolve(plots, dict(building_heights={'plot': row}, reserve={'plot': [5, 5]}))

    def test_compatible_consensus_and_conservative_cap(self):
        subject = Shape(0, 0, 10, 100, False)
        shapes = {str(i): Shape(i * 5, 0, 10, 100, False) for i in range(1, 5)}
        shapes['wide'] = Shape(1, 0, 25, 100, False)
        shapes['clipped'] = Shape(2, 0, 10, 100, True)
        shapes['distant'] = Shape(110, 0, 10, 100, False)
        heights = dict.fromkeys(shapes, 45)
        heights['4'] = 9
        model = Neighbors(shapes, heights)
        self.assertEqual(model.predict('missing', subject), (18, [('1', 45), ('2', 45), ('3', 45)]))
        self.assertEqual(model.predict('1', subject), (9, []))
        self.assertEqual(model.predict('edge', shapes['clipped']), (9, []))

    def test_holdout_cannot_select_method_or_supply_its_neighbors(self):
        shapes = {f'plot-{i}': Shape(i * 7, 0, 10, 100, False) for i in range(7)}
        expected = dict.fromkeys(shapes, 14)
        hashes = dict.fromkeys(shapes, '1')
        hashes['plot-6'] = '0'
        enabled, calibration, gate, cases, holdout = evaluate(shapes, expected, hashes)
        self.assertTrue(enabled)
        self.assertEqual(gate['neighbor']['samples'], 6)
        self.assertNotIn('plot-6', calibration)
        self.assertEqual(cases['plot-6']['height_m'], 14)
        self.assertEqual(holdout['overall']['baseline_mae_m'], 5)
        expected['plot-6'] = 80
        revised = evaluate(shapes, expected, hashes)
        self.assertEqual(revised[:3], (enabled, calibration, gate))
        self.assertEqual(revised[4]['overall']['mae_m'], 66)
        hashes['plot-5'] = '0'
        disabled = evaluate(shapes, expected, hashes)
        self.assertFalse(disabled[0])
        self.assertEqual(disabled[3]['plot-6']['height_m'], 9)
