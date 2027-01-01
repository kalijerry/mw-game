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
    if 'extent_m' in spec:
        import numpy as np
        width,depth = spec['extent_m']
        surface['extent_m'] = [width,depth]
        # 原生世界固定 500 格。框内一格一米，框外只保留无建筑的缓坡。
        x,z = np.arange(500)-250, (np.arange(500)-250)[:,None]
        dx = np.maximum(0,abs(x+.5)-width/2+.5)
        dz = np.maximum(0,abs(z+.5)-depth/2+.5)
        edge = np.clip(1-np.maximum(dx,dz)/32,0,1)
        sampled = heights[np.clip(z,-depth//2,depth//2-1)+250,
                          np.clip(x,-width//2,width//2-1)+250]
        heights = heights[250,250]+(sampled-heights[250,250])*edge
    if spec.get('elevated'):
        surface['roads'] = [r for r in data['roads'] if not r['bridge'] and r['kind'] != 'rail']
    return make(surface, heights, spec['gain'])
