"""Open ground that covers whole plains: river sand, needles, shingle, bog, dry steppe and stony turf, at every size.

One such tile repeats hundreds of times in view, so a mark that stands out turns into a grid. Large
patches stay faint here, dark and light marks are small and spread evenly over the tile, and nothing
runs along the pixel axes. Patterns wrap at the tile edge; coordinates are design units, 16 per tile."""
import math
from functools import lru_cache

from pack_fine_terrain import fibres, lit, noise, tile
from pack_nature import BARK, STONE, sand, turf
from pack_palette import RAMPS, TILE, centered, h, mixed, pick, ramp

STRAW = ramp("#8b7c52", "#9b8c5e", "#ab9c6b", "#baab79", "#c8ba8a")
MOSSY = ramp("#36483c", "#425647", "#506653", "#60775f", "#738a6e")
NEEDLE = ramp("#3a4a3b", "#435444", "#4d5f4d", "#586b56", "#647761")  # the floor of a conifer forest
HEATH = ramp("#566a4a", "#627755", "#6f8460", "#7d926c", "#8c9f7a")
SHINGLE = ramp("#5c5b63", "#74737a", "#8c8b91", "#a4a3a7", "#bcbbbd")
WARM = ramp("#5f5a5a", "#787170", "#918885", "#a9a09b", "#c0b8b2")  # some pebbles are of a browner rock
BOG = mixed(RAMPS["water"][0], MOSSY[1], 0.45)


def _apart(a, b):
    """Offset from b to a, the short way round the tile."""
    return (a - b + TILE / 2) % TILE - TILE / 2


@lru_cache(maxsize=None)
def scatter(seed, sizes, spread):
    """Points as (x, y, radius, tone, kind), largest first, no two closer than `spread` times both radii.
    `sizes` lists (radius, tries). A tone leans away from those of the stones around it: light and dark
    ones alternate, and seen from afar the tile is one even color."""
    out = []
    for step, (radius, tries) in enumerate(sizes):
        for i in range(tries):
            x, y = h(i, step, seed) * TILE, h(i, step, seed + 1) * TILE
            if all(math.hypot(_apart(x, px), _apart(y, py)) >= spread * (radius + r) for px, py, r, *_ in out):
                pull = [(r * r / math.hypot(_apart(x, px), _apart(y, py)) ** 2, tone) for px, py, r, tone, _ in out]
                around = sum(w * tone for w, tone in pull) / sum(w for w, _ in pull) if pull else 0.5
                out.append((x, y, radius, max(0.0, min(1.0, 1 - around + (h(i, step, seed + 2) - 0.5) * 0.7)), h(i, step, seed + 3)))
    return out


def nearest(xd, yd, points):
    """The stone over a spot: (x offset, y offset, radius, tone, kind, reach), with reach 1 at its rim."""
    found = min(points, key=lambda p: math.hypot(_apart(xd, p[0]), _apart(yd, p[1])) / p[2])
    dx, dy = _apart(xd, found[0]), _apart(yd, found[1])
    return dx, dy, *found[2:], math.hypot(dx, dy) / found[2]


def shingle(size):
    """Worn pebbles from a thumb to a fist wide, packed in fine grit, each lit on its upper left."""
    stones = scatter(607, ((2.0, 10), (1.6, 50), (1.2, 200), (0.8, 500)), 0.86)

    def color(xd, yd, x, y):
        wx, wy = xd + (noise(xd, yd, 621, 2) - 0.5) * 0.9, yd + (noise(xd, yd, 622, 2) - 0.5) * 0.9
        dx, dy, radius, tone, kind, reach = nearest(wx, wy, stones)
        grain = centered(h(x, y, 623), 0.12)
        if reach > 1.06:
            return pick(SHINGLE, 0.24 + grain * 1.6)
        v = 0.5 + centered(tone, 0.34) + 0.2 * lit(dx, dy, 1.5 * radius) * min(1, reach + 0.3) + grain
        return pick(WARM if kind > 0.76 else SHINGLE, v)
    return tile(size, color)


def bog(size):
    """Wet moss with many small dark pools."""
    pools = scatter(605, ((1.5, 12), (1.0, 40)), 1.5)

    def color(xd, yd, x, y):
        wx, wy = xd + (noise(xd, yd, 625, 2) - 0.5) * 1.6, yd + (noise(xd, yd, 626, 2) - 0.5) * 1.6
        reach = nearest(wx, wy, pools)[-1]
        if reach < 0.8:
            return mixed(BOG, RAMPS["water"][1], 0.35 * h(x, y, 627))
        v = 0.5 + centered(noise(xd, yd, 628, 1), 0.34) + centered(noise(xd, yd, 629, 2), 0.24) + centered(h(x, y, 630), 0.24)
        return pick(MOSSY, v - (0.14 if reach < 1.1 else 0))
    return tile(size, color)


def steppe(size):
    """Dry grass pressed flat in two crossing directions."""
    thick = max(0.5, TILE / size)

    def color(xd, yd, x, y):
        a, b = fibres(xd + yd, yd - xd, 611, thick, 4), fibres(yd - xd, xd + yd, 612, thick, 4)
        v = 0.52 + centered(max(a, b), 0.6) - 0.1 + centered(noise(xd, yd, 613, 2), 0.14) + centered(h(x, y, 614), 0.2)
        return pick(STRAW, v)
    return tile(size, color)


def highland(size):
    """Short turf with chips of the rock below."""
    chips = scatter(602, ((0.8, 9), (0.5, 14)), 2.2)

    def color(xd, yd, x, y):
        dx, dy, radius, _, _, reach = nearest(xd, yd, chips)
        if reach < 1:
            return STONE[3 if lit(dx, dy, radius) > 0 else 2]
        v = 0.44 + centered(noise(xd, yd, 601, 1), 0.26) + centered(noise(xd, yd, 603, 2), 0.2) + centered(h(x, y, 604), 0.3)
        return pick(HEATH, v)
    return tile(size, color)


def strewn(img, marks):
    """Lays small marks over a tile: each is a color and the 16 px cells it covers."""
    k = img.width // TILE
    for color, cells in marks:
        for x, y in cells:
            img.paste(color, (x * k, y * k, (x + 1) * k, (y + 1) * k))
    return img


def riverbank(size):
    """The sand of the beach with a little washed-up green and a few pebbles."""
    green, rock = RAMPS["herb"], STONE
    return strewn(sand(size, seed=105), ((green[2], ((3, 5), (4, 5), (10, 12))), (green[3], ((3, 4), (11, 12))),
                                         (rock[3], ((12, 4), (13, 4), (5, 11))), (rock[1], ((12, 5), (13, 5), (5, 12)))))


def boreal(size):
    """Dark turf under conifers with fallen needles."""
    return strewn(turf(size, NEEDLE, 230), ((BARK[3], ((2, 2), (3, 2), (12, 9), (12, 10), (7, 13), (8, 13))), (BARK[2], ((8, 5), (9, 5), (4, 9)))))


def flats(size):
    """The tiles by name."""
    return {"biome_surface_" + name: draw(size) for name, draw in
            (("riverbank", riverbank), ("boreal", boreal), ("gravel_flat", shingle), ("wetland", bog), ("dry_steppe", steppe), ("highland", highland))}
