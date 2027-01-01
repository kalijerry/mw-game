"""优先显示中文或当地地名，使用主机字体栅格化。"""
from functools import lru_cache
from math import hypot
from os import environ
from pathlib import Path

from PIL import ImageDraw, ImageFont

from .paint import features, paths, points

PLACE_LEVEL = {
    'continent': 2, 'country': 3, 'state': 5, 'province': 5, 'city': 5,
    'town': 8, 'village': 10, 'suburb': 11, 'borough': 11, 'quarter': 13,
    'neighbourhood': 14, 'hamlet': 15, 'isolated_dwelling': 16,
}
ROAD_LEVEL = {
    'motorway': 11, 'trunk': 11, 'primary': 12, 'secondary': 13,
    'tertiary': 14, 'minor': 15, 'living_street': 16, 'service': 17, 'path': 18,
}
LANDMARKS = {
    'attraction', 'castle', 'ferry_terminal', 'hospital', 'museum', 'park',
    'place_of_worship', 'railway', 'stadium', 'station', 'townhall', 'university',
}
NAME_FIELDS = ('name:zh', 'name', 'name:nonlatin', 'name:latin', 'name_int', 'name:en')


@lru_cache(maxsize=16)
def fonts(size):
    windows = Path(environ.get('WINDIR', 'C:/Windows')) / 'Fonts'
    candidates = [
        str(windows / name) for name in
        ('msyh.ttc', 'NotoSansSC-VF.ttf', 'YuGothM.ttc', 'malgun.ttf', 'segoeui.ttf')
    ] + [
        '/System/Library/Fonts/PingFang.ttc', '/System/Library/Fonts/Hiragino Sans GB.ttc',
        '/System/Library/Fonts/AppleSDGothicNeo.ttc',
        '/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc',
        '/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc',
        '/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf',
        'DejaVuSans.ttf',
    ]
    available = []
    for path in candidates:
        try:
            available.append(ImageFont.truetype(path, size))
        except OSError:
            continue
    return available + [ImageFont.load_default(size)]


@lru_cache(maxsize=8192)
def has_glyph(font, char):
    mask = font.getmask(char)
    missing = font.getmask('\U0010ffff')
    return mask.size != missing.size or bytes(mask) != bytes(missing)


def label_text(tags, size):
    for field in NAME_FIELDS:
        name = tags.get(field)
        if not isinstance(name, str) or not 0 < len(name) <= 40 or '\ufffd' in name:
            continue
        name = ' '.join(name.split(';', 1)[0].split())
        for font in fonts(size):
            if name and all(char == ' ' or has_glyph(font, char) for char in set(name)):
                return name, font
    return None


def style(layer, tags, zoom):
    category = tags.get('class')
    if layer == 'place':
        if zoom < PLACE_LEVEL.get(category, 16):
            return None
        large = category in {'continent', 'country', 'state', 'province', 'city', 'town'}
        return 0 if large else 2, 15 if large else 13, '#37453f'
    if layer == 'water_name':
        return 1, 13, '#2d687e'
    if layer == 'transportation_name' and zoom >= ROAD_LEVEL.get(category, 20):
        major = category in {'motorway', 'trunk', 'primary', 'secondary', 'tertiary'}
        return 3 if major else 5, 12, '#66554c'
    if layer == 'poi' and zoom >= 16 and category in LANDMARKS:
        return 4, 12, '#426957'
    return None


def in_box(point, box):
    x, y = point
    l, t, r, b = box
    return l <= x < r and t <= y < b


def anchors(kind, coords, transform, extent, box):
    if kind in {'Point', 'MultiPoint'}:
        extent_points = [coords] if kind == 'Point' else coords
        return [xy for xy in points(extent_points, transform, extent) if in_box(xy, box)]
    if kind in {'LineString', 'MultiLineString'}:
        segments = []
        for path in paths(kind, coords):
            mapped = points(path, transform, extent)
            for (x0, y0), (x1, y1) in zip(mapped, mapped[1:]):
                point = ((x0 + x1) // 2, (y0 + y1) // 2)
                if in_box(point, box):
                    segments.append((hypot(x1 - x0, y1 - y0), point))
        if segments:
            return [max(segments)[1]]
    return []


def labels_for(layers, transform, box, zoom):
    for layer in ('place', 'water_name', 'transportation_name', 'poi'):
        for extent, kind, coords, tags in features(layers, layer):
            appearance = style(layer, tags, zoom)
            if appearance is None:
                continue
            priority, size, color = appearance
            rank = tags.get('rank', 0)
            for x, y in anchors(kind, coords, transform, extent, box):
                yield priority, rank, x, y, size, color, tags


def overlap(first, second):
    l, t, r, b = first
    x0, y0, x1, y1 = second
    return l < x1 and t < y1 and r > x0 and b > y0


def draw_labels(image, labels):
    canvas = ImageDraw.Draw(image)
    placed = []
    names = {}
    cx, cy = image.width / 2, image.height / 2
    for _, _, x, y, size, color, tags in sorted(
            labels, key=lambda row: (row[0], row[1], (row[2] - cx) ** 2 + (row[3] - cy) ** 2)):
        label = label_text(tags, size)
        if label is None:
            continue
        name, font = label
        if any(hypot(x - px, y - py) < 160 for px, py in names.get(name, ())):
            continue
        l, t, r, b = canvas.textbbox((x, y), name, font=font, anchor='mm', stroke_width=2)
        outline = (l - 5, t - 4, r + 5, b + 4)
        if l < 3 or t < 3 or r > image.width - 3 or b > image.height - 3:
            continue
        if any(overlap(outline, other) for other in placed):
            continue
        canvas.text((x, y), name, font=font, anchor='mm', fill=color,
                    stroke_width=2, stroke_fill='#faf7ee')
        placed.append(outline)
        names.setdefault(name, []).append((x, y))
