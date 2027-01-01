"""按水平格行填充交通占用与覆盖，避免为每格分配坐标对象。"""
from collections import defaultdict
from collections.abc import ItemsView, MutableMapping
from itertools import chain
from math import ceil

import numpy as np
from shapely.geometry import LineString

from ..build.progress import counted
from .vectors import areas

WIDTHS = {'motorway': 6, 'trunk': 5, 'primary': 5, 'secondary': 4, 'tertiary': 3.5,
          'minor': 3, 'service': 2, 'living_street': 2}
NAMES = (None, 'walk', 'road', 'water', 'rail', 'plaza', 'crossing')
CODES = {kind: code for code, kind in enumerate(NAMES)}
KIND, PARK, RIVER, BRIDGE = 15, 32, 64, 128
LAMP_PERIOD = 59
LAMP_X_FACTOR = pow(149, -1, LAMP_PERIOD)


class RoadItems(ItemsView):
    def __iter__(self):
        return self._mapping._items()


class Roads(MutableMapping):
    def __init__(self, bounds, cells=None):
        self.bounds = bounds
        self.x, self.z, xmax, zmax = bounds
        self.width = xmax - self.x
        self.cells = (np.zeros((zmax - self.z, self.width), dtype='B') if cells is None else cells)
        self._flat = memoryview(self.cells.reshape(-1))

    def get(self, key, default=None):
        x, z = key
        x0, z0, x1, z1 = self.bounds
        if x0 <= x < x1 and z0 <= z < z1:
            code = self._flat[(z - z0) * self.width + x - x0] & KIND
            if code:
                return NAMES[code]
        return default

    def __getitem__(self, key):
        kind = self.get(key)
        if kind is None:
            raise KeyError(key)
        return kind

    def __contains__(self, key):
        return self.get(key) is not None

    def __setitem__(self, key, kind):
        x, z = key
        x0, z0, x1, z1 = self.bounds
        if not (x0 <= x < x1 and z0 <= z < z1):
            raise KeyError(key)
        self.cells[z - z0, x - x0] = CODES[kind]

    def __delitem__(self, key):
        if key not in self:
            raise KeyError(key)
        self[key] = None

    def __iter__(self):
        return (key for key, _ in self.items())

    def __len__(self):
        return sum(np.count_nonzero(row & KIND) for row in self.cells)

    def items(self):
        return RoadItems(self)

    def _items(self):
        for z, row in enumerate(self.cells, self.z):
            kinds = row & KIND
            xs = kinds.nonzero()[0]
            for x, code in zip(xs.tolist(), kinds[xs].tolist()):
                yield (x + self.x, z), NAMES[code]

    def walk_lamp_sites(self, bounds=None):
        left, front, right, back = self.bounds if bounds is None else bounds
        for z in range(front, back):
            row = self.cells[z - self.z]
            x0 = left + (-left - z * 613 * LAMP_X_FACTOR) % LAMP_PERIOD
            sites = row[x0 - self.x:right - self.x:LAMP_PERIOD] & KIND == CODES['walk']
            for index in sites.nonzero()[0].tolist():
                yield x0 + index * LAMP_PERIOD, z


def ring_spans(ring, bounds):
    """沿用格心交点和开闭边界，以跨度表达同一组格子。"""
    if len(ring) < 3:
        return
    xmin, zmin, xmax, zmax = bounds
    events = []
    for (ax, az), (bx, bz) in zip(ring, [*ring[1:], ring[0]]):
        first, last = max(zmin, ceil(min(az, bz) - .5)), min(zmax, ceil(max(az, bz) - .5))
        if first < last:
            events.append((first, last, ax, az, bx - ax, bz - az))
    events.sort()
    active = []
    index = 0
    z = events[0][0] if events else zmax
    while z < zmax and (active or index < len(events)):
        if not active:
            z = max(z, events[index][0])
        while index < len(events) and events[index][0] <= z:
            active.append(events[index])
            index += 1
        row = z + .5
        crossings = sorted(ax + dx * (row - az) / dz for _, _, ax, az, dx, dz in active)
        for left, right in zip(crossings[::2], crossings[1::2]):
            start, stop = max(xmin, ceil(left - .5)), min(xmax, ceil(right - .5))
            if start < stop:
                yield z, start, stop
        z += 1
        active = [edge for edge in active if edge[1] > z]


def area_spans(area, bounds):
    holes = defaultdict(list)
    for ring in area['holes']:
        for z, start, stop in ring_spans(ring, bounds):
            holes[z].append((start, stop))
    for z, start, stop in ring_spans(area['ring'], bounds):
        for left, right in sorted(holes.get(z, ())):
            if right <= start or left >= stop:
                continue
            if start < left:
                yield z, start, left
            start = right
        if start < stop:
            yield z, start, stop


def enough_water(spans):
    prefix = []
    size = 0
    for z, start, stop in spans:
        prefix.append((z, start, stop))
        size += stop - start
        if size >= 180:
            return chain(prefix, spans)
    return ()


def road_shapes(rows, river):
    """按来源顺序给出路肩、车道和铁路。铁路最后填空位。"""
    rails = []
    for row in counted(rows, len(rows), '铺设路网', 34, 36):
        kind, sub, bridge = row['kind'], row['subclass'], row['bridge']
        line = LineString(row['line'])
        if kind == 'rail':
            rails.append(line)
            continue
        if sub == 'corridor' or (bridge and kind == 'walk' and not river):
            continue
        if kind == 'road':
            radius = WIDTHS.get(row['class'], 2.5)
            yield line.buffer(radius + 2), 'walk', bridge
        else:
            radius = 3 if sub == 'pedestrian' else 1.2
        yield line.buffer(radius), kind, bridge
    for line in rails:
        yield line.buffer(6), 'rail', False


def cover(data, selection, bounds, *, cells=None):
    roads = Roads(bounds, cells)
    x0, z0 = roads.x, roads.z
    river = False
    for area in data['water']:
        for z, start, stop in enough_water(area_spans(area, selection)):
            roads.cells[z - z0, start - x0:stop - x0] |= RIVER
            river = True
    for area in data['green']:
        for z, start, stop in area_spans(area, selection):
            roads.cells[z - z0, start - x0:stop - x0] |= PARK
    for shape, kind, bridge in road_shapes(data['roads'], river):
        code = CODES['walk' if kind == 'rail' else kind]
        for area in areas(shape):
            for z, start, stop in area_spans(area, selection):
                row = roads.cells[z - z0, start - x0:stop - x0]
                if kind == 'road':
                    row &= 255 ^ KIND
                    row |= code
                else:
                    row |= (row & KIND == 0).astype('B') * code
                if bridge:
                    row |= BRIDGE
    return roads
