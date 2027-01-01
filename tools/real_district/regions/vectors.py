"""局部墨卡托米制投影。按瓦片权属裁切缓冲区，再合并跨缝的轮廓。"""
import gzip
import math
from collections import defaultdict
from io import BytesIO

import mapbox_vector_tile
import mercantile
import numpy as np
from PIL import Image, ImageFilter
from shapely import affinity, union_all
from shapely.geometry import shape, box
from shapely.ops import unary_union

from ..build.progress import counted, status
from .acquire import HALF_WORLD, verify
from .extent import CONTEXT_HALO, LEGACY, city_scale, field
from ..build.world import scratch_path
from .height_context_geometry import district_window, height_context_for


def parts(geom, kind):
    if geom.is_empty:
        return
    if geom.geom_type == kind:
        yield geom
    for sub in getattr(geom, 'geoms', []):
        yield from parts(sub, kind)


def points(line):
    return [[round(x, 3), round(z, 3)] for x, z in line.coords]


def areas(geom):
    for p in parts(geom, 'Polygon'):
        yield dict(ring=points(p.exterior), holes=[points(ring) for ring in p.interiors])


def wrap_delta(delta):
    if delta < -HALF_WORLD:
        return delta + 2 * HALF_WORLD
    if delta > HALF_WORLD:
        return delta - 2 * HALF_WORLD
    return delta


def relief(images, cx, cy, scale, dimensions=LEGACY):
    # 只用低频相对高差。城区低分辨率高程含树冠和建筑物，不能当测量地面。
    first = next(iter(images))
    span = mercantile.xy_bounds(first).right - mercantile.xy_bounds(first).left
    offsets = {t: wrap_delta(mercantile.xy_bounds(t).left - cx) for t in images}
    left = min(offsets.values())
    y0 = min(t.y for t in images)
    cols = round((max(offsets.values()) - left) / span) + 1
    rows = max(t.y for t in images) - y0 + 1
    mosaic = np.full((rows * 256, cols * 256), np.nan, dtype='f')
    for t, raw in images.items():
        rgb = np.asarray(Image.open(BytesIO(raw)).convert('RGB'), dtype='f')
        i, j = (t.y - y0) * 256, round((offsets[t] - left) / span) * 256
        mosaic[i:i+256, j:j+256] = rgb[:, :, 0] * 256 + rgb[:, :, 1] + rgb[:, :, 2] / 256 - 32768
    if not np.isfinite(mosaic).all():
        raise ValueError('高程图块存在空洞')
    width, depth = dimensions
    margin = 50 if dimensions == LEGACY else 96
    x = -left * 256 / span
    z = (mercantile.xy_bounds(first.x, y0, first.z).top - cy) * 256 / span
    xpad = (width / 2 + margin) * 256 / (span * scale)
    zpad = (depth / 2 + margin) * 256 / (span * scale)
    scratch = scratch_path.get()
    if city_scale(dimensions) and scratch is not None:
        from .relief_grid import sample
        return sample(Image.fromarray(mosaic), (x-xpad,z-zpad,x+xpad,z+zpad),
                      dimensions, margin, scratch / 'height.f32')
    scene = Image.fromarray(mosaic).resize((width + 2 * margin, depth + 2 * margin),
                                          Image.Resampling.BILINEAR,
                                          box=(x-xpad, z-zpad, x+xpad, z+zpad))
    sampled = np.asarray(scene)
    # 只作缓坡，保留整片地势，抑制孤立峰值。
    minimum = float(sampled.min())
    step = max(0.1, float(np.ptp(sampled)) / 254)
    encoded = Image.fromarray(np.rint((sampled - minimum) / step).astype('uint8'))
    smoothed = encoded.filter(ImageFilter.GaussianBlur(32))
    smooth = np.asarray(smoothed, dtype=float if dimensions == LEGACY else 'f')[
        margin:margin + depth, margin:margin + width] * step
    return smooth + minimum


def extract(cache, center, manifest, *, height_context=False):
    cx, cy = mercantile.xy(*center[::-1])
    scale = math.cos(math.radians(center[0]))
    window = district_window(manifest)
    dimensions = field(manifest.get('extent_m', LEGACY))
    expanded = dimensions != LEGACY
    buildings, images, roads, water, green = defaultdict(list), {}, [], [], []
    halo = window.buffer(CONTEXT_HALO, join_style='mitre')
    road_window = window.buffer(8, join_style='mitre') if expanded else window
    context_buildings, owned = defaultdict(list), []
    inputs = verify(cache, center, manifest)
    for tile, raw in counted(inputs, len(manifest['files']), '提取地图图块', 25, 28):
        if tile.z == 13:
            images[tile] = raw
            continue
        if raw.startswith(b'\x1f\x8b'):
            raw = gzip.decompress(raw)
        layers = mapbox_vector_tile.decode(raw, default_options={'y_coord_down': True})
        b = mercantile.xy_bounds(tile)
        x, z = wrap_delta(b.left-cx)*scale, (cy-b.top)*scale
        extent = (b.right - b.left)*scale
        tile_bounds = box(x, z, x+extent, z+extent)
        clip = window.intersection(tile_bounds)
        context_clip = tile_bounds.intersection(halo) if height_context else None
        if context_clip is not None and not context_clip.is_empty:
            owned.append(context_clip)
        for key in ('building', 'transportation', 'water', 'landcover'):
            search = halo if key == 'building' and height_context else (
                road_window if key == 'transportation' else window)
            layer_clip = road_window.intersection(tile_bounds) if search is road_window and expanded else clip
            if key not in layers or (layer_clip.is_empty and search is not halo):
                continue
            xmin, zmin, xmax, zmax = search.bounds
            unit = extent / layers[key]['extent']
            for f in layers[key]['features']:
                props = f['properties']
                cls, sub = props.get('class', ''), props.get('subclass', '')
                if props.get('brunnel') == 'tunnel':
                    continue
                if key == 'building' and props.get('render_min_height', 0) > 3:
                    continue
                g = shape(f['geometry'])
                if g.is_empty:
                    continue
                left, top, right, bottom = g.bounds
                if x+right*unit < xmin or z+bottom*unit < zmin or x+left*unit > xmax or z+top*unit > zmax:
                    continue
                local = affinity.affine_transform(g, [unit, 0, 0, unit, x, z])
                if not local.is_valid:
                    local = local.buffer(0)
                if key == 'building' and height_context:
                    outside = local.intersection(context_clip)
                    if not outside.is_empty:
                        context_buildings[props.get('render_height', 0)].append(outside)
                geom = local.intersection(layer_clip)
                if geom.is_empty:
                    continue
                if key == 'building':
                    h = props.get('render_height', 0)
                    buildings[h].append(geom)
                elif key == 'water' and cls in ('river', 'lake', 'ocean', 'pond'):
                    water.append(geom)
                elif key == 'landcover' and cls in ('wood', 'grass'):
                    green.append(geom)
                elif key == 'transportation':
                    rail = cls == 'rail' or (cls == 'transit' and sub == 'light_rail')
                    if cls not in ('primary', 'secondary', 'tertiary', 'minor', 'trunk', 'service',
                                   'motorway', 'path', 'track', 'living_street', 'busway') and not rail:
                        continue
                    kind = 'rail' if rail else 'walk' if cls == 'path' else 'road'
                    for segment in parts(geom, 'LineString'):
                        roads.append({'kind': kind, 'class': cls, 'subclass': sub,
                                      'line': points(segment), 'bridge': props.get('brunnel') == 'bridge'})
    merge = (lambda pieces: union_all(pieces, grid_size=0.001)) if expanded else unary_union
    status('合并跨图块的建筑、水面与地形', 28)
    plots = []
    for h, pieces in sorted(buildings.items(), reverse=True):
        for p in parts(merge(pieces), 'Polygon'):
            if p.area < 8:
                continue
            plots.append(dict(**next(areas(p)), height=h if h > 5 else None,
                              render_height=h, id=f'plot-{len(plots):05d}'))
    if not roads or not plots:
        raise ValueError('缺路网或轮廓')
    # 大选区内先合并跨图块水面，避免片段各自被当成小水景。
    if expanded:
        water = [merge(water)]
        green = [merge(green)]
    data = dict(roads=roads, buildings=plots,
                water=[row for geom in water for row in areas(geom)],
                green=[row for geom in green for row in areas(geom)])
    if 'extent_m' in manifest:
        data['extent_m'] = list(manifest['extent_m'])
    if height_context:
        data['height_context'] = height_context_for(plots, context_buildings, owned, window)
    return data, relief(images, cx, cy, scale, dimensions)
