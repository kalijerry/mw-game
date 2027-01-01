"""用原始建筑层数标签和独立半米栅格核对单层屋面。"""
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import urlencode
from urllib.request import Request, urlopen

from shapely import polygonize, union_all
from shapely.geometry import LineString, Polygon, box

from ..production import catalog
from ..production.storage import file_hash, read
from ..regions.height_evidence import footprint
from .geometry import WINDOW, bounds, geographic, local
from .providers import Feature
from .review import review
from .survey import save


MAX_BYTES = 10_000_000
ENDPOINT = 'https://overpass-api.de/api/interpreter'
NON_BUILDINGS = {'no', 'construction', 'proposed', 'demolished', 'razed', 'ruins', 'roof'}


def query(sites):
    parts = []
    for slug, pending in sites.items():
        if pending:
            west, south, east, north = bounds(catalog.load(slug)['center'])
            bbox = ','.join(f'{value:.7f}' for value in (south, west, north, east))
            parts.append(f'nwr["building"][~"^(height|building:levels)$"~"."]({bbox});')
    statement = '[out:json][timeout:20];(' + ''.join(parts) + ');out geom;'
    return f'{ENDPOINT}?{urlencode(dict(data=statement))}'


def checked_payload(path):
    if not 0 < path.stat().st_size < MAX_BYTES:
        raise ValueError('原始建筑图层大小不符')
    payload = read(path)
    if ('remark' in payload or not isinstance(payload.get('elements'), list)
            or not payload.get('osm3s', {}).get('timestamp_osm_base')):
        raise ValueError('原始建筑图层不完整')
    return payload


def fetch(cache, sites):
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / 'source.json'
    lock = cache / 'snapshot.json'
    if lock.exists():
        return load(cache, sites)
    url = query(sites)
    request = Request(url, headers={'User-Agent': 'mw-game-district-elevation/1.0'})
    with TemporaryDirectory(dir=cache) as directory:
        temporary = Path(directory) / path.name
        with urlopen(request, timeout=35) as response:
            temporary.write_bytes(response.read(MAX_BYTES + 1))
        payload = checked_payload(temporary)
        temporary.replace(path)
    save(lock, dict(url=url, sha256=file_hash(path),
                    observed_utc=payload['osm3s']['timestamp_osm_base']))
    return load(cache, sites)


def load(cache, sites):
    path = cache / 'source.json'
    raw = checked_payload(path)
    lock = read(cache / 'snapshot.json')
    if lock != dict(url=query(sites), sha256=file_hash(path),
                    observed_utc=raw['osm3s']['timestamp_osm_base']):
        raise ValueError('原始建筑图层快照与查询窗口或摘要不符')
    return raw['elements'], lock


def coordinates(row):
    return [(item['lon'], item['lat']) for item in row.get('geometry', ()) if item is not None]


def geometry(row):
    if row['type'] == 'way':
        points = coordinates(row)
        return Polygon(points) if len(points) >= 4 and points[0] == points[-1] else None
    if row['type'] != 'relation' or row['tags'].get('type') != 'multipolygon':
        return None
    rings = {}
    for role in ('outer', 'inner'):
        paths = [coordinates(member) for member in row.get('members', ()) if member.get('role') == role]
        rings[role] = union_all(polygonize([LineString(path) for path in paths if len(path) >= 2]).geoms)
    return rings['outer'].difference(rings['inner'])


def candidates(elements, center):
    envelope = box(*bounds(center, padding=150))
    for row in elements:
        tags = row['tags']
        if tags['building'] in NON_BUILDINGS:
            continue
        shape = geometry(row)
        if shape is None or shape.is_empty or not shape.is_valid or not envelope.intersects(shape):
            continue
        clipped = local(shape, center).intersection(WINDOW)
        if clipped.area >= 8:
            floors = 1 if tags.get('building:levels') == '1' and 'height' not in tags else None
            yield Feature(f"{row['type']}/{row['id']}", clipped, floors=floors)


def corroborate(geometry, values, affine):
    """用贴边内缩的实测覆盖度确认主体为一个矮屋面。"""
    import numpy as np
    from .roof_core import sample_core

    inner, all_inner, _ = sample_core(geometry, values, affine, affine.a)
    outer, all_outer, _ = sample_core(geometry, values, affine, .5 * affine.a)
    inside = int(np.sum((inner >= 2.5) & (inner <= 6.5)))
    shell = int(np.sum((outer >= 2.5) & (outer <= 6.5)))
    matched = all_inner >= 12 and inside >= .85 * all_inner and shell >= .80 * all_outer
    return dict(core_cells=all_inner, shell_cells=all_outer, core_low_cells=inside,
                shell_low_cells=shell, reason='accepted' if matched else 'one_floor_not_confirmed')


def review_levels(elements, lock, source, center, buildings, report):
    from rasterio.warp import transform_geom
    from shapely.geometry import mapping, shape
    from .paris_lidar import CRS, grid

    lidar, _, digest = source
    values, affine = grid(lidar, center)
    ref = f"osm_floor@{lock['sha256']}"
    evidence, audit = review(buildings, report, list(candidates(elements, center)), ref)
    plots = {plot['id']: plot for plot in buildings}
    for key, row in list(evidence.items()):
        detail = audit['plots'][key]
        plot, _ = footprint(plots[key])
        projected = shape(transform_geom('EPSG:4326', CRS, mapping(geographic(plot, center))))
        support = corroborate(projected, values, affine)
        detail.update(support)
        floor_estimate = 4 * row['floors'] + 1
        if support['reason'] == 'accepted' and floor_estimate == detail['prior_m']:
            detail['reason'] = 'same_rendered_height'
        if detail['reason'] != 'accepted':
            del evidence[key]
            continue
        row.update(kind='estimate', height_m=floor_estimate,
                   reference=f"{row['reference']}+fr_ign_lidar_hd@{digest}/one_floor_check")
        detail.update(row, confidence='low')
    return evidence, audit['plots']
