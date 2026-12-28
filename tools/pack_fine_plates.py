"""Material plates of the machine rigs above 16 px: `pack_rig_tiles` with more pixels per plate.

Same names, colors and layout as the small tiles. The bevel stays one design unit wide, so faces of
any size still join; a plate stays one flat color inside it and its rivets are round."""
import math

from PIL import Image

from pack_palette import TILE, mixed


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


def base(size, r, mid=2):
    """A clean bevelled plate."""
    return _tile(size, lambda x, y, xd, yd: _bevel(r, mid, x, y, size, r[mid]))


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


def brick(size, r):
    """Bricks of two tones with a lit top row."""
    k = size // TILE

    def color(x, y, xd, yd):
        row = int(yd // 4)
        along = (xd + (0 if row % 2 else 4)) % 8
        down = yd % 4
        if along >= 7.25 or down >= 3.25:
            return r[0]
        tone = 2 if (int((xd + (0 if row % 2 else 4)) // 8) % 2 + row) % 3 else 3
        if down * k < 1 or along * k < 1:
            return mixed(r[tone], r[4], .4)
        return mixed(r[tone], r[0], .3) if (3.25 - down) * k < 1 else r[tone]
    return _tile(size, color)


def timber(size, r):
    """Upright boards with a shaded seam and a lit edge beside it."""
    def color(x, y, xd, yd):
        c = r[2]
        for seam in (5, 10):
            if 1 <= yd < 15 and seam <= xd < seam + 2:
                c = r[0] if xd < seam + 0.75 else r[3]
        return _bevel(r, 2, x, y, size, c)
    return _tile(size, color)


def hazard(size, light, dark):
    """Painted stripes."""
    return _tile(size, lambda x, y, xd, yd: light[3] if (xd + yd) % 8 < 4 else dark[1])


def vent(size, r):
    """Slats: each a dark gap, a lit lip and the plain plate."""
    img, k = base(size, r), size // TILE
    for top in range(3, 14, 3):
        for y in range(top * k, (top + 2) * k):
            for x in range(2 * k, 14 * k):
                down = y - top * k
                img.putpixel((x, y), r[0] if down < k else r[4] if down == k and k > 1 else r[3])
    return img
