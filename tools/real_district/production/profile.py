"""从冻结图层选择地标占位。以快照内编号和质心双重核对，换版不得误删其他建筑。"""
from math import hypot

from shapely.geometry import Polygon

from ..regions.terrain import make


def generate(data, heights, spec):
    plots = {p['id']: p for p in data['buildings']}
    reservations = spec.get('reserve', {})
    for key, expected in reservations.items():
        if key not in plots:
            raise ValueError(f'地标轮廓缺失 {key}')
        p = plots.pop(key)
        c = Polygon(p['ring'], p['holes']).centroid
        if hypot(c.x-expected[0], c.y-expected[1]) > 0.1:
            raise ValueError(f'地标位置有变 {key}')
    data['reserved'] = sorted(reservations)
    surface = dict(data, buildings=list(plots.values()))
    if spec.get('elevated'):
        surface['roads'] = [r for r in data['roads'] if not r['bridge'] and r['kind'] != 'rail']
    return make(surface, heights, spec['gain'])
