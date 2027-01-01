"""显式获取台北市 2025 白模的所查叶节点。"""
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from gzip import GzipFile
from io import BytesIO
from json import loads
from math import hypot
from pathlib import Path
from urllib.request import Request, urlopen

from ..production.catalog import load
from ..production.storage import file_hash, read, write

URL = ('https://historygis.udd.gov.taipei/arcgis/rest/services/Hosted/'
       'LOD1_2025/SceneServer/layers/0')
LIMIT = 12_000_000


def get(cache, name):
    path = cache / name
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        request = Request(f'{URL}/{name}', headers={'User-Agent': 'district-height-review/1.0'})
        with urlopen(request, timeout=30) as response:
            raw = response.read(LIMIT + 1)
        if raw.startswith(b'\x1f\x8b'):
            with GzipFile(fileobj=BytesIO(raw)) as decompressed:
                raw = decompressed.read(LIMIT + 1)
        if not 0 < len(raw) <= LIMIT:
            raise ValueError(f'白模数据大小超出预期 {name}')
        with path.open('xb') as stream:
            stream.write(raw)
    return path.read_bytes()


def leaves(cache, centers, pool):
    queue, pages = [0], {}
    while queue:
        needed = sorted({index // 64 for index in queue} - pages.keys())
        responses = pool.map(lambda page: loads(get(cache, f'nodepages/{page}')), needed)
        pages.update((i, doc['nodes']) for i, doc in zip(needed, responses))
        following = []
        for index in queue:
            node = pages[index // 64][index % 64]
            if node['index'] != index:
                raise ValueError('白模节点页索引不符')
            x, y, _ = node['obb']['center']
            radius = hypot(*node['obb']['halfSize']) + 440
            if not any(hypot((lon - x) * 100000, (lat - y) * 110900) < radius
                       for lat, lon in centers):
                continue
            if node.get('children'):
                following.extend(node['children'])
            else:
                yield node
        queue = following


def fetch(cache):
    from .taipei import verify_cache

    if (cache / 'snapshot.json').exists():
        verify_cache(cache)
        return
    cache.mkdir(parents=True, exist_ok=True)
    centers = [load(slug)['center'] for slug in ('tw', 'tw_dihua')]
    with ThreadPoolExecutor(max_workers=8) as pool:
        selected = list(leaves(cache, centers, pool))
        index = cache / 'leaves.json'
        if not index.exists():
            write(index, selected)
        elif read(index) != selected:
            raise ValueError('缓存白模叶节点范围已改变')
        files = ['leaves.json']
        for node in selected:
            directory = f"nodes/{node['mesh']['geometry']['resource']}"
            files.append(f'{directory}/geometries/1')
            files.extend(f'{directory}/attributes/f_{field}/0' for field in (0, 3, 4, 5))
        list(pool.map(lambda path: get(cache, path), files))
    write(cache / 'snapshot.json', {key: file_hash(cache / key) for key in sorted(files)})
    verify_cache(cache)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('cache', type=Path)
    fetch(parser.parse_args().cache)
