"""用栅格索引直接生成地形 RGB，逐柱覆盖建筑和精修。"""
from collections import defaultdict

import numpy as np

from ..build.world import HEIGHT


def _rgb(rows):
    return np.frombuffer(b''.join(color for row in rows for color in row), dtype='B').reshape(
        len(rows), len(rows[0]), 3)


def _top(tile, shades):
    voxels = np.frombuffer(tile, dtype='B').reshape(256, HEIGHT)
    last = HEIGHT - 1 - (voxels[:, ::-1] != 0).argmax(axis=1)
    codes = voxels[np.arange(256), last]
    return shades[codes, (last + 1) * (codes != 0)].reshape(16, 16, 3)


def preview_rows(bounds, elevations, materials, colors, shades, changed, get):
    xmin, zmin, xmax, zmax = bounds
    width, depth = xmax - xmin, zmax - zmin
    heights = np.frombuffer(elevations, dtype='B').reshape(depth, width)
    codes = np.frombuffer(materials, dtype='B').reshape(depth, width)
    base_rgb, tile_rgb = _rgb(colors), _rgb(shades)
    rows = defaultdict(list)
    for x, z in changed:
        rows[z].append(x)
    for tz in range(zmin // 16, (zmax - 1) // 16 + 1):
        top = tz * 16
        front, back = max(zmin, top), min(zmax, top + 16)
        zs = slice(front - zmin, back - zmin)
        stripe = np.empty((back - front, width * 3 + 1), dtype='B')
        stripe[:, 0] = 0  # PNG 无逐行滤波。
        image = stripe[:, 1:].reshape(back - front, width, 3)
        image[:] = base_rgb[codes[zs], heights[zs]]
        for tx in rows.get(tz, ()):
            left = tx * 16
            start, stop = max(xmin, left), min(xmax, left + 16)
            if start >= stop:
                continue
            tile = get((tx, tz))
            pixels = (_top(tile, tile_rgb)[front - top:back - top, start - left:stop - left]
                      if tile is not None else tile_rgb[0, 0])
            image[:, start - xmin:stop - xmin] = pixels
        yield stripe.tobytes()
