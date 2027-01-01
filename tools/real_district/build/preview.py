"""以顶层非空气格绘制俯视预览，北向上。"""
import struct
import zlib

from .world import HEIGHT, NAMES

COLORS = {
    'asphalt': '353e4a', 'pavement': 'a8b1b9', 'grass': '6c956c', 'glass': '68b8d9',
    'gray': '526074', 'light': 'fff4ad', 'leaves': '306950', 'red': 'ac554a',
    'white': 'fafafa', 'yellow': 'edbf42', 'brick': 'b18771', 'blue': '4884a9',
    'water': '366c9b', 'orange': 'da7f31', 'green': '6a953e', 'purple': '8848aa',
}


def _chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


def draw(world, path):
    pixels = bytearray()
    xmin, zmin, xmax, zmax = world.bounds
    colors = tuple(bytes.fromhex(COLORS.get(name, 'afa599')) for name in NAMES)
    shades = [[bytes(min(255, round(c * (0.85 + min(0.35, (y - 60) / 300)))) for c in color)
               for y in range(HEIGHT + 1)] for color in colors]
    for z in range(zmin, zmax):
        pixels.append(0)
        for x in range(xmin, xmax):
            offset = ((z % 16) * 16 + x % 16) * HEIGHT
            tile = world.tiles.get((x // 16, z // 16), b'')
            column = tile[offset:offset + HEIGHT].rstrip(b"\0")
            pixels.extend(shades[column[-1] if column else 0][len(column)])
    header = struct.pack(">IIBBBBB", xmax - xmin, zmax - zmin, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", header) +
                     _chunk(b"IDAT", zlib.compress(pixels)) + _chunk(b"IEND", b""))
