"""街区工坊的只读底图、球面墨卡托换算和受控补图。"""
from dataclasses import dataclass
from pathlib import Path

from PIL import Image

from . import tiles
from .labels import draw_labels, labels_for
from .paint import MISSING, draw_tile
from .projection import TILE_SIZE, meters_per_pixel, project, unproject

ATTRIBUTION = 'OpenFreeMap · © OpenMapTiles · © OpenStreetMap contributors (ODbL)'
__all__ = ['ATTRIBUTION', 'meters_per_pixel', 'project', 'render', 'unproject']


@dataclass(frozen=True)
class Cell:
    x: int
    y: int
    bounds: tuple[int, int, int, int]


def source_level(zoom):
    if zoom <= 2:
        return 0
    if zoom <= 9:
        return zoom - 1
    return min(14, zoom)


def view_cells(origin, size, level, span):
    left, top = origin
    width, height = size
    x_end = (left + width - 1) // span + 1
    y_end = min(1 << level, (top + height - 1) // span + 1)
    for y in range(max(0, top // span), y_end):
        for x in range(left // span, x_end):
            dx, dy = x * span - left, y * span - top
            yield Cell(x, y, (max(0, dx), max(0, dy), min(width, dx + span), min(height, dy + span)))


def span_at(zoom, level):
    return TILE_SIZE * (1 << zoom) // (1 << level)


def fill_cache(cache, cells, level, origin, size, online):
    keys = dict.fromkeys(tiles.key(level, cell.x, cell.y) for cell in cells)
    loaded = {key: tiles.load(cache, key) for key in keys}
    if online:
        cx, cy = size[0] / 2, size[1] / 2
        ranked = sorted(cells, key=lambda c: ((c.bounds[0] + c.bounds[2]) / 2 - cx) ** 2
                        + ((c.bounds[1] + c.bounds[3]) / 2 - cy) ** 2)
        needed = {}
        for cell in ranked:
            key = tiles.key(level, cell.x, cell.y)
            if loaded[key] is not None:
                continue
            if level == 13 and all(child for _, child in detail_children(
                    cache, loaded, origin, cell.bounds, 13)):
                continue
            needed[key] = None
        needed = list(needed)
        if tiles.WORLD not in needed and tiles.load(cache, tiles.WORLD) is None:
            needed.insert(0, tiles.WORLD)
        budget = 4 if level <= 9 else 8
        loaded.update(tiles.supplement(cache, needed[:budget]))
    return loaded


def lookup(cache, loaded, level, x, y):
    key = tiles.key(level, x, y)
    if key not in loaded:
        loaded[key] = tiles.load(cache, key)
    return loaded[key]


def ancestor(cache, loaded, level, cell):
    # 世界概览只在低层级兜底，避免把粗略的海岸线伪装成街区细节。
    minimum = 0 if level <= 9 else max(6, level - 4)
    for parent in range(level - 1, minimum - 1, -1):
        shift = level - parent
        x, y = cell.x >> shift, cell.y >> shift
        layers = lookup(cache, loaded, parent, x, y)
        if layers is not None:
            return parent, x, y, layers
    return None


def composite(image, annotations, origin, zoom, bounds, tile):
    level, x, y, layers = tile
    left, top, right, bottom = bounds
    span = span_at(zoom, level)
    dx, dy = x * span - origin[0], y * span - origin[1]
    transform = (dx - left, dy - top, span)
    piece = draw_tile(layers, (right - left, bottom - top), transform, zoom)
    image.paste(piece, (left, top))
    annotations.extend(labels_for(layers, (dx, dy, span), bounds, zoom))


def detail_children(cache, loaded, origin, bounds, zoom):
    left, top, right, bottom = bounds
    offset = origin[0] + left, origin[1] + top
    for child in view_cells(offset, (right - left, bottom - top), 14, span_at(zoom, 14)):
        x0, y0, x1, y1 = child.bounds
        cut = left + x0, top + y0, left + x1, top + y1
        layers = lookup(cache, loaded, 14, child.x, child.y)
        yield cut, None if layers is None else (14, child.x, child.y, layers)


def render(cache: Path, center: tuple[float, float], zoom: int, size: tuple[int, int],
           online: bool = False) -> tuple[Image.Image, int]:
    """绘制当前视口，第二项为同等或更高精度数据未覆盖的可见图块数。"""
    if not 2 <= zoom <= 19 or min(size) <= 0:
        raise ValueError('底图需要 2 至 19 级缩放和正尺寸')
    cache = Path(cache).resolve()
    cx, cy = project(*center, zoom)
    origin = round(cx - size[0] / 2), round(cy - size[1] / 2)
    level = source_level(zoom)
    cells = list(view_cells(origin, size, level, span_at(zoom, level)))
    loaded = fill_cache(cache, cells, level, origin, size, online)
    image = Image.new('RGB', size, MISSING)
    annotations = []
    missing = 0
    for cell in cells:
        layers = loaded[tiles.key(level, cell.x, cell.y)]
        if layers is not None:
            composite(image, annotations, origin, zoom, cell.bounds, (level, cell.x, cell.y, layers))
            continue
        parent = ancestor(cache, loaded, level, cell)
        pieces = detail_children(cache, loaded, origin, cell.bounds, zoom) if zoom == 13 else (
            (cell.bounds, None),
        )
        incomplete = False
        for bounds, child in pieces:
            incomplete |= child is None
            fallback = child if child is not None else parent
            if fallback is not None:
                composite(image, annotations, origin, zoom, bounds, fallback)
        missing += incomplete
    draw_labels(image, annotations)
    return image, missing
