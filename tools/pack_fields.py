"""Patterns that wrap at the tile edge, sampled at any tile size: value noise, strands, scattered chips.

Coordinates are design units, 16 per tile. Nothing here knows a color or a block."""
import math

from PIL import Image

from pack_palette import TILE, h


def _smooth(t):
    return t * t * (3 - 2 * t)


def noise(x, y, seed, cell):
    """Value noise like `vnoise_f`, for cells below one unit too."""
    n = round(TILE / cell)
    gx, gy = math.floor(x / cell), math.floor(y / cell)
    fx, fy = _smooth(x / cell - gx), _smooth(y / cell - gy)
    a, b = h(gx % n, gy % n, seed), h((gx + 1) % n, gy % n, seed)
    c, d = h(gx % n, (gy + 1) % n, seed), h((gx + 1) % n, (gy + 1) % n, seed)
    return (a + (b - a) * fx) * (1 - fy) + (c + (d - c) * fx) * fy


def fibres(along, across, seed, cell=0.5, long=4):
    """Value noise in strands `long` times as long as they are wide; repeats with the tile."""
    n, m = round(TILE / cell / long), round(TILE / cell)
    gx, gy = math.floor(along / cell / long), math.floor(across / cell)
    fx, fy = _smooth(along / cell / long - gx), _smooth(across / cell - gy)
    a, b = h(gx % n, gy % m, seed), h((gx + 1) % n, gy % m, seed)
    c, d = h(gx % n, (gy + 1) % m, seed), h((gx + 1) % n, (gy + 1) % m, seed)
    return (a + (b - a) * fx) * (1 - fy) + (c + (d - c) * fx) * fy


def chip(x, y, seed, cell, flat=1):
    """The scattered point nearest to a spot: its random number, the offset from it, and how much
    farther the second nearest one is (0 on the border between two chips). `flat` 2 gives chips twice as wide as high."""
    n, rows, found = round(TILE / cell), round(TILE / cell * flat), []
    y *= flat
    gx, gy = math.floor(x / cell), math.floor(y / cell)
    for cy in range(gy - 1, gy + 2):
        for cx in range(gx - 1, gx + 2):
            at = (cx % n, cy % rows)
            px, py = (cx + 0.15 + 0.7 * h(*at, seed)) * cell, (cy + 0.15 + 0.7 * h(*at, seed + 1)) * cell
            found.append((math.hypot(x - px, y - py), h(*at, seed + 2), x - px, y - py))
    found.sort()
    near, second = found[0], found[1]
    return near[1], near[2], near[3], second[0] - near[0]


def tile(size, color):
    """A tile from `color(xd, yd, x, y)`: design units, then pixels. `None` leaves the pixel clear."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    for y in range(size):
        for x in range(size):
            c = color((x + 0.5) * TILE / size, (y + 0.5) * TILE / size, x, y)
            if c:
                img.putpixel((x, y), c)
    return img


def lit(dx, dy, reach):
    """-1 to 1: how far an offset leans toward the light, which comes from the top left."""
    return max(-1.0, min(1.0, -(dx + dy) / reach))


def patch_noise(x, y, seed, wide, high):
    """Value noise in cells `wide` by `high`; both must divide the tile."""
    n, m = round(TILE / wide), round(TILE / high)
    gx, gy = math.floor(x / wide), math.floor(y / high)
    fx, fy = _smooth(x / wide - gx), _smooth(y / high - gy)
    a, b = h(gx % n, gy % m, seed), h((gx + 1) % n, gy % m, seed)
    c, d = h(gx % n, (gy + 1) % m, seed), h((gx + 1) % n, (gy + 1) % m, seed)
    return (a + (b - a) * fx) * (1 - fy) + (c + (d - c) * fx) * fy
