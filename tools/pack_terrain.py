"""Procedural and pixel-clustered terrain, ore and wood tiles.
Classic 16x16 pixel-art block textures from shared ramps and compact patterns."""
import math

from PIL import Image

from pack_palette import RAMPS, TILE, blend, centered, even_wood, h, new_tile, pick, vnoise, vnoise_f

WARM_SPECK = (176, 138, 102, 255)
PEBBLE = (127, 114, 118, 255)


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


_STONE = _rows(
    "2333332212333222 2222221122222221 1122233333222112 2221112222222222 2222333333322221 3322222222221122 2211222222222222 2222122333332222",
    "1122222222222112 2222221122222222 3332222222222233 2222222221122222 2222211122222222 2222222222333221 1223333222222212 2222222112222222",
)
_RUBBLE = _rows(
    "0443320044320432 0322210432210321 0221100221100000 0000000000044332 4320443320032221 3210332210021100 0000022110000000 0443300000443320",
    "0322104430322210 0211003210211000 0000000000000443 3204443204430322 2103322103210211 0002211002100000 4320000000000432 3210443320430221",
)
_BASALT = _rows(
    "2333202333320232 2222102222210221 2221101122210111 1110002221100221 3332023333202332 2221022221102221 2211012221101221 0000022222102210",
    "2333202221102332 2222101111002221 1122102333202211 2221102222101111 2332022221102332 2221012221102221 1110001110001110 0000002221102220",
)
_DIRT = _rows(
    "2322122232212223 2212223221222212 1222221222223212 2232122225222222 2122322212222221 2222223222212322 3221222221222222 2122221223221222",
    "2222622222212232 2221223222222122 1232222122222221 2222221222322222 2222122223221222 2122322222212232 2212223221222212 2222222122222521",
)
_TURF = _rows(
    "2321233221322321 3222123422213222 2132232232212232 2221322123222132 3222223422232221 2123222232122232 2232122221223212 1222322222232122",
    "3422221322212322 2221232232222232 2232222221322212 2122321222342221 3221322322222122 2232212223222232 2122234222132221 2223222122223212",
)
_FRINGE_HEIGHT = (5, 4, 3, 4, 6, 5, 4, 3, 4, 5, 6, 5, 4, 3, 4, 5)
_SAND = _rows(
    "3444333223444332 3333322223333322 2233332222233322 2222222333222222 3322234443322344 3332223333222333 2222222333222223 2222222222222222",
    "3443322223444332 3333222223333322 2233322222233322 2222222332222222 3322234433222344 3332223333222333 2222222332222223 2222222222222222",
)
_GRAVEL = _rows(
    "4320087603204320 3210065002102100 0003200000000087 7602104320876065 6500003210765000 0043202100000321 0032100006500210 8700003205500004",
    "6504320100000003 0002100004320876 3200007603210650 2104326500000000 0003210003204320 6500000872103210 5503210650000008 0002100000432076",
)
_SNOW = _rows(
    "3333332233333333 3334333333333223 3333333333223333 2233333333333333 3333333433333333 3333333333333322 3332233333333333 3333333433333333",
    "3333333333332233 3322333333333333 3433333333333333 3333333332233333 3333332233333333 3333333333333433 3333333333333322 2233333333333333",
)
_LEAVES = _rows(
    "2343.2342..123.3 1232123210.23421 0120..012012321. ..2342..01201202 2342.2342..01231 1232012320234210 .012..012.12320. 32342.00..0120.2",
    "112321.2342..343 .012012321.12320 2342..0120..0123 1232023421.23421 0012.12320.12320 .123.0120.2342.. 23421.00..123212 0120.2342.0120.1",
)


def _one(rows, pal): return _art(rows, pal)
def basalt(): return _one(_BASALT, RAMPS["basalt"])
def rubble(): return _one(_RUBBLE, RAMPS["slate"])
def dirt(): return _one(_DIRT, list(RAMPS["soil"]) + [WARM_SPECK, PEBBLE])
def grass_top(): return _one(_TURF, RAMPS["gray_tint"])
def sand(): return _one(_SAND, RAMPS["sand"])
def gravel(): return _one(_GRAVEL, list(RAMPS["slate"]) + list(RAMPS["soil"][1:5]))
def snow(): return _one(_SNOW, list(RAMPS["snow"][:4]) + [(255, 255, 255, 255)])


def grass_side_overlay():
    """Undulating draped grass fringe with bright crest and dark under-lip shadow."""
    ramp = RAMPS["gray_tint"]

    def color(x, y):
        top = _FRINGE_HEIGHT[x]
        if y >= top:
            return None
        if y == top - 1:
            return ramp[0]
        if y == 0:
            return ramp[3 if _TURF[0][x] in "234" else 2]
        return ramp[int(_TURF[y][x])]
    return _tile(color)


def stone(seed=11):
    """Layered horizontal slate strata with soft beveled patches and crisp bedding cracks."""
    ox = 0 if seed == 11 else int(h(seed, 1, 17) * TILE)
    oy = 0 if seed == 11 else int(h(seed, 2, 19) * TILE)
    return _art(_STONE, RAMPS["slate"], (ox, oy))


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


BARK_RIBS = (0.48, 0.82, 0.64, 0.08, 0.44, 0.76, 0.58, 0.12)


def bark(colors, seed):
    """Organic vertical bark ridges with broken grooves and crisp pixel grain."""
    colors = even_wood(colors)

    def color(x, y):
        shift = 1 if vnoise(x, y, seed + 1, 4) > 0.62 else 0
        col = (x + shift) % 8
        rib = BARK_RIBS[col]
        crack = ((y + int(h(x // 2, 1, seed + 2) * 7)) % 7 == 0) and col in (0, 1, 4, 5)
        v = 0.16 if crack else 0.22 + rib * 0.72 + centered(h(x, y // 3, seed), 0.18)
        return blend(colors, v)
    return _tile(color)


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


def log_side():
    return bark(RAMPS["bark"], 51)


def log_top():
    return cut_end(RAMPS["bark"], RAMPS["wood"], 55)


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
    """Readable pixel-art leaf clusters with lit top-left faces and clean cutout gaps."""
    ox, oy = (0, 0) if seed == 71 else (int(h(seed, 1, 73) * TILE), int(h(seed, 2, 74) * TILE))
    if gap == 0.27 and shift == 0.0:
        return _art(_LEAVES, colors, (ox, oy))

    def color(x, y):
        ch = _LEAVES[(y + oy) % TILE][(x + ox) % TILE]
        if ch == "." and h(x, y, seed + 1) > (1.0 - gap) * 0.4:
            return None
        v = (0.5 if ch == "." else int(ch) / 4.0) + shift + centered(h(x, y, seed + 3), 0.16)
        return pick(colors, v)
    return _tile(color)


def leaves():
    """Neutral gray leaf clusters with transparent sky gaps, tinted by foliage colormap."""
    return leaf_tile(RAMPS["gray_tint"], 71)


ORES = {
    "coal": ("coal", 141, 0.42), "copper": ("copper", 151, 0.40),
    "tin": ("tin", 161, 0.40), "iron": ("iron", 171, 0.40),
    "lead": ("lead", 181, 0.40), "gold": ("gold", 191, 0.36),
    "zinc": ("zinc", 201, 0.40), "nickel": ("nickel", 211, 0.40),
    "sulfur": ("sulfur", 221, 0.44), "quartz": ("quartz", 231, 0.36),
}
# Unique organic vein clusters: tuple of (x, y, shade_idx) with 0=shadow, 1-2=mid, 3=lit, 4=glint.
_ORE_VEINS = {
    "coal": ((2,2,2),(3,2,3),(4,2,1),(2,3,1),(3,3,0),(9,4,2),(10,4,3),(11,4,2),(9,5,1),(10,5,0),(11,5,1),(4,9,3),(5,9,2),(6,9,1),(5,10,0),(6,10,0),(11,11,3),(12,11,2),(12,12,1),(13,12,0),(3,13,2),(4,13,3),(4,14,0)),
    "copper": ((2,3,4),(3,3,3),(4,4,2),(3,4,0),(10,2,3),(11,2,4),(11,3,2),(12,3,1),(10,3,0),(5,8,4),(6,8,3),(7,9,2),(6,9,1),(5,9,0),(11,10,3),(12,10,4),(12,11,2),(13,11,0),(3,12,3),(4,12,2),(4,13,0)),
    "tin": ((3,2,4),(4,2,3),(3,3,1),(9,3,3),(10,3,4),(9,4,2),(10,4,0),(13,6,4),(13,7,2),(14,7,0),(2,8,3),(3,8,2),(2,9,1),(3,9,0),(7,11,4),(8,11,3),(8,12,1),(12,12,3),(13,12,2),(13,13,0),(4,14,3),(5,14,0)),
    "iron": ((2,2,3),(3,2,4),(4,2,2),(3,3,1),(4,3,0),(10,3,4),(11,3,3),(11,4,2),(10,4,0),(6,7,3),(7,7,4),(8,7,2),(6,8,1),(7,8,0),(12,9,3),(13,9,2),(13,10,0),(2,11,4),(3,11,3),(3,12,1),(9,13,3),(10,13,2),(10,14,0)),
    "lead": ((3,2,3),(4,2,4),(5,3,2),(4,3,1),(3,3,0),(11,2,3),(12,2,2),(12,3,1),(11,4,0),(1,6,3),(2,6,4),(2,7,1),(8,8,3),(9,8,2),(10,9,1),(9,9,0),(12,11,4),(13,11,3),(13,12,1),(4,12,3),(5,12,2),(6,13,0)),
    "gold": ((3,3,4),(4,3,3),(4,4,2),(3,4,0),(10,2,4),(11,2,3),(11,3,1),(12,3,0),(7,7,4),(8,7,3),(8,8,2),(7,8,0),(11,9,4),(12,9,3),(12,10,1),(2,11,4),(3,11,3),(3,12,0),(8,13,4),(9,13,2),(9,14,0)),
    "zinc": ((2,2,4),(3,3,3),(4,3,2),(3,4,0),(11,2,4),(11,3,3),(12,3,2),(12,4,0),(6,5,3),(7,5,4),(7,6,1),(1,9,4),(2,9,3),(2,10,0),(9,10,3),(10,10,4),(10,11,2),(11,11,0),(5,13,4),(6,13,3),(6,14,0)),
    "nickel": ((3,2,3),(4,2,4),(4,3,1),(10,2,3),(11,3,4),(11,4,0),(1,5,3),(2,5,2),(2,6,0),(7,6,4),(8,6,3),(7,7,2),(8,7,0),(13,8,3),(14,8,2),(14,9,0),(4,10,4),(5,10,3),(5,11,0),(10,12,4),(11,12,2),(11,13,0)),
    "sulfur": ((2,3,4),(3,3,3),(3,4,2),(4,4,0),(9,2,4),(10,2,3),(11,2,2),(10,3,1),(9,3,0),(5,7,4),(6,7,3),(7,7,2),(6,8,0),(12,7,3),(13,7,4),(13,8,1),(1,11,4),(2,11,3),(2,12,0),(9,11,4),(10,11,3),(10,12,1),(11,12,0)),
    "quartz": ((3,1,4),(3,2,3),(4,2,2),(2,2,0),(11,2,4),(10,3,3),(11,3,4),(12,3,1),(6,6,4),(6,7,3),(7,7,2),(5,7,0),(13,8,4),(13,9,3),(14,9,0),(3,10,4),(2,11,3),(3,11,2),(4,11,0),(9,12,4),(10,12,3),(10,13,0)),
}


def ore(name):
    """Unique organic vein layout embedded directly on stone(); non-ore pixels match stone()."""
    ramp_name = ORES[name][0]
    ramp = RAMPS[ramp_name]
    img = stone(seed=11)
    for x, y, shade in _ORE_VEINS[name]:
        img.putpixel((x, y), ramp[shade])
    return img


def storage(ramp_name, seed, lift=0):
    """Crisp beveled storage block with framed rim, corner rivets, and brushed/faceted face."""
    ramp = RAMPS[ramp_name]

    def color(x, y):
        if x in (0, TILE - 1) or y in (0, TILE - 1):
            return ramp[1 + lift] if (x in (0, TILE - 1) and y in (0, TILE - 1)) else ramp[0]
        if (x in (2, 13)) and (y in (2, 13)):
            return ramp[min(4, 3 + lift)]
        if x == 1 or y == 1:
            return ramp[min(4, 3 + lift)]
        if x == TILE - 2 or y == TILE - 2:
            return ramp[min(4, 1 + lift)]
        if lift:
            band = 1 if (x + y) % 9 in (0, 1) else 0
            mark = h((x + int(h(y, 3, seed) * 4)) // 5, y, seed)
            return ramp[min(4, 2 + lift + (1 if band else 0) - (1 if mark < 0.2 else 0))]
        facet = ((x // 3 + y // 3 + seed) % 3)
        return ramp[1 if facet == 0 else 2 if facet == 1 else 3]
    return _tile(color)


def terrain_tiles():
    tiles = {
        "stone": stone(), "basalt": basalt(), "rubble": rubble(), "dirt": dirt(),
        "grass_top": grass_top(), "grass_side_overlay": grass_side_overlay(),
        "sand": sand(), "gravel": gravel(), "snow": snow(),
        "log_side": log_side(), "log_top": log_top(), "planks": planks(),
        "leaves": leaves(),
    }
    for name in ORES:
        tiles["ore_" + name] = ore(name)
    for name, ramp, seed, lift in (("copper", "copper", 241, 1), ("iron", "tin", 251, 1), ("coal", "coal", 261, 0)):
        tiles[name + "_block"] = storage(ramp, seed, lift)
    return tiles
