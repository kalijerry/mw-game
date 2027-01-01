from copy import deepcopy
from unittest import TestCase

from .calibrate import estimate


def sample():
    rows, evidence = [], {}
    for i in range(16):
        key = f'plot-{i:05d}'
        fp = f'{i:064x}'
        event = dict(kind='documented',height_m=27,floors=None,reference=f'archive/{i}')
        evidence[key] = dict(event,footprint_sha256=fp)
        rows.append(dict(id=key,center=[(i%4)*100,(i//4)*100],height_m=27,baseline_m=13,
                         method='supplemental_override',supplemental_method='documented_height',
                         evidence=event,footprint_sha256=fp))
    rows.append(dict(id='target',baseline_m=13,height_m=13,method='footprint_width',
                     center=[150,150],footprint_sha256='f'*64))
    return dict(buildings=rows),evidence


class CalibrationTest(TestCase):
    def test_spatial_validation_shrinks_the_shift(self):
        report,data = sample()
        original = deepcopy(data)
        values,audit = estimate(report,data)
        self.assertEqual(data,original)
        self.assertEqual(values['target']['kind'],'estimate')
        self.assertEqual(values['target']['height_m'],19)
        self.assertEqual(audit['added'],1)
        self.assertEqual(audit['groups']['13']['sectors'],16)
        self.assertEqual(len(audit['groups']['13']['cases']),16)
        rerun,again = estimate(report,values)
        self.assertEqual(rerun,values)
        self.assertEqual(again['added'],0)

    def test_exclude_stale_repeated_and_clustered_samples(self):
        for case in ['stale','clustered','repeated','estimated','edge','remote','no_gain']:
            with self.subTest(case=case):
                report,data = sample()
                rows = report['buildings']
                for r in rows[:-1]:
                    source = data[r['id']]
                    if case=='stale':
                        source['footprint_sha256']='e'*64
                    if case=='clustered':
                        r['center']=[70,80]
                    if case=='repeated':
                        r['evidence']['reference']=source['reference']='repeated'
                    if case=='estimated':
                        r['supplemental_method']='manual_estimate'
                    if case=='no_gain':
                        r['height_m']=r['evidence']['height_m']=source['height_m']=13
                if case=='edge':
                    rows[-1]['restored_context_footprint']=True
                if case=='remote':
                    rows[-1]['center']=[600,600]
                if case=='stale':
                    with self.assertRaises(ValueError):
                        estimate(report,data)
                else:
                    values,audit = estimate(report,data)
                    self.assertNotIn('target',values)
                    self.assertEqual(audit['added'],0)

    def test_new_direct_record_has_priority(self):
        report,data = sample()
        data['target']=dict(kind='documented',height_m=23,reference='survey',
                            footprint_sha256=report['buildings'][-1]['footprint_sha256'])
        self.assertEqual(estimate(report,data)[0],data)
