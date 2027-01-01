"""锁定可定位的公开竣工记录、设计说明和底图建筑对象。"""
from datetime import datetime, timezone
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import urlencode
from urllib.request import Request, urlopen

from shapely.geometry import Point, box

from ..production import catalog
from ..production.storage import file_hash, read
from .geometry import WINDOW, bounds, local
from .osm_levels import geometry
from .survey import save


SITES = {'cn_nantou', 'tw', 'tw_dihua'}
PERMITS = ('https://data.taipei/api/dataset/c876ff02-af2e-4eb8-bd33-d444f5052733/'
           'resource/0f3f9675-8356-4f1a-9908-1ce8892012fa/download')
DESIGN = 'https://www.archiposition.com/items/20180905045601'


def requests():
    clauses = []
    for slug in sorted(SITES):
        west, south, east, north = bounds(catalog.load(slug)['center'])
        bbox = ','.join(f'{num:.7f}' for num in (south, west, north, east))
        clauses.append(f'nwr["building"]({bbox});node["addr:housenumber"]["addr:street"]["name"]({bbox});')
    statement = '[out:json][timeout:25];(' + ''.join(clauses) + ');out geom;'
    osm = 'https://overpass-api.de/api/interpreter?' + urlencode(dict(data=statement))
    return {
        'buildings.json': (osm, 15_000_000),
        'occupancy.xml': (PERMITS, 100_000_000),
    }


def lock(cache):
    rows = {}
    for name, (url, limit) in requests().items():
        path = cache / name
        if not 0 < path.stat().st_size < limit:
            raise ValueError(f'公开楼高记录大小不符 {name}')
        rows[name] = dict(url=url, sha256=file_hash(path))
    osm = read(cache / 'buildings.json')
    if 'remark' in osm or not osm.get('elements') or not osm.get('osm3s', {}).get('timestamp_osm_base'):
        raise ValueError('建筑对象数据不完整')
    design = cache / 'design-values.json'
    if design.is_file():
        rows[design.name] = dict(url=DESIGN, sha256=file_hash(design))
    return dict(schema=1, files=rows, osm_utc=osm['osm3s']['timestamp_osm_base'])


def fetch(cache):
    cache.mkdir(parents=True, exist_ok=True)
    manifest = cache / 'building-records.json'
    if manifest.exists():
        return verify_cache(cache)
    for name, (url, limit) in requests().items():
        path = cache / name
        if path.exists():
            continue
        request = Request(url, headers={'User-Agent': 'mw-game-district-elevation/1.0'})
        with TemporaryDirectory(dir=cache) as directory:
            temporary = Path(directory) / name
            with urlopen(request, timeout=45) as response, temporary.open('wb') as stream:
                size = 0
                while chunk := response.read(1 << 20):
                    size += len(chunk)
                    if size >= limit:
                        raise ValueError(f'公开楼高数据大小超出范围 {name}')
                    stream.write(chunk)
            temporary.rename(path)
    save(manifest, dict(lock(cache), retrieved_utc=datetime.now(timezone.utc).isoformat()))
    return verify_cache(cache)


def verify_cache(cache):
    manifest = cache / 'building-records.json'
    snapshot = read(manifest)
    if dict(snapshot, retrieved_utc=None) != dict(lock(cache), retrieved_utc=None):
        raise ValueError('建筑记录快照与已锁定输入不符')
    return snapshot


def raw_geometry(cache, center):
    envelope = box(*bounds(center))
    for row in read(cache / 'buildings.json')['elements']:
        tags = row.get('tags', {})
        kind = row['type']
        if kind == 'node':
            if 'addr:housenumber' not in tags:
                continue
            source = Point(row['lon'], row['lat'])
        else:
            if tags.get('building') in {None, 'no', 'proposed', 'construction', 'demolished', 'razed'}:
                continue
            source = geometry(row)
        if source is None or source.is_empty or not source.is_valid or not envelope.intersects(source):
            continue
        clipped = local(source, center).intersection(WINDOW)
        if not clipped.is_empty:
            yield f"{kind}/{row['id']}", clipped, tags
