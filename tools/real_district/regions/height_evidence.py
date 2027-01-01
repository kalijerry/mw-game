"""锁定轮廓与逐栋校正，避免将旧快照的记录施加给另一栋楼。"""
from hashlib import sha256
from math import isfinite
from numbers import Real

from shapely import to_wkb
from shapely.geometry import Polygon


def metres(value, upper=320):
    return (isinstance(value, Real) and not isinstance(value, bool)
            and 0 < value <= upper and isfinite(value))


def footprint(plot):
    geometry = Polygon(plot['ring'], plot.get('holes', []))
    return geometry, geometry_digest(geometry)


def geometry_digest(geometry):
    return sha256(to_wkb(geometry.normalize(), byte_order=1)).hexdigest()


def correction(row, fingerprint, key):
    if not isinstance(row, dict) or row.get('footprint_sha256') != fingerprint:
        raise ValueError(f'建筑高度校正轮廓缺失或已变化 {key}')
    kind, reference = row.get('kind'), row.get('reference')
    if kind not in ('measured', 'documented', 'estimate') or not (
            isinstance(reference, str) and reference.strip()):
        raise ValueError(f'建筑高度校正缺少有效来源 {key}')
    height, floors = row.get('height_m'), row.get('floors')
    if height is not None and not metres(height):
        raise ValueError(f'建筑高度校正米数无效 {key}')
    if floors is not None and (type(floors) is not int or not 1 <= floors <= 79):
        raise ValueError(f'建筑高度校正层数无效 {key}')
    if height is None and (floors is None or kind == 'measured'):
        raise ValueError(f'建筑高度校正缺少数值或测量米数 {key}')
    return dict(kind=kind, reference=reference, height_m=height, floors=floors)


def corrections(manifest, fingerprints):
    rows = manifest.get('building_heights', {})
    if not isinstance(rows, dict):
        raise ValueError('建筑高度校正须按轮廓编号登记')
    result = {}
    for key, row in rows.items():
        if key not in fingerprints or key in manifest.get('reserve', {}):
            raise ValueError(f'建筑高度校正轮廓缺失或已变化 {key}')
        result[key] = correction(row, fingerprints[key], key)
    return result
