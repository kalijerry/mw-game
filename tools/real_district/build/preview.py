"""以顶层非空气格绘制俯视预览，北向上。"""
import struct
import zlib

from .tile_store import TileStore
from .world import HEIGHT, NAMES

COLORS = {
    'asphalt': '353e4a', 'pavement': 'a8b1b9', 'grass': '6c956c', 'glass': '68b8d9',
    'gray': '526074', 'light': 'fff4ad', 'leaves': '306950', 'red': 'ac554a',
    'white': 'fafafa', 'yellow': 'edbf42', 'brick': 'b18771', 'blue': '4884a9',
    'water': '366c9b', 'orange': 'da7f31', 'green': '6a953e', 'purple': '8848aa',
}


def _chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


def _top(tile, row, first, stop, shades):
    colors = []
    for x in range(first, stop):
        offset = (row * 16 + x) * HEIGHT
        column = tile[offset:offset + HEIGHT].rstrip(b'\0')
        colors.append(shades[column[-1] if column else 0][len(column)])
    return b''.join(colors)


def _stripes(world, shades):
    xmin, zmin, xmax, zmax = world.bounds
    stride = 1 + 3 * (xmax - xmin)
    store = world.tiles
    for tz in range(zmin // 16, (zmax - 1) // 16 + 1):
        z0 = tz * 16
        rows = range(max(zmin, z0) - z0, min(zmax, z0 + 16) - z0)
        stripe = bytearray(stride * len(rows))
        for tx in range(xmin // 16, (xmax - 1) // 16 + 1):
            x0 = tx * 16
            left, right = max(xmin, x0), min(xmax, x0 + 16)
            first, stop = left - x0, right - x0
            tile = store.get((tx, tz), b'')
            start = (left - xmin) * 3 + 1
            for row in rows:
                colors = _top(tile, row, first, stop, shades)
                stripe[start:start + len(colors)] = colors
                start += stride
        yield stripe


def draw(world, path):
    xmin, zmin, xmax, zmax = world.bounds
    colors = tuple(bytes.fromhex(COLORS.get(name, 'afa599')) for name in NAMES)
    shades = [[bytes(min(255, round(c * (0.85 + min(0.35, (y - 60) / 300)))) for c in color)
               for y in range(HEIGHT + 1)] for color in colors]
    header = struct.pack(">IIBBBBB", xmax - xmin, zmax - zmin, 8, 2, 0, 0, 0)
    compressor = zlib.compressobj(level=1)
    stripes = world.tiles.preview(shades) if isinstance(world.tiles, TileStore) else _stripes(world, shades)
    with path.open('wb') as stream:
        stream.write(b'\x89PNG\r\n\x1a\n' + _chunk(b'IHDR', header))
        for stripe in stripes:
            encoded = compressor.compress(stripe)
            if encoded:
                stream.write(_chunk(b'IDAT', encoded))
        stream.write(_chunk(b'IDAT', compressor.flush()) + _chunk(b'IEND', b''))
