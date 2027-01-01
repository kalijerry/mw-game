"""为所有空间地块准备共同的道路、水位和标高栅格。"""
from hashlib import file_digest, sha256
import json

import numpy as np

from ..build.world import Surface
from .city_layout import shape, window
from .landcover import Roads, cover
from .terrain import ground_heights, paint_materials

LAYERS = 'roads.u8', 'height.u8', 'material.u8'
CACHE_VERSION = 1


def identity(data, elevation, gain):
    digest = sha256(repr((CACHE_VERSION, elevation.shape, elevation.dtype.str, gain)).encode())
    for key in ('extent_m', 'water', 'green', 'roads', 'buildings'):
        digest.update(key.encode())
        rows = data.get(key, ())
        for row in rows:
            payload = json.dumps(row, sort_keys=True, separators=(',', ':')).encode()
            digest.update(len(payload).to_bytes(8, 'little'))
            digest.update(payload)
    for start in range(0, elevation.shape[0], 64):
        digest.update(memoryview(np.ascontiguousarray(elevation[start:start + 64])).cast('B'))
    return digest.hexdigest()


def file_hash(path):
    with path.open('rb') as stream:
        return file_digest(stream, 'sha256').hexdigest()


def _cached(path, bounds):
    try:
        info = json.loads((path / 'ground.json').read_text(encoding='utf-8'))
        depth, width = shape(bounds)
        for name in LAYERS:
            file = path / name
            if file.stat().st_size != depth * width or file_hash(file) != info['files'][name]:
                return None
        level = info['level']
        return level if type(level) is int and 0 < level < 190 else None
    except (OSError, ValueError, KeyError, TypeError):
        return None


def prepare(path, scratch, bounds, selection, data, elevation, gain):
    level = _cached(path, bounds)
    if level is not None:
        return level
    dims = shape(bounds)
    planes = [np.memmap(scratch / name, mode='w+', dtype='B', shape=dims) for name in LAYERS]
    roads, heights, materials = planes
    try:
        cover(data, selection, bounds, cells=roads)
        ground_heights(elevation, dims[1], dims[0], gain, True, output=heights)
        _, level = paint_materials(roads, heights, bounds, selection, True, 'extent_m' not in data,
                                   output=materials)
        for plane in planes:
            plane.flush()
    finally:
        for plane in planes:
            plane._mmap.close()
    files = {name: file_hash(scratch / name) for name in LAYERS}
    info = scratch / 'ground.json'
    info.write_text(json.dumps(dict(level=level, files=files)), encoding='utf-8')
    for name in LAYERS:
        (scratch / name).replace(path / name)
    info.replace(path / info.name)
    return level


class Ground:
    def __init__(self, path, bounds, *, mutable_roads=False):
        self.bounds = bounds
        dims = shape(bounds)
        self.roads = Roads(bounds, np.memmap(path / LAYERS[0], mode='c' if mutable_roads else 'r',
                                             dtype='B', shape=dims))
        self.heights = np.memmap(path / LAYERS[1], mode='r', dtype='B', shape=dims)
        self.materials = np.memmap(path / LAYERS[2], mode='r', dtype='B', shape=dims)
        self.height_bytes = memoryview(self.heights.reshape(-1))
        self.material_bytes = memoryview(self.materials.reshape(-1))
        self.surface = Surface(bounds, self.height_bytes)

    def excerpt(self, core):
        region = window(self.bounds, core)
        return self.heights[region].tobytes(), self.materials[region].tobytes()

    def close(self):
        self.height_bytes.release()
        self.material_bytes.release()
        self.roads._flat.release()
        self.heights = self.materials = self.roads.cells = None
