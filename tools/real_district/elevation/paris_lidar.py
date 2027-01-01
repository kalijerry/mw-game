"""读取巴黎半米相对高度栅格并保留可重放的小窗。"""
from datetime import datetime, timezone
from math import ceil, floor
from tempfile import TemporaryDirectory
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import Request, urlopen

from ..production.storage import file_hash, read
from .geometry import bounds, geographic
from .survey import save


ENDPOINT = 'https://data.geopf.fr/wms-r'
LAYER = 'IGNF_LIDAR-HD_MNH_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93'
CRS = 'EPSG:2154'
MAX_BYTES = 15_000_000


def window(center):
    from rasterio.warp import transform_bounds

    west, south, east, north = transform_bounds('EPSG:4326', CRS, *bounds(center))
    delta = .25
    scale = .5
    return (floor((west - delta) / scale) * scale + delta,
            floor((south - delta) / scale) * scale + delta,
            ceil((east - delta) / scale) * scale + delta,
            ceil((north - delta) / scale) * scale + delta)


def query(center):
    west, south, east, north = window(center)
    params = dict(SERVICE='WMS', VERSION='1.3.0', REQUEST='GetMap', LAYERS=LAYER,
                  FORMAT='image/geotiff', STYLES='', CRS=CRS, BBOX=f'{west},{south},{east},{north}',
                  WIDTH=int((east - west) * 2), HEIGHT=int((north - south) * 2))
    return f'{ENDPOINT}?{urlencode(params)}'


def grid(path, center):
    import rasterio
    from rasterio.crs import CRS as RasterCRS

    expected = RasterCRS.from_epsg(2154).to_dict()
    with rasterio.open(path) as source:
        # 发布服务的 GeoTIFF 有相同的法定平面参数，某些响应仅在投影名称中写 EPSG 码。
        parameters = ('proj', 'lat_0', 'lon_0', 'lat_1', 'lat_2', 'x_0', 'y_0', 'units')
        actual = source.crs.to_dict() if source.crs else {}
        if (any(actual.get(key) != expected[key] for key in parameters)
                or source.res != (.5, .5) or tuple(source.bounds) != window(center)
                or source.count != 1 or source.nodata != -9999 or source.dtypes != ('float32',)
                or source.scales != (1,) or source.offsets != (0,)):
            raise ValueError(f'楼高栅格的投影、分辨率或小窗不一致 {path}')
        return source.read(1, masked=True), source.transform


def fetch(cache, slug, center):
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / f'{slug}-mnh.tif'
    lock = cache / f'{slug}-mnh.json'
    if lock.exists():
        check(cache, slug, center)
        return
    url = query(center)
    request = Request(url, headers={'User-Agent': 'mw-game-district-elevation/1.0'})
    with TemporaryDirectory(dir=cache) as directory:
        partial = Path(directory) / path.name
        with urlopen(request, timeout=45) as response:
            raw = response.read(MAX_BYTES + 1)
        if not 0 < len(raw) <= MAX_BYTES:
            raise ValueError('屋面栅格响应大小超出预期')
        partial.write_bytes(raw)
        grid(partial, center)
        partial.replace(path)
    save(lock, dict(schema=1, center=list(center), url=url, sha256=file_hash(path),
                    retrieved_utc=datetime.now(timezone.utc).isoformat()))


def check(cache, slug, center):
    path = cache / f'{slug}-mnh.tif'
    lock = cache / f'{slug}-mnh.json'
    raw = read(lock)
    if (raw.get('schema') != 1 or raw.get('center') != list(center)
            or raw.get('url') != query(center) or raw.get('sha256') != file_hash(path)):
        raise ValueError('屋面栅格快照与街区或摘要不符')
    return path, raw, file_hash(lock)


def review_lidar(cache, slug, center, buildings, report):
    from rasterio.warp import transform_geom
    from shapely.geometry import mapping, shape
    from .roof_core import review_core

    path, raw, digest = check(cache, slug, center)
    values, affine = grid(path, center)

    def project(geometry):
        return shape(transform_geom('EPSG:4326', CRS, mapping(geographic(geometry, center))))

    added, audit = review_core(buildings, report, project, values, affine, f'fr_ign_lidar_hd@{digest}')
    audit.update(snapshot_sha256=digest, retrieved_utc=raw['retrieved_utc'])
    return added, audit
