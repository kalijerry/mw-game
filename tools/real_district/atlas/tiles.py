"""读取固定版次的矢量缓存，按当前视口有限补图。"""
from concurrent.futures import ThreadPoolExecutor
from functools import lru_cache
from gzip import GzipFile
from http.client import HTTPException
from io import BytesIO
from pathlib import Path
from tempfile import NamedTemporaryFile
from urllib.request import Request, urlopen
import zlib

import mapbox_vector_tile

from ..regions.acquire import VECTOR

WORLD = (0, 0, 0)
MAX_BYTES = 16_000_000
MAX_EXPANDED_BYTES = 4 * MAX_BYTES
REQUESTS = ThreadPoolExecutor(max_workers=3, thread_name_prefix='district-atlas')
LAYERS = {
    'water', 'waterway', 'water_name', 'building', 'boundary', 'landcover', 'landuse',
    'park', 'transportation', 'transportation_name', 'place', 'poi',
}
DATA_ERRORS = (EOFError, OSError, ValueError, zlib.error)
FETCH_ERRORS = DATA_ERRORS + (HTTPException,)


def key(zoom, x, y):
    return zoom, x % (1 << zoom), y


def path_for(cache, tile):
    return cache / ('{}-{}-{}.pbf'.format(*tile))


def decode(raw):
    if raw.startswith(b'\x1f\x8b'):
        with GzipFile(fileobj=BytesIO(raw)) as stream:
            raw = stream.read(MAX_EXPANDED_BYTES + 1)
    if len(raw) > MAX_EXPANDED_BYTES:
        raise ValueError('矢量图块超过解码上限')
    try:
        layers = mapbox_vector_tile.decode(raw, default_options={'y_coord_down': True})
    except Exception as error:
        # 解码器可能因二进制格式、图元索引或无效几何抛出不同异常。
        raise ValueError('矢量图块解码失败') from error
    if not layers or any(layer['extent'] <= 0 for layer in layers.values()):
        raise ValueError('无有效矢量图层')
    return {name: layer for name, layer in layers.items() if name in LAYERS}


@lru_cache(maxsize=32)
def read(path: Path, version: int, size: int):
    if not 0 < size <= MAX_BYTES:
        return None
    try:
        return decode(path.read_bytes())
    except DATA_ERRORS:
        return None


def load(cache, tile):
    path = path_for(cache, tile)
    try:
        stat = path.stat()
    except OSError:
        return None
    return read(path, stat.st_mtime_ns, stat.st_size)


def fetch(cache, tile):
    cached = load(cache, tile)
    if cached is not None:
        return cached
    temp_path = None
    try:
        z, x, y = tile
        url = VECTOR.format(z=z, x=x, y=y)
        request = Request(url, headers={'User-Agent': 'mw-game-district/1.0 (atlas)'})
        with urlopen(request, timeout=3) as response:
            raw = response.read(MAX_BYTES + 1)
        if not 0 < len(raw) <= MAX_BYTES:
            return None
        layers = decode(raw)
        cache.mkdir(parents=True, exist_ok=True)
        with NamedTemporaryFile(dir=cache, prefix='atlas-', suffix='.tmp', delete=False) as output:
            temp_path = Path(output.name)
            output.write(raw)
        temp_path.replace(path_for(cache, tile))
        return layers
    except FETCH_ERRORS:
        return None
    finally:
        if temp_path is not None:
            try:
                temp_path.unlink(missing_ok=True)
            except OSError:
                pass


def supplement(cache, needed):
    futures = {tile: REQUESTS.submit(fetch, cache, tile) for tile in needed}
    return {tile: future.result() for tile, future in futures.items()}
