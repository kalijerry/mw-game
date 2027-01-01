"""从明确航测日期的英国环境署归档读取相互对齐的地表和地面。"""
from collections import defaultdict
from contextlib import ExitStack
from pathlib import Path
import re
from zipfile import ZipFile

import numpy as np
import rasterio
from rasterio.io import MemoryFile
from rasterio.merge import merge
from rasterio.warp import transform_bounds
from rasterio.windows import from_bounds

from ..production.storage import file_hash, read
from .geometry import bounds
from .survey import save


ENDPOINT = 'https://environment.data.gov.uk/tiles/collections/survey'
CRS = 'EPSG:27700'
IDENTITY_URLS = {
    'gb_towerbridge': {24838681: 'https://api.openstreetmap.org/api/0.6/way/24838681/full.json'},
}
PRODUCTS = {2012: ('lidar_tiles', '.5', '0.5'), 2020: ('national_lidar_programme', '1', '1')}
SITES = {'gb': ('TQ2580', 'TQ3080'), 'gb_towerbridge': ('TQ3075', 'TQ3080')}
TIFF_2012 = re.compile(r'DSM_D\d{7}_(20\d{6}_20\d{6})\.tif')


def filename(year, tile, kind):
    return f'{year}-{tile}-{kind}.zip'


def url(year, tile, kind):
    product, _, resolution = PRODUCTS[year]
    return f'{ENDPOINT}/{product}_{kind}/{year}/{resolution}/{tile}'


def lock(cache, slug):
    rows = {}
    for year in PRODUCTS:
        for tile in SITES[slug]:
            paths = [cache / filename(year, tile, kind) for kind in ('dsm', 'dtm')]
            if not any(path.is_file() for path in paths):
                continue
            for kind, path in zip(('dsm', 'dtm'), paths):
                if not 0 < path.stat().st_size <= 650_000_000:
                    raise ValueError(f'瓦片归档大小超出预期 {path.name}')
                with ZipFile(path) as zipped:
                    if len(zipped.namelist()) != len(set(zipped.namelist())) or not zipped.namelist():
                        raise ValueError(f'瓦片归档为空或有重复成员 {path.name}')
                rows[path.name] = dict(url=url(year, tile, kind), sha256=file_hash(path))
    if {int(name.split('-')[0]) for name in rows} != PRODUCTS.keys():
        raise ValueError(f'来源至少需要两次独立飞行的成对瓦片 {slug}')
    identities = {f'way-{way_id}.json': dict(url=uri, sha256=file_hash(cache / f'way-{way_id}.json'))
                  for way_id, uri in IDENTITY_URLS.get(slug, {}).items()}
    return dict(schema=1, site=slug, files=rows, identities=identities)


def snapshot(cache, slug):
    path = cache / f'{slug}-ea.json'
    manifest = read(path)
    if manifest != lock(cache, slug):
        raise ValueError(f'英国环境署瓦片归档与摘要不符 {slug}')
    return manifest, file_hash(path)


def register(cache, slug):
    save(cache / f'{slug}-ea.json', lock(cache, slug))


def raster_members(surface, terrain, year, tile):
    ground = set(terrain.namelist())
    for name in sorted(surface.namelist()):
        if year == 2012:
            match = TIFF_2012.fullmatch(name)
            if not match or not match[1].endswith(('20120105', '20120219', '20120416')):
                continue
            start, end = match[1].split('_')
            candidate = 'DTM_F' + name.removeprefix('DSM_D')
        else:
            start = end = '20201212'
            if name != f'DSM_{tile}_P_12151_{start}_{end}.tif':
                continue
            candidate = name.replace('DSM_', 'DTM_', 1)
        if candidate in ground:
            yield f'{start}_{end}', name, candidate


def read_pair(surface, terrain, window, resolution):
    with surface.open() as dsm, terrain.open() as dtm:
        if (dsm.crs is None or dsm.crs.to_epsg() != 27700 or dsm.crs != dtm.crs
                or dsm.transform != dtm.transform or dsm.shape != dtm.shape
                or dsm.res != (resolution, resolution) or dsm.count != 1 or dtm.count != 1
                or any(d.scales != (1,) or d.offsets != (0,) for d in (dsm, dtm))):
            raise ValueError('屋面和地面栅格的网格或标高基准不一致')
        west, south, east, north = dsm.bounds
        a, b, c, d = window
        clipped = max(west, a), max(south, b), min(east, c), min(north, d)
        if clipped[0] >= clipped[2] or clipped[1] >= clipped[3]:
            return None
        crop = from_bounds(*clipped, transform=dsm.transform).round_offsets().round_lengths()
        top = dsm.read(1, window=crop, masked=True).astype('float32')
        base = dtm.read(1, window=crop, masked=True).astype('float32')
        return np.ma.masked_invalid(top - base), dsm.window_transform(crop)


def tile_grids(cache, slug, manifest, center):
    window = transform_bounds('EPSG:4326', CRS, *bounds(center))
    for year, (_, resolution, _) in PRODUCTS.items():
        for tile in SITES[slug]:
            dsm, dtm = (filename(year, tile, kind) for kind in ('dsm', 'dtm'))
            if dsm not in manifest['files']:
                continue
            with ZipFile(cache / dsm) as surface, ZipFile(cache / dtm) as terrain:
                for date, top, base in raster_members(surface, terrain, year, tile):
                    if any(archive.getinfo(member).file_size > 140_000_000
                           for archive, member in ((surface, top), (terrain, base))):
                        raise ValueError(f'瓦片成员大小超出预期 {top}')
                    with MemoryFile(surface.read(top)) as d, MemoryFile(terrain.read(base)) as t:
                        result = read_pair(d, t, window, float(resolution))
                    if result is not None:
                        yield date, (f'{dsm}/{top}', f'{dtm}/{base}'), result


def mosaics(cache, slug, manifest, center):
    window = transform_bounds('EPSG:4326', CRS, *bounds(center))
    groups = defaultdict(list)
    for date, members, grid in tile_grids(cache, slug, manifest, center):
        groups[date].append((members, grid))
    for date, rows in sorted(groups.items()):
        with ExitStack() as stack:
            files = []
            for _, (values, affine) in rows:
                mem = stack.enter_context(MemoryFile())
                with mem.open(driver='GTiff', dtype='float32', nodata=-9999, count=1,
                              height=values.shape[0], width=values.shape[1], transform=affine, crs=CRS) as out:
                    out.write(values.filled(-9999), 1)
                files.append(mem.name)
            values, affine = merge(files, bounds=window, masked=True, target_aligned_pixels=True)
        yield date, [members for members, _ in rows], values[0], affine


if __name__ == '__main__':
    from argparse import ArgumentParser

    parser = ArgumentParser(description=__doc__)
    parser.add_argument('cache', type=Path)
    parser.add_argument('sites', nargs='+', choices=sorted(SITES))
    args = parser.parse_args()
    for slug in args.sites:
        register(args.cache, slug)
