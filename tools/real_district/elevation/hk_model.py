"""香港逐栋三维模型的外轮廓投影和垂直范围，仅供高度核对。"""
from collections import defaultdict
from hashlib import sha256
from json import loads
from pathlib import PurePosixPath
from struct import unpack_from

import numpy as np
from rasterio.warp import transform
from shapely import union_all
from shapely.geometry import Polygon

from ..production.storage import file_hash, read
from ..regions.height_evidence import metres
from .geometry import WINDOW, bounds, local
from .providers import Feature

TYPES = {5121: 'u1', 5123: '<u2', 5125: '<u4', 5126: '<f4'}


def unpack(raw):
    magic, version, size, ft_json, ft_bin, bt_json, bt_bin = unpack_from('<4s6I', raw)
    if (magic, version, size, ft_bin, bt_bin) != (b'b3dm', 1, len(raw), 0, 0):
        raise ValueError('不支持的三维模型瓦片容器')
    feature = loads(raw[28:28+ft_json])
    batch = loads(raw[28+ft_json:28+ft_json+bt_json])
    start = 28 + ft_json + bt_json
    glb, version, size, json_size, tag = unpack_from('<4s3I4s', raw, start)
    if (glb, version, size, tag) != (b'glTF', 2, len(raw) - start, b'JSON'):
        raise ValueError('不支持的建筑模型数据')
    attributes = loads(raw[start+20:start+20+json_size])
    binary_start = start + 20 + json_size
    binary_size, tag = unpack_from('<I4s', raw, binary_start)
    if tag != b'BIN\0' or binary_start + 8 + binary_size != len(raw):
        raise ValueError('建筑模型二进制缓存长度不符')
    return feature, batch, attributes, memoryview(raw)[binary_start+8:]


def vector(spec, data, index):
    row = spec['accessors'][index]
    block = spec['bufferViews'][row['bufferView']]
    width = {'SCALAR': 1, 'VEC3': 3}[row['type']]
    if row.get('sparse') or block['buffer'] != 0:
        raise ValueError('未识别的模型顶点编码')
    dtype = np.dtype(TYPES[row['componentType']])
    offset = block.get('byteOffset', 0) + row.get('byteOffset', 0)
    stride = block.get('byteStride', width * dtype.itemsize)
    return np.ndarray((row['count'], width), dtype, buffer=data, offset=offset,
                      strides=(stride, dtype.itemsize))


def components(raw, matrix):
    feature, batch, spec, data = unpack(raw)
    if any(set(node) & {'matrix', 'translation', 'rotation', 'scale'} for node in spec['nodes']):
        return
    hierarchy = batch['extensions']['3DTILES_batch_table_hierarchy']
    names = hierarchy['classes'][0]['instances']['names']
    if len(names) != feature['BATCH_LENGTH']:
        raise ValueError('建筑模型实体编号不符')
    triangles = defaultdict(list)
    for mesh in spec['meshes']:
        for part in mesh['primitives']:
            if part['mode'] != 4:
                continue
            rows = part['attributes']
            positions = vector(spec, data, rows['POSITION'])
            batch_ids = vector(spec, data, rows['_BATCHID']).ravel().astype(int)
            face = vector(spec, data, part['indices']).reshape(-1, 3)
            ids = batch_ids[face]
            if not (ids == ids[:, :1]).all():
                continue
            xyz = positions[:, [0, 2, 1]] * [1, -1, 1]
            rtc = feature.get('RTC_CENTER', [0, 0, 0])
            ecef = (xyz + rtc) @ matrix[:3, :3].T + matrix[:3, 3]
            lonlat = np.asarray(transform('EPSG:4978', 'EPSG:4979', *ecef.T)).T
            for index in np.unique(ids):
                if names[index].startswith('B'):
                    triangles[names[index]].append(lonlat[face[ids[:, 0] == index]])
    for name, parts in triangles.items():
        yield name, np.concatenate(parts)


def feature_shape(triangles, center):
    west, south, east, north = bounds(center)
    points = triangles.reshape(-1, 3)
    xmin, ymin, base = points.min(axis=0)
    xmax, ymax, roof = points.max(axis=0)
    if xmax < west or xmin > east or ymax < south or ymin > north or not metres(roof - base):
        return None
    polygons = [Polygon(face[:, :2]) for face in triangles]
    flat = [polygon for polygon in polygons if polygon.is_valid and polygon.area > 1e-14]
    body = union_all(flat)
    if body.geom_type not in {'Polygon', 'MultiPolygon'} or not body.is_valid:
        return None
    shape = local(body, center).intersection(WINDOW)
    if shape.area >= 8:
        return shape, round(float(roof - base), 1)
    return None


def features(cache, center):
    rows = defaultdict(list)
    for url, matrix in read(cache / 'leaves.json'):
        if not PurePosixPath(url).name.startswith('F_Tile_'):
            continue
        path = cache / sha256(url.encode()).hexdigest()
        for name, points in components(path.read_bytes(), np.asarray(matrix)):
            rows[name].append(points)
    for name, parts in sorted(rows.items()):
        shape = feature_shape(np.concatenate(parts), center)
        if shape is not None:
            yield Feature(name, *shape)


def verify_cache(cache):
    lock = cache / 'snapshot.json'
    entries = read(lock)
    expected = {'leaves.json'} | {
        sha256(url.encode()).hexdigest() for url, _ in read(cache / 'leaves.json')}
    if set(entries) != expected or any(file_hash(cache / key) != entries[key] for key in expected):
        raise ValueError('香港三维模型瓦片快照摘要不符')
    return file_hash(lock)
