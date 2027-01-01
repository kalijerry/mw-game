"""从台北市白模叶节点提取逐栋底面和高程差。"""
from math import cos, radians, sin
from struct import unpack_from

import DracoPy
import numpy as np
from rasterio.warp import transform
from shapely import union_all
from shapely.geometry import Polygon

from ..production.storage import read
from ..regions.height_evidence import metres
from .geometry import WINDOW, bounds, local
from .providers import Feature


def attributes(folder, key, dtype, offset, count):
    raw = (folder / f'attributes/f_{key}/0').read_bytes()
    if unpack_from('<I', raw)[0] != count or len(raw) != count * np.dtype(dtype).itemsize + offset:
        raise ValueError('白模属性数目与叶节点不一致')
    return np.frombuffer(raw, dtype=dtype, offset=offset)


def lonlat(points, origin):
    lon, lat, alt = origin
    u, v = radians(lon), radians(lat)
    axes = np.array([[-sin(u), cos(u), 0],
                     [-sin(v)*cos(u), -sin(v)*sin(u), cos(v)],
                     [cos(v)*cos(u), cos(v)*sin(u), sin(v)]])
    base = np.asarray(transform('EPSG:4979', 'EPSG:4978', [lon], [lat], [alt])).ravel()
    ecef = points @ axes + base
    return np.asarray(transform('EPSG:4978', 'EPSG:4979', *ecef.T)).T


def faces_by_building(mesh, count):
    slots = [a['data'].ravel() for a in mesh.attributes
             if a['attribute_type'] == 4 and a['num_components'] == 1]
    if len(slots) != 1:
        raise ValueError('找不到白模叶节点的实体索引')
    owners = slots[0][mesh.faces]
    if owners.min() < 0 or owners.max() >= count or not (owners == owners[:, :1]).all():
        raise ValueError('白模三角面实体索引无效')
    order = np.argsort(owners[:, 0], kind='stable')
    limits = np.searchsorted(owners[order, 0], np.arange(count + 1))
    return (mesh.faces[order[start:end]] for start, end in zip(limits, limits[1:]))


def feature_rows(folder, node, center):
    row = node['mesh']['geometry']
    count = row['featureCount']
    mesh = DracoPy.decode((folder / 'geometries/1').read_bytes())
    vertices = lonlat(mesh.points, node['obb']['center'])
    ids = attributes(folder, 0, '<i4', 4, count)
    height, base, roof = (attributes(folder, i, '<f8', 8, count) for i in (3, 4, 5))
    west, south, east, north = bounds(center)
    for i, faces in enumerate(faces_by_building(mesh, count)):
        if not len(faces):
            continue
        points = vertices[faces]
        lo, hi = points.reshape(-1, 3).min(axis=0), points.reshape(-1, 3).max(axis=0)
        if hi[0] < west or lo[0] > east or hi[1] < south or lo[1] > north:
            continue
        if (not metres(height[i]) or abs(roof[i] - base[i] - height[i]) > .05
                or abs(hi[2] - lo[2] - height[i]) > .25):
            continue
        bottom = points[(points[:, :, 2] <= lo[2] + .15).all(axis=1), :, :2]
        polygon = union_all([Polygon(points) for points in bottom])
        if polygon.geom_type not in {'Polygon', 'MultiPolygon'} or not polygon.is_valid:
            continue
        plot = local(polygon, center).intersection(WINDOW)
        if plot.area >= 8:
            yield Feature(f"{row['resource']}:{ids[i]}", plot, round(float(height[i]), 2))


def features(cache, center):
    for node in read(cache / 'leaves.json'):
        folder = cache / 'nodes' / str(node['mesh']['geometry']['resource'])
        yield from feature_rows(folder, node, center)

def verify_cache(cache):
    """逐个校验可重放快照，只返回校验清单的摘要。"""
    from ..production.storage import file_hash

    manifest = cache / 'snapshot.json'
    index = read(manifest)
    expected = {'leaves.json'}
    for node in read(cache / 'leaves.json'):
        resource = node['mesh']['geometry']['resource']
        if type(resource) is not int or resource < 0:
            raise ValueError('白模叶节点资源编号不合法')
        folder = f'nodes/{resource}'
        expected.add(f'{folder}/geometries/1')
        expected.update(f'{folder}/attributes/f_{field}/0' for field in (0, 3, 4, 5))
    if set(index) != expected or any(file_hash(cache / key) != index[key] for key in expected):
        raise ValueError('白模叶节点快照摘要不符')
    return file_hash(manifest)
