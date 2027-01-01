"""仅显式联网时获取小窗快照。离线制作对每个文件重新核对摘要。"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import math
from pathlib import Path
from urllib.request import Request, urlopen

import mercantile

VECTOR = 'https://tiles.openfreemap.org/planet/20261227_080001_pt/{z}/{x}/{y}.pbf'
RELIEF = 'https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png'


def tiles(center):
    lat, lon = center
    dy = 305 / 111320
    dx = dy / math.cos(math.radians(lat))
    for template, zoom in ((VECTOR, 14), (RELIEF, 13)):
        for t in mercantile.tiles(lon - dx, lat - dy, lon + dx, lat + dy, zoom):
            yield t, template.format(z=t.z, x=t.x, y=t.y)


def filename(t, url):
    return f'{t.z}-{t.x}-{t.y}{Path(url).suffix}'


def fetch(root, center):
    root.mkdir(parents=True, exist_ok=True)

    def get(item):
        tile, url = item
        path = root / filename(tile, url)
        if not path.exists():
            req = Request(url, headers={'User-Agent': 'mw-game-district/1.0 (offline prototype)'})
            with urlopen(req, timeout=40) as response:
                raw = response.read(16_000_001)
            if not 0 < len(raw) <= 16_000_000:
                raise ValueError(url)
            with path.open('xb') as output:
                output.write(raw)
        raw = path.read_bytes()
        return dict(file=path.name, url=url, size=len(raw), sha256=sha256(raw).hexdigest())

    with ThreadPoolExecutor(max_workers=3) as pool:
        files = list(pool.map(get, tiles(center)))
    return dict(center=list(center), files=files)


def verify(root, center, manifest):
    if manifest['center'] != list(center) or len(manifest['files']) != len(list(tiles(center))):
        raise ValueError('中心或快照数量不一致')
    for (tile, url), row in zip(tiles(center), manifest['files']):
        name = filename(tile, url)
        raw = (root / name).read_bytes()
        if row != dict(file=name, url=url, size=len(raw), sha256=sha256(raw).hexdigest()):
            raise ValueError(f'快照校验未通过 {name}')
        yield tile, raw
