"""仅显式联网时获取选区快照。离线制作对每个文件重新核对摘要。"""
from concurrent.futures import ThreadPoolExecutor, as_completed
from hashlib import sha256
import math
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.request import Request, urlopen

import mercantile

from ..build.progress import counted
from .extent import CONTEXT_HALO, LEGACY, RELIEF_HALO, field, validate

VECTOR = 'https://tiles.openfreemap.org/planet/20261227_080001_pt/{z}/{x}/{y}.pbf'
RELIEF = 'https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png'
HALF_WORLD = mercantile.xy_bounds(0, 0, 0).right


def coverage(center, extent):
    """局部投影不允许包含两个重复经度，极区还需预留取图外缘。"""
    width, depth = field(extent)
    lat, lon = center
    if not (-80 <= lat <= 80 and -179 <= lon <= 179):
        raise ValueError('选区中心超出支持范围')
    scale = math.cos(math.radians(lat))
    y = mercantile.xy(lon, lat)[1]
    # 保留最粗一级完整图块，避免跨日期变更线后重复取得同一块。
    if (width + 2*CONTEXT_HALO > 2*HALF_WORLD*scale*(1-1/8192)
            or depth + 2*CONTEXT_HALO > 2*(HALF_WORLD-abs(y))*scale):
        raise ValueError('选区和取样外缘超出地图投影范围，请缩小选区')


def projected_tiles(center, width, depth, zoom):
    """用生成时相同的投影和比例取瓦片，东西跨越日期变更线时连续取样。"""
    lat, lon = center
    x, y = mercantile.xy(lon, lat)
    scale = math.cos(math.radians(lat))
    side = 1 << zoom
    span = 2 * HALF_WORLD / side
    x, y = x + HALF_WORLD, HALF_WORLD - y
    dx, dy = width / (2 * scale), depth / (2 * scale)
    left, right = x - dx, x + dx
    top, bottom = y - dy, y + dy
    if top < 0 or bottom > 2 * HALF_WORLD:
        raise ValueError('选区和取样外缘须位于地图投影范围内')
    for col in range(math.floor(left / span), math.ceil(right / span)):
        for row in range(math.floor(top / span), math.ceil(bottom / span)):
            yield mercantile.Tile(col % side, row, zoom)


def tiles(center, extent=None):
    dimensions = LEGACY if extent is None else field(extent)
    coverage(center, dimensions)
    lat, lon = center
    dy = 305 / 111320
    dx = dy / math.cos(math.radians(lat))
    for template, zoom in ((VECTOR, 14), (RELIEF, 13)):
        if dimensions == LEGACY:
            area = mercantile.tiles(lon - dx, lat - dy, lon + dx, lat + dy, zoom)
        else:
            pad = CONTEXT_HALO if zoom == 14 else RELIEF_HALO
            area = projected_tiles(center, dimensions[0] + 2 * pad, dimensions[1] + 2 * pad, zoom)
        for t in area:
            yield t, template.format(z=t.z, x=t.x, y=t.y)


def filename(t, url):
    return f'{t.z}-{t.x}-{t.y}{Path(url).suffix}'


def fetch(root, center, extent=None, *, stage=(5, 10)):
    if extent is not None:
        extent = validate(extent)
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
            with TemporaryDirectory(dir=root, prefix='.tile-') as stage:
                temporary = Path(stage) / path.name
                temporary.write_bytes(raw)
                temporary.replace(path)
        raw = path.read_bytes()
        return dict(file=path.name, url=url, size=len(raw), sha256=sha256(raw).hexdigest())

    with ThreadPoolExecutor(max_workers=3) as pool:
        requested = list(tiles(center, extent))
        # 按完成次序显示进度，按固定的图块顺序落盘。
        pending = {pool.submit(get, req): i for i, req in enumerate(requested)}
        files = [None]*len(requested)
        for future in counted(as_completed(pending), len(requested), '获取选区图块', *stage):
            files[pending[future]] = future.result()
    result = dict(center=list(center), files=files)
    if extent is not None:
        result['extent_m'] = list(extent)
    return result


def verify(root, center, manifest):
    extent = validate(manifest['extent_m']) if 'extent_m' in manifest else None
    expected = tiles(center, extent)
    if manifest['center'] != list(center):
        raise ValueError('中心或快照数量不一致')
    for (tile, url), row in zip(expected, manifest['files'], strict=True):
        name = filename(tile, url)
        raw = (root / name).read_bytes()
        if row != dict(file=name, url=url, size=len(raw), sha256=sha256(raw).hexdigest()):
            raise ValueError(f'快照校验未通过 {name}')
        yield tile, raw
