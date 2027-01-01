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
    size = world.high - world.low
    for z in range(world.low, world.high):
        pixels.append(0)
        for x in range(world.low, world.high):
            offset = ((z % 16) * 16 + x % 16) * HEIGHT
            column = world.tiles[x // 16, z // 16][offset:offset + HEIGHT].rstrip(b"\0")
            color = bytes.fromhex(COLORS.get(NAMES[column[-1]], 'afa599'))
            factor = 0.85 + min(0.35, (len(column) - 60) / 300)
            pixels.extend(min(255, round(c * factor)) for c in color)
    header = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", header) +
                     _chunk(b"IDAT", zlib.compress(pixels)) + _chunk(b"IEND", b""))
