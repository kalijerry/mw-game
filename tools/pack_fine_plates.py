"""Material plates of the machine rigs above 16 px: `pack_rig_tiles` with more pixels per plate.

Same names, colors and layout as the small tiles. The bevel stays one design unit wide, so faces of
any size still join; inside it a plate gets brushed strokes, small dents and round rivets."""
import math

from PIL import Image

from pack_palette import TILE, centered, h, mixed


def _tile(size, color):
    img = Image.new("RGBA", (size, size))
    img.putdata([color(x, y, (x + 0.5) * TILE / size, (y + 0.5) * TILE / size) for y in range(size) for x in range(size)])
    return img


def _bevel(r, mid, x, y, size, c):
    """The lit edge at the top and left and the dark one opposite, each a sharp line and a softer one."""
    k = size // TILE
    near, far = min(x, y), size - 1 - max(x, y)
    if near < k and near <= far:
        return r[min(4, mid + 2)] if max(x, y) < k else mixed(r[mid], r[mid + 1], 1.0 if near < max(1, k // 2) else 0.55)
    if far < k:
        return r[max(0, mid - 2)] if min(x, y) >= size - k else mixed(r[mid], r[mid - 1], 1.0 if far < max(1, k // 2) else 0.55)
    return c


def base(size, r, seed, rough=0.5, mid=2):
    """Bevelled plate: brushed strokes, and dents with a lit lower lip; `rough` is how much of both shows."""
    k = size // TILE
    dents = [(2 + h(i, 1, seed) * 12, 2 + h(i, 2, seed) * 12, 0.35 + h(i, 3, seed) * 0.5) for i in range(round(2 + 7 * rough))]

    def color(x, y, xd, yd):
        stroke = h((x + int(h(y, 0, seed + 1) * size)) % size // (3 * k), y, seed)
        grain = h(x, y, seed + 2)
        lift = centered(stroke, 0.5 * rough) + (0.34 if grain > 1 - 0.07 * rough else -0.34 if grain < 0.07 * rough else 0)
        for dx, dy, reach in dents:
            across, down = xd - dx, (yd - dy) * 1.8
            if across * across + down * down < reach * reach:
                lift = -0.5 if down < reach * 0.3 else 0.5
        lift = max(-1, min(1, round(lift * 8) / 8))
        c = mixed(r[mid], r[mid + 1] if lift > 0 else r[max(0, mid - 1)], abs(lift))
        return _bevel(r, mid, x, y, size, c)
    return _tile(size, color)


def rivets(img, r):
    """Four round heads with a highlight and a cast shadow."""
    size = img.width
    for cx, cy in ((2.75, 2.75), (13.25, 2.75), (2.75, 13.25), (13.25, 13.25)):
        for y in range(size):
            for x in range(size):
                dx, dy = (x + 0.5) * TILE / size - cx, (y + 0.5) * TILE / size - cy
                if math.hypot(dx, dy) < 0.98:
                    img.putpixel((x, y), r[4] if dx + dy < -0.35 else r[3] if dx + dy < 0.55 else r[2])
                elif math.hypot(dx - 0.5, dy - 0.5) < 1.0:
                    img.putpixel((x, y), r[0])
    return img


def brick(size, r, seed):
    """Bricks of two shades with chipped corners and a speckled face."""
    k = size // TILE

    def color(x, y, xd, yd):
        row = int(yd // 4)
        along = (xd + (0 if row % 2 else 4)) % 8
        down = yd % 4
        if along >= 7.25 or down >= 3.25:
            return r[0]
        number = int((xd + (0 if row % 2 else 4)) // 8) % 2
        corner = min(along, 7.25 - along) + min(down, 3.25 - down)
        if corner < 0.8 * h(number * 4 + (along > 3.6) * 2 + (down > 1.6), row, seed + 5):
            return r[0]
        tone = h(number, row, seed)
        c = mixed(r[2], r[3] if tone > .5 else r[1], abs(tone - .5) + 0.1)
        speck = h(x // max(1, k // 2), y // max(1, k // 2), seed + 6)
        if down * k < 1 or along * k < 1:
            return mixed(c, r[4], .4)
        if (3.25 - down) * k < 1:
            return mixed(c, r[0], .3)
        return mixed(c, r[4], .16) if speck > .86 else mixed(c, r[0], .22) if speck < .12 else c
    return _tile(size, color)


def timber(size, r, seed):
    """A beam with long grain lines."""
    k = size // TILE

    def color(x, y, xd, yd):
        grain = h((x + int(h(y, 7, seed) * size)) % size // (5 * k), y, seed)
        c = mixed(r[2], r[1] if grain < .4 else r[3], .55 * abs(grain - .5) * 2)
        return _bevel(r, 2, x, y, size, c)
    return _tile(size, color)


def hazard(size, light, dark):
    """Painted stripes, worn along their edges."""
    def color(x, y, xd, yd):
        along = (xd + yd) % 8
        worn = min(along % 4, 4 - along % 4) < 0.5 and h(x, y, 33) > 0.8 or h(x // 2, y // 2, 34) > 0.985
        c = light[3] if along < 4 else dark[1]
        return mixed(c, light[1] if along < 4 else dark[3], 0.5) if worn else c
    return _tile(size, color)


def vent(size, r):
    """Slats: each a dark gap, a lit lip and the plain plate."""
    img, k = base(size, r, 40), size // TILE
    for top in range(3, 14, 3):
        for y in range(top * k, (top + 2) * k):
            for x in range(2 * k, 14 * k):
                down = y - top * k
                img.putpixel((x, y), r[0] if down < k else r[4] if down == k and k > 1 else r[3])
    return img
