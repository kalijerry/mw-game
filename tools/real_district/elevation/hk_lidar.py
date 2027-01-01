"""锁定土木工程拓展署 2020 年半米激光雷达栅格并重放屋高。"""
from contextlib import ExitStack
from datetime import datetime, timezone
import re
from urllib.request import Request, urlopen
from zipfile import ZipFile

from shapely.geometry import box, shape

from ..production.storage import file_hash, read
from .geometry import bounds, geographic
from .survey import save


INDEX = ('https://portal.csdi.gov.hk/csdi-webpage/file-api?'
         'dataset_id=cedd_rcd_1629267205233_87895&format=geojson&layer_name={kind}_2020')
TILES = 'https://bulkdata.csdi.gov.hk/cedd/lidar/2020{kind}/{name}'
GRIDS = ('dsm', 'dtm')
SITES = {'hk', 'hk_saiyeungchoi'}
MAX_BYTES = 20_000_000


def selection(cache, slug, center):
    window = box(*bounds(center))
    indices, archives = {}, {}
    for kind in GRIDS:
        path = cache / f'hk-cedd-{kind}.geojson'
        indices[kind] = dict(url=INDEX.format(kind=kind.upper()), sha256=file_hash(path))
        index = read(path)
        if index.get('type') != 'FeatureCollection' or index.get('crs'):
            raise ValueError('激光雷达瓦片索引应为经纬度要素集合')
        tiles = {}
        for feature in index['features']:
            if not window.intersects(shape(feature['geometry'])):
                continue
            props = feature['properties']
            name = props['Filename']
            if (not re.fullmatch(r'[A-Z\d]+\(e\d+n\d+,e\d+n\d+\)\.zip', name)
                    or name in tiles or props['URL'] != TILES.format(kind=kind, name=name)):
                raise ValueError(f'无效的激光雷达瓦片索引 {slug}')
            tiles[name] = props['URL']
        archives[kind] = tiles
    if not archives['dsm'] or archives['dsm'].keys() != archives['dtm'].keys():
        raise ValueError(f'激光雷达地表与地面索引不一致 {slug}')
    return indices, archives


def fetch_indices(cache):
    cache.mkdir(parents=True, exist_ok=True)
    for kind in GRIDS:
        path = cache / f'hk-cedd-{kind}.geojson'
        if not path.exists():
            url = INDEX.format(kind=kind.upper())
            request = Request(url, headers={'User-Agent': 'mw-game-district-elevation/1.0'})
            with urlopen(request, timeout=60) as response:
                raw = response.read(MAX_BYTES + 1)
            if len(raw) > MAX_BYTES:
                raise ValueError('激光雷达索引超出大小预期')
            path.write_bytes(raw)


def manifest(cache, slug, center):
    indices, tiles = selection(cache, slug, center)
    grid_rows = {}
    for kind, archives in tiles.items():
        grid_rows[kind] = {}
        for name, url in archives.items():
            path = cache / kind / name
            if not 0 < path.stat().st_size <= MAX_BYTES:
                raise ValueError(f'激光雷达压缩包大小无效 {name}')
            grid_rows[kind][name] = dict(url=url, sha256=file_hash(path))
    return dict(schema=1, center=list(center), indices=indices, grids=grid_rows)


def lock(cache, slug, center):
    path = cache / f'{slug}-cedd.json'
    expected = manifest(cache, slug, center)
    if not path.exists():
        save(path, dict(expected, retrieved_utc=datetime.now(timezone.utc).isoformat()))
    else:
        row = read(path)
        row.pop('retrieved_utc')
        if row != expected:
            raise ValueError(f'激光雷达快照与已锁定数据不符 {slug}')
    return path


def open_tile(stack, archive, name):
    from rasterio.io import MemoryFile

    member = name.removesuffix('.zip') + '.tif'
    with ZipFile(archive) as bundle:
        if bundle.namelist() != [member] or bundle.getinfo(member).file_size > MAX_BYTES:
            raise ValueError(f'激光雷达瓦片压缩包内容与预期不符 {name}')
        memory = stack.enter_context(MemoryFile(bundle.read(member)))
    source = stack.enter_context(memory.open())
    if (source.crs is None or source.crs.to_epsg() != 2326 or source.res != (.5, .5)
            or source.shape != (1200, 1500) or source.count != 1 or source.nodata != -9999
            or source.transform.b or source.transform.d or source.transform.e != -.5
            or source.transform.c % .5 or source.transform.f % .5):
        raise ValueError(f'激光雷达产品投影、分辨率或无数据值不符 {name}')
    return source


def read_height_grid(cache, center, locked):
    from rasterio.merge import merge
    from rasterio.warp import transform_bounds

    crs = 'EPSG:2326'
    limits = transform_bounds('EPSG:4326', crs, *bounds(center))
    with ExitStack() as stack:
        layers = {}
        for kind in GRIDS:
            layers[kind] = {name: open_tile(stack, cache / kind / name, name)
                            for name in sorted(locked['grids'][kind])}
        if any(tile.transform != layers['dtm'][name].transform for name, tile in layers['dsm'].items()):
            raise ValueError('激光雷达地表和地面的同名瓦片未对齐')
        aligned = [merge(list(layers[kind].values()), bounds=limits, res=.5,
                         target_aligned_pixels=True, masked=True) for kind in GRIDS]
    (surface, transform), (terrain, ref_transform) = aligned
    if transform != ref_transform or surface.shape != terrain.shape:
        raise ValueError('激光雷达地表和地面栅格未对齐')
    return surface[0] - terrain[0], crs, transform


def review_lidar(cache, slug, center, buildings, report):
    from rasterio.warp import transform_geom
    from shapely.geometry import mapping
    from .roof_core import review_core

    path = cache / f'{slug}-cedd.json'
    raw = read(path)
    if dict(raw, retrieved_utc=None) != dict(manifest(cache, slug, center), retrieved_utc=None):
        raise ValueError(f'激光雷达快照与已锁定数据不符 {slug}')
    values, crs, affine = read_height_grid(cache, center, raw)

    def project(geometry):
        return shape(transform_geom('EPSG:4326', crs, mapping(geographic(geometry, center))))

    digest = file_hash(path)
    added, audit = review_core(buildings, report, project, values, affine, f'hk_cedd_2020@{digest}')
    audit.update(snapshot_sha256=digest, retrieved_utc=raw['retrieved_utc'])
    return added, audit
