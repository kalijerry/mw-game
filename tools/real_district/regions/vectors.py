"""小范围墨卡托米制投影。按瓦片权属裁切缓冲区，再合并跨缝的轮廓。"""
import gzip
import math
from collections import defaultdict
from io import BytesIO

import mapbox_vector_tile
import mercantile
import numpy as np
from PIL import Image, ImageFilter
from shapely import affinity
from shapely.geometry import shape, box
from shapely.ops import unary_union

from .acquire import verify
from .height_context_geometry import CONTEXT_HALO, district_window, height_context_for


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


def relief(images, cx, cy, scale):
    # 只用低频相对高差。城区低分辨率高程含树冠和建筑物，不能当测量地面。
    first = next(iter(images))
    span = mercantile.xy_bounds(first).right - mercantile.xy_bounds(first).left
    x0 = min(t.x for t in images)
    y0 = min(t.y for t in images)
    cols = max(t.x for t in images) - x0 + 1
    rows = max(t.y for t in images) - y0 + 1
    mosaic = np.full((rows * 256, cols * 256), np.nan, dtype='f')
    for t, raw in images.items():
        rgb = np.asarray(Image.open(BytesIO(raw)).convert('RGB'), dtype='f')
        i, j = (t.y - y0) * 256, (t.x - x0) * 256
        mosaic[i:i+256, j:j+256] = rgb[:, :, 0] * 256 + rgb[:, :, 1] + rgb[:, :, 2] / 256 - 32768
    if not np.isfinite(mosaic).all():
        raise ValueError('高程图块存在空洞')
    bounds = mercantile.xy_bounds(x0, y0, first.z)
    x = (cx - bounds.left) * 256 / span
    z = (bounds.top - cy) * 256 / span
    pad = 300 * 256 / (span * scale)
    scene = Image.fromarray(mosaic).resize((600, 600), Image.Resampling.BILINEAR,
                                           box=(x-pad, z-pad, x+pad, z+pad))
    sampled = np.asarray(scene)
    # 只作缓坡，保留整片地势，抑制孤立峰值。
    minimum = float(sampled.min())
    step = max(0.1, float(np.ptp(sampled)) / 254)
    encoded = Image.fromarray(np.rint((sampled - minimum) / step).astype('uint8'))
    smooth = np.array(encoded.filter(ImageFilter.GaussianBlur(32)), dtype=float)[50:550, 50:550] * step
    return smooth + minimum


def extract(cache, center, manifest, *, height_context=False):
    cx, cy = mercantile.xy(*center[::-1])
    scale = math.cos(math.radians(center[0]))
    window = district_window(manifest)
    buildings, images, roads, water, green = defaultdict(list), {}, [], [], []
    halo = window.buffer(CONTEXT_HALO, join_style='mitre')
    context_buildings, owned = defaultdict(list), []
    for tile, raw in verify(cache, center, manifest):
        if tile.z == 13:
            images[tile] = raw
            continue
        if raw.startswith(b'\x1f\x8b'):
            raw = gzip.decompress(raw)
        layers = mapbox_vector_tile.decode(raw, default_options={'y_coord_down': True})
        b = mercantile.xy_bounds(tile)
        x, z = (b.left-cx)*scale, (cy-b.top)*scale
        extent = (b.right - b.left)*scale
        tile_bounds = box(x, z, x+extent, z+extent)
        clip = window.intersection(tile_bounds)
        context_clip = tile_bounds.intersection(halo) if height_context else None
        if context_clip is not None and not context_clip.is_empty:
            owned.append(context_clip)
        for key in ('building', 'transportation', 'water', 'landcover'):
            search = halo if key == 'building' and height_context else window
            if key not in layers or (clip.is_empty and search is window):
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
                geom = local.intersection(clip)
                if geom.is_empty:
                    continue
                if key == 'building':
                    h = props.get('render_height', 0)
                    buildings[h].append(geom)
                elif key == 'water' and cls in ('river', 'lake', 'ocean', 'pond'):
                    water.extend(areas(geom))
                elif key == 'landcover' and cls in ('wood', 'grass'):
                    green.extend(areas(geom))
                elif key == 'transportation':
                    rail = cls == 'rail' or (cls == 'transit' and sub == 'light_rail')
                    if cls not in ('primary', 'secondary', 'tertiary', 'minor', 'trunk', 'service',
                                   'motorway', 'path', 'track', 'living_street', 'busway') and not rail:
                        continue
                    kind = 'rail' if rail else 'walk' if cls == 'path' else 'road'
                    for segment in parts(geom, 'LineString'):
                        roads.append({'kind': kind, 'class': cls, 'subclass': sub,
                                      'line': points(segment), 'bridge': props.get('brunnel') == 'bridge'})
    plots = []
    for h, pieces in sorted(buildings.items(), reverse=True):
        for p in parts(unary_union(pieces), 'Polygon'):
            if p.area < 8:
                continue
            plots.append(dict(**next(areas(p)), height=h if h > 5 else None,
                              render_height=h, id=f'plot-{len(plots):05d}'))
    if not roads or not plots:
        raise ValueError('缺路网或轮廓')
    data = dict(roads=roads, buildings=plots, water=water, green=green)
    if 'extent_m' in manifest:
        data['extent_m'] = list(manifest['extent_m'])
    if height_context:
        data['height_context'] = height_context_for(plots, context_buildings, owned, window)
    return data, relief(images, cx, cy, scale)
