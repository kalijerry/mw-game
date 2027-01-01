"""从冻结图层选择地标占位。以快照内编号和质心双重核对，换版不得误删其他建筑。"""
from math import hypot

from shapely.geometry import Polygon

from ..regions.extent import LEGACY, field, validate
from ..regions.terrain import make


def generate(data, heights, spec, *, blocks=None, workers=1):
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
    if 'extent_m' in spec:
        extent = validate(spec['extent_m'])
        surface['extent_m'] = list(extent)
        if extent != LEGACY and field(extent) == LEGACY:
            heights = fade_surroundings(heights, *extent)
    if spec.get('elevated'):
        surface['roads'] = [r for r in data['roads'] if not r['bridge'] and r['kind'] != 'rail']
    if blocks is not None:
        from ..regions import city
        return city.make(surface, heights, spec['gain'], cache=blocks, workers=workers)
    return make(surface, heights, spec['gain'])


def fade_surroundings(heights, width, depth):
    import numpy as np

    half = LEGACY[0] // 2
    x = np.arange(LEGACY[0]) - half
    z = (np.arange(LEGACY[1]) - half)[:, None]
    dx = np.maximum(0, abs(x + .5) - width / 2 + .5)
    dz = np.maximum(0, abs(z + .5) - depth / 2 + .5)
    fade = np.clip(1 - np.maximum(dx, dz) / 32, 0, 1)
    sampled = heights[np.clip(z, -depth // 2, depth // 2 - 1) + half,
                      np.clip(x, -width // 2, width // 2 - 1) + half]
    center = heights[half, half]
    return center + (sampled - center) * fade
