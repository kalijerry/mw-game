"""校验楼高栅格的小窗、分辨率、投影和原始数据摘要。"""
from contextlib import ExitStack
from datetime import datetime, timezone
from hashlib import file_digest
from math import ceil, floor
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.request import Request, urlopen

import rasterio
from rasterio.warp import transform_bounds
from rasterio.windows import Window, from_bounds

from ..production.storage import file_hash, read, write
from .geometry import bounds


CN_TILES = {'cn': ('CNBH10m_X115Y23.tif', 'd3ba09a2c9322eb0de528bccb8806daa', 32650),
            'cn_nantou': ('CNBH10m_X113Y23.tif', '92d04d45acc9f7b097a71c4fc8e96687', 32649)}
CN_FILES = 'https://zenodo.org/api/records/7923866/files'
GB_FILES = 'https://catalogue.ceh.ac.uk/datastore/eidchub/34443359-64c0-4909-9f27-bb5d47f1153f'
GB_GRIDS = ('dsm', 'dtm')


def cn_grid(cache, slug):
    filename, expected, epsg = CN_TILES[slug]
    path = cache / filename
    with path.open('rb') as stream:
        digest = file_digest(stream, 'md5').hexdigest()
    if digest != expected:
        raise ValueError(f'源栅格与开放数据目录摘要不符 {filename}')
    return path, epsg


def window_for(dataset, center, epsg, resolution):
    if dataset.crs is None or dataset.crs.to_epsg() != epsg or dataset.res != (resolution, resolution):
        raise ValueError('楼高栅格的投影或分辨率不一致')
    west, south, east, north = transform_bounds('EPSG:4326', dataset.crs, *bounds(center))
    sub = from_bounds(west, south, east, north, transform=dataset.transform)
    x, y = floor(sub.col_off), floor(sub.row_off)
    w, h = ceil(sub.col_off + sub.width) - x, ceil(sub.row_off + sub.height) - y
    if (x < 0 or y < 0 or x+w > dataset.width or y+h > dataset.height
            or w * h > 1_000_000):
        raise ValueError('楼高栅格未完整覆盖街区查询窗')
    return Window(x, y, w, h)


def fetch_cn(cache, slug):
    filename, expected, _ = CN_TILES[slug]
    target = cache / filename
    if not target.exists():
        url = f'{CN_FILES}/{filename}/content?download=1'
        request = Request(url, headers={'User-Agent': 'mw-game-district-elevation/1.0'})
        with TemporaryDirectory(dir=cache) as work:
            downloaded = Path(work) / filename
            total = 0
            with downloaded.open('w+b') as temporary, urlopen(request, timeout=90) as remote:
                while block := remote.read(1024 * 1024):
                    total += len(block)
                    if total > 200_000_000:
                        raise ValueError('源栅格大小超出预期')
                    temporary.write(block)
                temporary.seek(0)
                if file_digest(temporary, 'md5').hexdigest() != expected:
                    raise ValueError(f'源栅格摘要不符 {filename}')
            downloaded.rename(target)
    cn_grid(cache, slug)


def fetch_gb(cache, slug, center):
    cache = cache / slug
    cache.mkdir(parents=True, exist_ok=True)
    lock = cache / 'snapshot.json'
    if lock.exists():
        gb_paths(cache, center)
        return
    rows = {}
    for name in GB_GRIDS:
        url = f'{GB_FILES}/merged_engwal_{name}.tif'
        target = cache / (name + '.tif')
        with rasterio.Env(GDAL_DISABLE_READDIR_ON_OPEN='EMPTY_DIR'), rasterio.open(url) as source:
            window = window_for(source, center, 27700, 1)
            crop = source.read(1, window=window)
            profile = dict(driver='GTiff', dtype=source.dtypes[0], nodata=source.nodata,
                           crs=source.crs, transform=source.window_transform(window),
                           width=crop.shape[1], height=crop.shape[0], count=1)
        with rasterio.open(target, 'w', **profile) as output:
            output.write(crop, 1)
        rows[name] = dict(url=url, sha256=file_hash(target))
    write(lock, dict(schema=1, center=center, retrieved_utc=datetime.now(timezone.utc).isoformat(),
                     grids=rows))


def gb_paths(cache, center):
    lock = read(cache / 'snapshot.json')
    if lock.get('schema') != 1 or lock.get('center') != list(center):
        raise ValueError('栅格快照与街区中心不符')
    paths = []
    for name in GB_GRIDS:
        path = cache / (name + '.tif')
        row = lock['grids'][name]
        if row != dict(url=f'{GB_FILES}/merged_engwal_{name}.tif', sha256=file_hash(path)):
            raise ValueError(f'栅格快照摘要不符 {path}')
        paths.append(path)
    return paths


def height_grid(cache, slug, center):
    if slug in CN_TILES:
        path, epsg = cn_grid(cache, slug)
        with rasterio.open(path) as source:
            window = window_for(source, center, epsg, 10)
            grid = source.read(1, window=window, masked=True)
            return grid, source.crs, source.window_transform(window), f'cn_remote_2020@{file_hash(path)}'
    paths = gb_paths(cache / slug, center)
    lock_sha = file_hash(cache / slug / 'snapshot.json')
    with ExitStack() as stack:
        dsm, dtm = [stack.enter_context(rasterio.open(p)) for p in paths]
        if dsm.crs != dtm.crs or dsm.transform != dtm.transform or dsm.shape != dtm.shape:
            raise ValueError('地表与地面栅格没有对齐')
        window = window_for(dsm, center, 27700, 1)
        surface = dsm.read(1, window=window, masked=True).astype('float64')
        terrain = dtm.read(1, window=window, masked=True).astype('float64')
        return (surface - terrain) / 1000, dsm.crs, dsm.window_transform(window), f'gb_lidar_1m@{lock_sha}'
