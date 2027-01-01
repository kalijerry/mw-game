"""Procedural and pixel-clustered terrain, ore and wood tiles.
Classic 16x16 pixel-art block textures from shared ramps and compact patterns."""
import math

from PIL import Image

import pack_nature as nature
import pack_ore_clumps
from pack_palette import RAMPS, TILE, blend, centered, even_wood, h, new_tile, pick, vnoise, vnoise_f

WARM_SPECK = (176, 138, 102, 255)


def _tile(color):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            c = color(x, y)
            if c:
                img.putpixel((x, y), c)
    return img


def _art(rows, pal, shift=(0, 0)):
    """Render 16x16 char rows using a dict/string palette; '.' stays clear."""
    ox, oy = shift
    return _tile(lambda x, y: None if (ch := rows[(y + oy) % TILE][(x + ox) % TILE]) == "." else pal[int(ch)])


def _rows(*chunks):
    return [r for c in chunks for r in c.split()]


_RUBBLE = _rows(
    "0443320044320432 0322210432210321 0221100221100000 0000000000044332 4320443320032221 3210332210021100 0000022110000000 0443300000443320",
    "0322104430322210 0211003210211000 0000000000000443 3204443204430322 2103322103210211 0002211002100000 4320000000000432 3210443320430221",
)
_BASALT = _rows(
    "2333202333320232 2222102222210221 2221101122210111 1110002221100221 3332023333202332 2221022221102221 2211012221101221 0000022222102210",
    "2333202221102332 2222101111002221 1122102333202211 2221102222101111 2332022221102332 2221012221102221 1110001110001110 0000002221102220",
)
_SNOW = _rows(
    "3333332233333333 3334333333333223 3333333333223333 2233333333333333 3333333433333333 3333333333333322 3332233333333333 3333333433333333",
    "3333333333332233 3322333333333333 3433333333333333 3333333332233333 3333332233333333 3333333333333433 3333333333333322 2233333333333333",
)
def _one(rows, pal): return _art(rows, pal)
def basalt(): return _one(_BASALT, RAMPS["basalt"])
def rubble(): return _one(_RUBBLE, RAMPS["slate"])
def dirt(): return nature.dirt(TILE)
def sand(): return nature.sand(TILE)
def snow(): return _one(_SNOW, list(RAMPS["snow"][:4]) + [(255, 255, 255, 255)])


def stone(seed=11):
    """The plain rock every ore sits in; another `seed` gives another layout."""
    return nature.stone(TILE) if seed == 11 else nature.stone(TILE, seed)


def red_sand_ramp():
    return [(min(255, int(c[0] * 0.95 + 10)), int(c[1] * 0.68), int(c[2] * 0.62), 255) for c in RAMPS["sand"]]


def water_frames(frames=4, size=TILE):
    """Crisp translucent blue-turquoise rippled water strip; alpha strictly in 140..185."""
    img = new_tile(size * frames) if size == TILE else Image.new("RGBA", (size, size * frames), (0, 0, 0, 0))
    k = TILE / size
    crest_rgb = (132, 208, 232)
    for f in range(frames):
        phase = (f * TILE) / frames
        for y in range(size):
            for x in range(size):
                xd, yd = (x + 0.5) * k - 0.5, (y + 0.5) * k - 0.5
                sx, sy = (xd + phase) % TILE, (yd + phase * 0.5) % TILE
                wave = 0.5 + 0.5 * math.sin((sy * 0.785398) + 0.8 * math.sin(sx * 0.392699))
                rip = vnoise_f(sx, sy, 92, 4)
                val = 0.58 * wave + 0.42 * rip
                r, g, b, _ = crest_rgb + (255,) if val > 0.82 else pick(RAMPS["water"], 0.22 + 0.78 * val)
                img.putpixel((x, f * size + y), (r, g, b, 148 + int(32 * min(1.0, val))))
    return img


def bark(colors, seed):
    return nature.bark(TILE, colors, seed)


def cut_end(rind, colors, seed):
    """Concentric rounded growth rings, subtle drying split, and rugged outer bark rim."""
    rind = even_wood(rind)

    def color(x, y):
        dx, dy = x - 7.5, y - 7.5
        dist = math.hypot(dx, dy) + centered(vnoise(x, y, seed + 2, 4), 0.9)
        if dist > 6.9 or max(abs(dx), abs(dy)) > 7.1:
            return pick(rind, 0.32 + centered(h(x, y, seed), 0.6))
        if dist > 6.1:
            return rind[0]
        if dx > 0 and abs(dy - dx * 0.6) < 0.55 and 1.8 < dist < 5.0:
            return colors[0]
        if dist < 1.35:
            return colors[1]
        ring = int(dist * 1.15)
        return pick(colors, (0.78 if ring % 2 == 0 else 0.46) + centered(h(x, y, seed + 1), 0.12))
    return _tile(color)


def log_top():
    return cut_end(nature.BARK, RAMPS["wood"], 55)


def plank_color(colors, x, y, seed):
    """Four horizontal boards with dark grooves, lit top bevel, staggered end joints, and wood grain."""
    colors = even_wood(colors)
    row, ry = y // 4, y % 4
    joint = (3 + row * 5 + int(h(row, 0, seed) * 3)) % TILE
    if ry == 3 or x == joint:
        return blend(colors, 0.15)
    base = 0.54 + centered(h(row, 2, seed), 0.14) + (0.14 if ry == 0 else -0.06 if ry == 2 else 0.0)
    grain = centered(h((x + row * 5) % TILE // 4, y, seed + 1), 0.16)
    return blend(colors, base + grain)


def boards(colors, seed):
    return _tile(lambda x, y: plank_color(colors, x, y, seed))


def planks():
    return boards(RAMPS["wood"], 61)


def leaf_tile(colors, seed, gap=0.27, shift=0.0):
    return nature.species(TILE, colors, seed)


ORES = {
    "coal": ("coal", 141, 0.42), "copper": ("copper", 151, 0.40),
    "tin": ("tin", 161, 0.40), "iron": ("iron", 171, 0.40),
    "lead": ("lead", 181, 0.40), "gold": ("gold", 191, 0.36),
    "zinc": ("zinc", 201, 0.40), "nickel": ("nickel", 211, 0.40),
    "sulfur": ("sulfur", 221, 0.44), "quartz": ("quartz", 231, 0.36),
}
def ore(name):
    """矿点画在 stone() 上，矿以外的像素与石头一致。"""
    return pack_ore_clumps.ore(stone(seed=11), name)


def storage(ramp_name, seed, lift=0):
    """A block of stored material. Metals (`lift`) are a clean framed plate with a sunk panel and four
    rivets (docs/guides/art-style.md); coal stays a face of lumps."""
    ramp = RAMPS[ramp_name]

    def color(x, y):
        corner = x in (0, TILE - 1) and y in (0, TILE - 1)
        if x in (0, TILE - 1) or y in (0, TILE - 1):
            return ramp[1 + lift] if corner else ramp[0]
        if x == 1 or y == 1:
            return ramp[min(4, 3 + lift)]
        if x == TILE - 2 or y == TILE - 2:
            return ramp[min(4, 1 + lift)]
        if not lift:
            if x in (2, 13) and y in (2, 13):
                return ramp[3]
            facet = (x // 3 + y // 3 + seed) % 3
            return ramp[1 if facet == 0 else 2 if facet == 1 else 3]
        if x in (3, 12) and y in (3, 12):
            return ramp[1]  # rivets
        if 5 <= x < 11 and 5 <= y < 11:  # the sunk panel: shaded above and left, lit below and right
            return ramp[2] if x == 5 or y == 5 else ramp[4] if x == 10 or y == 10 else ramp[3]
        return ramp[3]
    return _tile(color)


def terrain_tiles():
    tiles = {
        **nature.ground(TILE), "basalt": basalt(), "rubble": rubble(), "snow": snow(),
        "log_top": log_top(), "planks": planks(),
    }
    for name in ORES:
        tiles["ore_" + name] = ore(name)
    for name, ramp, seed, lift in (("copper", "copper", 241, 1), ("iron", "tin", 251, 1), ("coal", "coal", 261, 0)):
        tiles[name + "_block"] = storage(ramp, seed, lift)
    return tiles
