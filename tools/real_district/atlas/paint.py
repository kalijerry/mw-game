"""逐图层绘制街区底图，以图块边界裁切上游缓冲区。"""
from PIL import Image, ImageDraw

LAND = '#f2eee4'
WATER = '#a3cddb'
MISSING = '#e5e7e5'
BUILDING = '#d4c6b5'
GREEN = {
    'wood': '#bedaaf', 'grass': '#d8e5bc', 'wetland': '#cadfd3', 'farmland': '#e5e6be',
    'ice': '#fcfaf6', 'sand': '#f2e4bd', 'park': '#d1e1b6', 'pitch': '#c6dcaf',
    'cemetery': '#d8dfbc', 'garden': '#cee0b5', 'playground': '#d5e2b8',
    'school': '#eae1cd', 'hospital': '#eadfda', 'pedestrian': '#e8dfd1',
}
ROADS = {
    'ferry': (10, '#83afbe', '#83afbe', 1),
    'path': (12, '#eee7d7', '#ad9d88', 1),
    'track': (12, '#f5efda', '#c5b999', 1),
    'service': (14, '#fffaf3', '#dbd1bf', 2),
    'minor': (11, '#fffaf3', '#cbbfae', 3),
    'living_street': (13, '#fffaf3', '#cbbfae', 3),
    'busway': (11, '#fffaf3', '#cbbfae', 3),
    'tertiary': (9, '#fff5d4', '#d2bea3', 4),
    'secondary': (9, '#fbe7b8', '#d1b490', 4),
    'primary': (8, '#f8dfa8', '#cfab7e', 5),
    'trunk': (6, '#f9d597', '#cba577', 5),
    'motorway': (5, '#f7cc8d', '#c29369', 6),
    'rail': (10, '#f0e8df', '#91898a', 2),
    'transit': (12, '#f0e8df', '#a69b98', 1),
}


def features(layers, name):
    layer = layers.get(name)
    if layer:
        for feature in layer['features']:
            geometry = feature.get('geometry')
            if geometry:
                yield layer['extent'], geometry['type'], geometry['coordinates'], feature['properties']


def paths(kind, coords):
    if kind == 'LineString':
        return (coords,)
    if kind == 'MultiLineString':
        return coords
    return ()


def points(coords, transform, extent):
    x, y, size = transform
    scale = size / extent
    return [(round(x + px * scale), round(y + py * scale)) for px, py in coords]


def polygon(image, canvas, rings, transform, extent, color, outline=None):
    if not rings or len(rings[0]) < 3:
        return
    exterior = points(rings[0], transform, extent)
    xs, ys = zip(*exterior)
    left, right = max(0, min(xs)), min(image.width, max(xs) + 1)
    top, bottom = max(0, min(ys)), min(image.height, max(ys) + 1)
    if left >= right or top >= bottom:
        return
    if len(rings) == 1:
        canvas.polygon(exterior, fill=color, outline=outline)
        return
    mask = Image.new('L', (right - left, bottom - top))
    draw = ImageDraw.Draw(mask)
    draw.polygon([(x - left, y - top) for x, y in exterior], fill=255)
    x, y, size = transform
    for ring in rings[1:]:
        if len(ring) >= 3:
            draw.polygon(points(ring, (x - left, y - top, size), extent), fill=0)
    image.paste(color, (left, top, right, bottom), mask)


def areas(image, canvas, layers, name, transform, color_for, outline=None):
    for extent, kind, coords, tags in features(layers, name):
        color = color_for(tags)
        if color is None:
            continue
        rings = (coords,) if kind == 'Polygon' else coords if kind == 'MultiPolygon' else ()
        for part in rings:
            polygon(image, canvas, part, transform, extent, color, outline)


def roads(canvas, layers, transform, zoom):
    strokes = []
    for extent, kind, coords, tags in features(layers, 'transportation'):
        style = ROADS.get(tags.get('class'))
        if not style or zoom < style[0] or tags.get('brunnel') == 'tunnel':
            continue
        _, surface, edge, nominal = style
        width = max(1, round(nominal * min(2.6, 1.34 ** (zoom - 15))))
        bridge = tags.get('brunnel') == 'bridge'
        for path in paths(kind, coords):
            if len(path) >= 2:
                strokes.append((bridge, nominal, width, surface, edge,
                                points(path, transform, extent)))
    for bridge in (False, True):
        group = sorted(row for row in strokes if row[0] == bridge)
        if zoom >= 10:
            for _, _, width, _, edge, line in group:
                canvas.line(line, fill=edge, width=width + (2 if bridge else 1), joint='curve')
        for _, _, width, surface, _, line in group:
            canvas.line(line, fill=surface, width=width, joint='curve')


def draw_tile(layers, size, transform, zoom):
    image = Image.new('RGB', size, LAND)
    canvas = ImageDraw.Draw(image)
    areas(image, canvas, layers, 'landcover', transform, lambda tag: GREEN.get(tag.get('class')))
    areas(image, canvas, layers, 'park', transform, lambda _: GREEN['park'])
    areas(image, canvas, layers, 'landuse', transform, lambda tag: GREEN.get(tag.get('class')))
    areas(image, canvas, layers, 'water', transform, lambda _: WATER)
    for extent, kind, coords, tags in features(layers, 'waterway'):
        if tags.get('brunnel') != 'tunnel':
            for path in paths(kind, coords):
                if len(path) >= 2:
                    canvas.line(points(path, transform, extent), fill=WATER, width=max(1, zoom - 13))
    if zoom <= 10:
        for extent, kind, coords, tags in features(layers, 'boundary'):
            if tags.get('admin_level', 2) <= 4 and not tags.get('maritime'):
                for path in paths(kind, coords):
                    if len(path) >= 2:
                        canvas.line(points(path, transform, extent), fill='#b8afa3', width=1)
    if zoom >= 14:
        areas(image, canvas, layers, 'building', transform, lambda _: BUILDING,
              '#b9a692' if zoom >= 17 else None)
    roads(canvas, layers, transform, zoom)
    return image
