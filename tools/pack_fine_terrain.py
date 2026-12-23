"""Ground and wood above 16 px: the designs of `pack_terrain`, redrawn with more pixels.

The 16 px tiles stay the reference for color and layout. A finer tile keeps their large patches and
spends its extra pixels on shapes the small tile only hints at: clods, chips, blades, wood grain.
Colors still come from the ramps in flat steps, so every pixel stays a readable dot; nothing is
smoothed. Coordinates are design units (16 per tile) and every pattern wraps at the tile edge."""
import math

from PIL import Image

from pack_palette import RAMPS, TILE, blend, centered, even_wood, h, leaning, pick
from pack_terrain import BARK_RIBS, ORES, PEBBLE

STONELET = (104, 90, 88, 255)  # the shaded half of a pebble in soil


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


def stone(size, seed=11):
    """Slate split into flat flakes, each in one tone with a lit upper edge and a dark lower one, and a few
    specks. Most flakes share the middle tone, or the same dark one would dot every wall."""
    px = TILE / size

    def color(xd, yd, x, y):
        wx, wy = xd + noise(xd, yd, seed + 6, 2) * 1.6, yd + noise(xd, yd, seed + 7, 2) * 0.9
        tone, dx, dy, gap = chip(wx, wy, seed + 8, 16 / 5, 2)
        small, sx, sy, crack = chip(wx, wy, seed + 9, 16 / 9, 1.5)
        v = 0.49 + centered(tone, 0.26) + centered(small, 0.3)
        if gap < 1.2 * px:
            v += 0.2 if lit(dx, dy, 1) > 0.15 else -0.2
        elif crack < px:
            v += 0.1 if lit(sx, sy, 1) > 0.15 else -0.1
        speck = h(x, y, seed + 1)
        return pick(RAMPS["slate"], 0.16 + v * 0.72 + (0.16 if speck > 0.965 else -0.16 if speck < 0.045 else 0))
    return tile(size, color)


def _pebbles(xd, yd, seed, share):
    """The pebble under a spot as a light value from 0 to 1, or None."""
    tone, dx, dy, _ = chip(xd, yd, seed, 4)
    radius = 0.55 + tone * 4 % 0.5
    if tone < share and dx * dx * 0.7 + dy * dy < radius * radius:
        return 0.5 + 0.5 * lit(dx, dy, 1.6 * radius)
    return None


def dirt(size):
    def color(xd, yd, x, y):
        pebble = _pebbles(xd, yd, 31, 0.15)
        if pebble is not None:
            return blend([RAMPS["soil"][1], STONELET, PEBBLE], round(pebble * 3) / 3)
        tone, dx, dy, gap = chip(xd, yd, 23, 1.6)
        v = 0.5 + centered(noise(xd, yd, 21, 2), 0.5) + centered(tone, 0.34) + centered(h(x, y, 22), 0.2)
        v += 0.14 * lit(dx, dy, 1.2) - (0.1 if gap < 0.2 else 0)
        return pick(RAMPS["soil"], 0.22 + 0.6 * v)
    return tile(size, color)


def _turf(xd, yd, x, y, size):
    """Short blades seen from above: each column of blades starts at its own height, dark at the root and light at the tip."""
    k = size // TILE
    column = x // max(1, k // 2)
    columns = size // max(1, k // 2)
    length = 2.0
    start = h(column % columns, 0, 11) * length
    blade = math.floor((yd + start) / length) % round(TILE / length)
    along = ((yd + start) / length) % 1  # 0 at the tip
    tone = h(column, blade, 12)
    v = 0.5 + centered(noise(xd, yd, 5, 2), 0.5) + centered(noise(xd, yd, 8, 4), 0.2) + centered(tone, 0.34) + centered(0.5 - along, 0.3) + centered(h(x, y, 6), 0.12)
    return leaning(pick(RAMPS["gray_tint"], 0.12 + v * 0.8), noise(xd, yd, 7, 4))


def grass_top(size):
    return tile(size, lambda xd, yd, x, y: _turf(xd, yd, x, y, size))


def grass_side_overlay(size):
    k = size // TILE

    def color(xd, yd, x, y):
        column = x // max(1, k // 2)
        fringe = 3 + h(int(xd), 1, 9) * 2.4 + h(column, 1, 10) * 1.6
        if yd >= fringe:
            return None
        c = _turf(xd, yd, x, y, size)
        shade = 0.8 if yd > fringe - 0.8 else 1
        return tuple(int(v * shade) for v in c[:3]) + (255,)
    return tile(size, color)


def sand(size):
    def color(xd, yd, x, y):
        ripple = math.sin((yd + noise(xd, yd, 64, 8) * 5 + noise(xd, yd, 65, 4) * 1.5) * math.tau / 4)
        v = 0.55 + centered(noise(xd, yd, 61, 4), 0.26) + centered(noise(xd, yd, 62, 1), 0.2) + centered(h(x, y, 63), 0.24) + 0.07 * ripple
        return pick(RAMPS["sand"], v)
    return tile(size, color)


def gravel(size):
    """Packed stones of slate and soil, each lit on its upper left."""
    def color(xd, yd, x, y):
        tone, dx, dy, gap = chip(xd, yd, 71, 2.6)
        colors = RAMPS["soil" if tone > 0.62 else "slate"]
        if gap < 0.3:
            return RAMPS["slate"][0]
        v = 0.42 + centered(tone * 7 % 1, 0.4) + 0.24 * lit(dx, dy, 1.8) + centered(h(x, y, 72), 0.12)
        return pick(colors, 0.2 + 0.8 * v)
    return tile(size, color)


def snow(size):
    """Fresh snow: soft shallow drifts and a few glints. The blue shade stays rare and small, or it repeats as a mark."""
    def color(xd, yd, x, y):
        v = 0.8 + centered(noise(xd, yd, 91, 4), 0.2) + centered(noise(xd, yd, 92, 1), 0.12) + centered(h(x, y, 93), 0.1)
        return RAMPS["snow"][4] if h(x, y, 94) > 0.985 else blend(RAMPS["snow"], round(min(1, v) * 14) / 14)
    return tile(size, color)


def bark(size, colors, seed):
    """Upright ribs in the rhythm of the small tile; long plates break off between the grooves."""
    colors = even_wood(colors)

    def color(xd, yd, x, y):
        shifted = xd + (noise(xd, yd, seed + 1, 4) - 0.5) * 1.8
        i, f = math.floor(shifted), shifted - math.floor(shifted)
        rib = BARK_RIBS[i % 8] * (1 - f) + BARK_RIBS[(i + 1) % 8] * f
        plate = math.floor((yd + h(i // 2 % 8, 0, seed + 2) * 5) / 5.34)
        v = 0.3 + rib * 0.6 + centered(h(i // 2 % 8, plate % 3, seed + 3), 0.16)
        v += centered(h(x, round(yd * 1.5) // 3, seed), 0.2)  # fine upright fibres
        if (yd + h(i // 2 % 8, 0, seed + 2) * 5) % 5.34 < TILE / size and rib > 0.4:
            v -= 0.18
        return blend(colors, round(v * 9) / 9)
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


def leaf_tile(size, colors, seed, gap=0.27):
    """Three layers of pointed leaves, the upper ones lighter; the background stays clear between bunches."""
    n, leaves = 8, []
    for layer in range(3):
        for cy in range(n):
            for cx in range(n):
                salt = seed + 20 * layer
                if noise(cx * 2 + 1, cy * 2 + 1, seed, 4) * 0.5 + h(cx, cy, salt) * 0.5 < gap + 0.02 + 0.12 * layer:
                    continue
                angle = (h(cx, cy, salt + 1) * 1.6 + 0.35) * math.pi / 2  # tips hang down
                leaves.append((layer, (cx + h(cx, cy, salt + 2)) * 2, (cy + h(cx, cy, salt + 3)) * 2, math.cos(angle), math.sin(angle), h(cx, cy, salt + 4)))

    def color(xd, yd, x, y):
        for layer, lx, ly, ux, uy, tone in reversed(leaves):
            dx, dy = (xd - lx + 8) % TILE - 8, (yd - ly + 8) % TILE - 8
            along, side = (dx * ux + dy * uy) / 1.55, (dy * ux - dx * uy) / 0.85
            width = 1 - along * along * (1.1 if along > 0 else 0.8)
            if abs(along) >= 1 or abs(side) >= width:
                continue
            v = 0.24 + 0.19 * layer + centered(tone, 0.3) + (0.09 if side < 0 else -0.09)
            if abs(side) > width - 1.3 * TILE / size / 0.85 and side > 0:
                v -= 0.14
            return pick(colors, v)
        return None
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


def ore(base, name, spec):
    ramp_name, seed, density = spec
    spots = [((cx + int(h(cx, cy, seed + 3) * 3) + 1), (cy + int(h(cx, cy, seed + 4) * 3) + 1), h(cx, cy, seed + 5))
             for cy in range(2, TILE, 5) for cx in range(2, TILE, 5) if h(cx, cy, seed) < density + 0.2]
    return set_nuggets(base, RAMPS[ramp_name], spots)


def fine_tiles(size):
    rock = stone(size)
    return {"stone": rock, "dirt": dirt(size), "grass_top": grass_top(size), "grass_side_overlay": grass_side_overlay(size),
            "sand": sand(size), "gravel": gravel(size), "snow": snow(size), "log_side": bark(size, RAMPS["bark"], 51), "log_top": cut_end(size, RAMPS["bark"], RAMPS["wood"]),
            "planks": boards(size, RAMPS["wood"], 61), "leaves": leaf_tile(size, RAMPS["gray_tint"], 71),
            **{"ore_" + name: ore(rock, name, spec) for name, spec in ORES.items()}}
