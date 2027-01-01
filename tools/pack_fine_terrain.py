"""Ground and wood above 16 px: the designs of `pack_terrain`, redrawn with more pixels.

The 16 px tiles stay the reference for color and layout. A finer tile keeps their large patches and
spends its extra pixels on shapes the small tile only hints at: clods, chips, blades, wood grain.
Colors still come from the ramps in flat steps, so every pixel stays a readable dot; nothing is
smoothed. Coordinates are design units (16 per tile) and every pattern wraps at the tile edge."""
import math

import pack_nature as nature
import pack_ore_clumps
from pack_fields import chip, fibres, lit, noise, tile  # noqa: F401 (also read from here by the other fine painters)
from pack_palette import RAMPS, TILE, blend, centered, even_wood, h, pick
from pack_terrain import ORES


def snow(size):
    """Fresh snow: soft shallow drifts and a few glints. The blue shade stays rare and small, or it repeats as a mark."""
    def color(xd, yd, x, y):
        v = 0.8 + centered(noise(xd, yd, 91, 4), 0.2) + centered(noise(xd, yd, 92, 1), 0.12) + centered(h(x, y, 93), 0.1)
        return RAMPS["snow"][4] if h(x, y, 94) > 0.985 else blend(RAMPS["snow"], round(min(1, v) * 14) / 14)
    return tile(size, color)


def cut_end(size, rind, colors, seed=55):
    """Sawn end: growth rings around the middle, one drying split, a ring of bark."""
    rind = even_wood(rind)

    def color(xd, yd, x, y):
        dx, dy = xd - 8, yd - 8
        square = max(abs(dx), abs(dy)) + centered(noise(xd, yd, seed + 2, 2), 0.5)
        if square > 6.9:
            return pick(rind, 0.5 + centered(h(x, y, seed), 0.5))
        if square > 6.5:
            return rind[0]
        ring = (math.hypot(dx, dy) * 0.6 + square * 0.4 + centered(noise(xd, yd, seed + 3, 4), 0.9)) * 0.8
        v = (0.74 if ring % 1 < 0.6 else 0.5) + centered(h(x, y, seed + 1), 0.12)
        if abs(dy - dx * 0.75) < 0.36 and dx > 0 and 2 < ring < 4.6:  # one drying split
            v -= 0.26
        return pick(colors, v)
    return tile(size, color)


def boards(size, colors, seed):
    """The four long boards of the small tile: one butt joint, fine seams, grain that bends around a knot."""
    colors = even_wood(colors)
    px, joint = TILE / size, int(h(1, 0, seed) * TILE)
    knots = ((12.4, 9.6),)

    def color(xd, yd, x, y):
        row, across = int(yd // 4), yd % 4
        if across >= 4 - max(px, 0.5):
            return blend(colors, 0.2)
        if row == 1 and joint <= xd < joint + max(px, 0.5):
            return blend(colors, 0.2)
        bend = 0.0
        for kx, ky in knots:
            if int(ky // 4) == row:
                d = math.hypot((xd - kx) * 0.6, yd - ky)
                if d < 0.42:
                    return blend(colors, 0.38)
                bend += math.copysign(max(0, 1.3 - d), yd - ky) * 0.55
        line = fibres(xd + row * 5, across - bend + row * 4, seed + 4)
        v = 0.52 + centered(h(row, 2, seed), 0.12) + centered(line, 0.26) + centered(h((x + row * 11) % size // (size // 4), y, seed + 1), 0.1)
        v += 0.1 if across < px else 0
        return blend(colors, round(v * 14) / 14)
    return tile(size, color)


def set_nuggets(base, colors, spots):
    """Nuggets with a lit facet and a shaded foot, set into the stone tile `base`. A spot is (x, y, shape)."""
    img, size = base.copy(), base.width
    for y in range(size):
        for x in range(size):
            xd, yd = (x + 0.5) * TILE / size, (y + 0.5) * TILE / size
            for sx, sy, shape in spots:
                dx, dy = (xd - sx + 8) % TILE - 8, (yd - sy + 8) % TILE - 8
                reach = abs(dx) * (0.8 + 0.4 * shape) + abs(dy) * (1.2 - 0.4 * shape) + 0.25 * max(abs(dx), abs(dy))
                if reach < 1.5:
                    light = lit(dx, dy, 1.6)
                    img.putpixel((x, y), colors[4 if light > 0.62 else 3 if light > 0.1 else 2 if light > -0.45 else 1])
                elif reach < 1.5 + 2 * TILE / size and dx + dy > 0:
                    img.putpixel((x, y), RAMPS["slate"][0])
    return img


def stone(size, seed=11):
    return nature.stone(size) if seed == 11 else nature.stone(size, seed)


def bark(size, colors, seed):
    return nature.bark(size, colors, seed)


def leaf_tile(size, colors, seed, gap=0.27):
    return nature.species(size, colors, seed)


def fine_tiles(size):
    ground = nature.ground(size)
    return {**ground, "snow": snow(size), "log_top": cut_end(size, nature.BARK, RAMPS["wood"]), "planks": boards(size, RAMPS["wood"], 61),
            **{"ore_" + name: pack_ore_clumps.ore(ground["stone"], name) for name in ORES}}
