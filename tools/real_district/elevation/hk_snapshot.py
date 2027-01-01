"""显式获取香港两处街区公开三维建筑模型的所查瓦片。"""
import json
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from math import cos, radians, sin
from pathlib import Path
from urllib.parse import quote, urlencode, urljoin
from urllib.request import urlopen

import numpy as np
from rasterio.warp import transform

from ..production.catalog import load
from ..production.storage import file_hash, write
from .hk_model import verify_cache

BASE = 'https://data.map.gov.hk/api/3d-data/3dsd/WGS84/building/'
LIMIT = 40_000_000


def fetch_file(cache, key, url):
    if not url.startswith(BASE):
        raise ValueError('三维模型瓦片地址超出资料服务路径')
    path = cache / sha256(url.encode()).hexdigest()
    if not path.exists():
        with urlopen(f'{url}?{urlencode(dict(key=key))}', timeout=30) as response:
            payload = response.read(LIMIT + 1)
        if not 0 < len(payload) <= LIMIT:
            raise ValueError('三维模型瓦片大小超出预期')
        with path.open('xb') as stream:
            stream.write(payload)
    return path.read_bytes()


def intersects(tile, matrix, centers):
    box = np.asarray(tile['boundingVolume']['box'])
    center = (matrix @ np.append(box[:3], 1))[:3]
    vector = matrix[:3, :3] @ box[3:].reshape(3, 3).T
    return any(np.linalg.norm((center - ground) @ axes)
               <= np.linalg.norm(vector.T @ axes, axis=1).sum() + 440 for ground, axes in centers)


def footprints():
    for slug in ('hk', 'hk_saiyeungchoi'):
        lat, lon = load(slug)['center']
        a, b = radians(lon), radians(lat)
        ground = np.asarray(transform('EPSG:4979', 'EPSG:4978', [lon], [lat], [0])).ravel()
        axes = np.array([[-sin(a), cos(a), 0], [-sin(b)*cos(a), -sin(b)*sin(a), cos(b)]]).T
        yield ground, axes


def leaves(cache, key, pool):
    root = BASE + 'tileset.json'
    first = json.loads(fetch_file(cache, key, root))
    pending = [(first['root'], np.eye(4), root)]
    centers = list(footprints())
    while pending:
        following, links = [], []
        for tile, matrix, url in pending:
            if 'transform' in tile:
                matrix = matrix @ np.reshape(tile['transform'], (4, 4), order='F')
            if not intersects(tile, matrix, centers):
                continue
            children = tile.get('children', [])
            following.extend((child, matrix, url) for child in children)
            if 'content' not in tile:
                continue
            uri = tile['content']['uri']
            path = urljoin(url, quote(uri, safe='/+._-'))
            if path.endswith('.json'):
                links.append((path, matrix))
            elif not children and path.endswith('.b3dm'):
                yield path, matrix.tolist()
        sources = pool.map(lambda path: fetch_file(cache, key, path), (url for url, _ in links))
        following.extend((json.loads(body)['root'], matrix, url)
                         for body, (url, matrix) in zip(sources, links))
        pending = following


def fetch(cache, key):
    cache.mkdir(parents=True, exist_ok=True)
    if (cache / 'snapshot.json').exists():
        verify_cache(cache)
        return
    with ThreadPoolExecutor(max_workers=8) as pool:
        selected = list(leaves(cache, key, pool))
        urls = sorted({url for url, _ in selected})
        list(pool.map(lambda url: fetch_file(cache, key, url), urls))
    index = cache / 'leaves.json'
    write(index, selected)
    filenames = ['leaves.json', *(sha256(url.encode()).hexdigest() for url in urls)]
    write(cache / 'snapshot.json', {key: file_hash(cache / key) for key in sorted(filenames)})
    verify_cache(cache)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('cache', type=Path)
    parser.add_argument('--key', required=True)
    args = parser.parse_args()
    fetch(args.cache, args.key)
