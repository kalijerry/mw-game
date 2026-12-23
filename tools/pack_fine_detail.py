"""Finer pixels for tiles that are painted on the 16 px grid.

`refine` keeps the shapes and the palette of a small tile and redraws its surface with the pixels of a
larger one: the tile's own neighbouring tones are spread along the grain of the material, shapes get a
lit upper edge and a dark lower one, and each material adds its texture (fibres, brushed strokes, chips,
weave). A color only ever moves within its own shape, so outlines, signs and screens stay readable."""
import math
from functools import lru_cache

from pack_fine_terrain import chip, fibres, lit, noise
from pack_palette import TILE, h, upscale

# material: how far tones may travel along x and y in design units, how long one stroke is in both
# directions, the strength of the texture, and the strength of edges
MATERIALS = {
    "wood": (1.8, 0.4, 3.0, 0.5, 0.07, 0.16),
    "upright": (0.4, 1.8, 0.5, 3.0, 0.07, 0.16),
    "casing": (0.8, 0.3, 2.0, 0.25, 0.05, 0.14),
    "metal": (2.0, 0.4, 4.0, 0.25, 0.05, 0.22),
    "panel": (0.0, 0.0, 1.0, 1.0, 0.045, 0.18),
    "stone": (0.9, 0.9, 0.5, 0.5, 0.09, 0.18),
    "cloth": (0.7, 0.7, 0.5, 0.5, 0.08, 0.12),
    "plain": (0.7, 0.7, 0.5, 0.5, 0.05, 0.16),
    "skin": (0.6, 0.6, 0.5, 0.5, 0.04, 0.0),
    "fur": (0.5, 1.2, 0.25, 1.0, 0.09, 0.0),
    "embers": (1.0, 1.0, 0.5, 0.5, 0.0, 0.0),
    "light": (0.0, 0.0, 1.0, 1.0, 0.0, 0.0),
}
SAME, EDGE = 60, 130  # bright colors closer than this belong to one surface; an edge needs a step this high


@lru_cache(1 << 16)
def _apart(a, b):
    return abs(a[0] - b[0]) + abs(a[1] - b[1]) + abs(a[2] - b[2]) + abs(a[3] - b[3])


@lru_cache(1 << 16)
def _same(a, b):
    """Whether two colors belong to one surface. Dark tones lie close together, so they get a tighter limit."""
    return _apart(a, b) < max(9, min(SAME, 0.16 * sum(b[:3])))


@lru_cache(1 << 14)
def _brightness(c):
    return c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11


@lru_cache(1 << 16)
def _shade(c, amount):
    """Toward warm white for a positive amount and toward cool black for a negative one."""
    goal = (255, 246, 226) if amount > 0 else (20, 16, 34)
    t = abs(amount)
    return tuple(round(a + (b - a) * t) for a, b in zip(c, goal)) + (c[3],)


def _texture(material, xd, yd, x, y, seed):
    """-1 to 1: the material's own light and dark at one pixel."""
    if material == "cloth":
        over = (x // 2 + y // 2) % 2 == 0  # threads pass over and under
        return (0.5 if (x if over else y) % 2 == 0 else -0.5) + (h(x // 2, y // 2, seed) - 0.5) * 0.8
    if material == "stone":
        tone, dx, dy, gap = chip(xd, yd, seed, 2)
        return (tone - 0.5) * 1.2 + (0.7 * lit(dx, dy, 1) if gap < 0.5 else 0)
    if material in ("wood", "upright"):
        along, across = (xd, yd) if material == "wood" else (yd, xd)
        return (fibres(along, across, seed) - 0.5) * 2.2
    if material in ("metal", "casing", "panel"):
        return (h((x + int(h(y, 1, seed) * 97)) // 9, y, seed) - 0.5) * 2
    return (noise(xd, yd, seed, 1) - 0.5) * 1.2 + (h(x, y, seed) - 0.5) * 0.8


def refine(tile, size, material, seed=0, rounded=False):
    """A `size` px version of the small `tile`. Its pixels stay square unless `rounded` asks for smooth
    diagonals, which suits signs and icons but bends grids and window bars."""
    k = size // tile.width
    if k == 1:
        return tile
    base = upscale(tile, k) if rounded else tile.resize((size, tile.height * k), 0)
    reach_x, reach_y, run_x, run_y, grain, edge = MATERIALS[material]
    if material == "light":
        return base
    img, small, big = base.copy(), tile.load(), base.load()
    out, w, high = img.load(), base.width, base.height
    for y in range(high):
        for x in range(w):
            c = big[x, y]
            if c[3] == 0:
                continue
            xd, yd = (x + 0.5) * TILE / size, (y + 0.5) * TILE / size
            sx, sy = math.floor(xd / run_x + h(int(yd / run_y), 5, seed)), math.floor(yd / run_y)
            ox = xd + (h(sx, sy, seed + 1) - 0.5) * 2 * reach_x
            oy = yd + (h(sx, sy, seed + 2) - 0.5) * 2 * reach_y
            near = small[int(ox * tile.width / TILE) % tile.width, int(oy * tile.width / TILE) % tile.height]
            if material == "embers" or _same(near, c):  # coals of any heat may trade places
                c = near
            amount = grain * _texture(material, xd, yd, x, y, seed + 3)
            here = _brightness(c)
            for dx, dy, sign in ((-1, 0, 1), (0, -1, 1), (1, 0, -1), (0, 1, -1)):
                nx, ny = x + dx, y + dy
                if 0 <= nx < w and 0 <= ny < high:
                    other = big[nx, ny]
                    if _apart(other, big[x, y]) >= EDGE and (other[3] == 0 or _brightness(other) < here - 14):
                        amount += sign * edge
                        break
            out[x, y] = _shade(c, max(-0.4, min(0.4, round(amount * 24) / 24)))
    return img


def only_enlarged(img, tile):
    """Whether `img` is the 16 px `tile` with bigger pixels and nothing more."""
    k = img.width // tile.width
    img, tile = img.convert("RGBA"), tile.convert("RGBA")
    return img.tobytes() in (upscale(tile, k).tobytes(), tile.resize(img.size, 0).tobytes())


def refine_all(images, sources, size, material_of, rounded=lambda name: False):
    """`images` with every enlarged one refined. `sources` holds the same drawings at smaller sizes, finest first."""
    out = {}
    for name, img in images.items():
        source = next((s[name] for s in sources if name in s and (img.width < size or only_enlarged(img, s[name]))), None)
        out[name] = refine(source.convert("RGBA"), size, material_of(name), sum(map(ord, name)), rounded(name)) if source else img
    return out
