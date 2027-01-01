"""按全局区块对齐分配核心，每格的建筑所有权由全局编号顺序决定。"""
from functools import lru_cache
import json
from math import ceil, floor

import numpy as np
from shapely.geometry import box
from shapely.strtree import STRtree

from ..buildings.facades import RADIUS, candidates
from .landcover import area_spans

BLOCK_METERS = 768
OVERLAP = 16


def intersection(a, b):
    return max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3])


def cores(bounds):
    xmin, zmin, xmax, zmax = bounds
    step = BLOCK_METERS
    for z in range(zmin // step * step, zmax, step):
        for x in range(xmin // step * step, xmax, step):
            yield intersection(bounds, (x, z, x + step, z + step))


def halo(core, bounds):
    left, front, right, back = core
    return intersection(bounds, (left - OVERLAP, front - OVERLAP, right + OVERLAP, back + OVERLAP))


def shape(bounds):
    x, z, right, back = bounds
    return back - z, right - x


def window(bounds, area):
    x, z, _, _ = bounds
    left, front, right, back = area
    return slice(front - z, back - z), slice(left - x, right - x)


def write_plots(path, buildings):
    records = []
    with (path / 'plots.jsonl').open('wb') as stream:
        for row in sorted(buildings, key=lambda plot: plot['id']):
            xs, zs = zip(*row['ring'])
            rect = (floor(min(xs)), floor(min(zs)), ceil(max(xs)), ceil(max(zs)))
            payload = json.dumps(row, separators=(',', ':')).encode()
            records.append((rect, stream.tell(), len(payload)))
            stream.write(payload + b'\n')
    (path / 'plots.json').write_text(json.dumps(records, separators=(',', ':')), encoding='utf-8')


class Plots:
    def __init__(self, path, bounds, selection, owners):
        self.bounds = bounds
        self.selection = selection
        self.owners = owners
        records = json.loads((path / 'plots.json').read_text(encoding='utf-8'))
        self.records = records
        self.tree = STRtree([box(*rect) for rect, _, _ in records])
        stream = (path / 'plots.jsonl').open('rb')

        def read(index):
            _, start, length = records[index]
            stream.seek(start)
            return json.loads(stream.read(length))

        self.row = lru_cache(maxsize=512)(read)

    def nearby(self, rect):
        return sorted(self.tree.query(box(*rect)).tolist())

    def __contains__(self, cell):
        x, z = cell
        xmin, zmin, xmax, zmax = self.bounds
        return bool(xmin <= x < xmax and zmin <= z < zmax and self.owners[z - zmin, x - xmin])

    def claim(self, core, roads):
        xmin, zmin, _, _ = self.bounds
        scope = intersection(core, self.selection)
        for index in self.nearby(scope):
            building = self.row(index)
            area = {'ring': building['ring'], 'holes': building.get('holes', ())}
            for z, start, stop in area_spans(area, scope):
                cut = z - zmin, slice(start - xmin, stop - xmin)
                row = self.owners[cut]
                row[(row == 0) & (roads[cut] == 0)] = index + 1

    def cells(self, index):
        rect = intersection(self.records[index][0], self.selection)
        left, front, right, back = rect
        if left >= right or front >= back:
            return set()
        zs, xs = np.nonzero(self.owners[window(self.bounds, rect)] == index + 1)
        return set(zip((xs + left).tolist(), (zs + front).tolist()))

    def featured(self):
        ids = self.nearby((-RADIUS, -RADIUS, RADIUS + 1, RADIUS + 1))
        return candidates((self.row(index), self.cells(index)) for index in ids)
