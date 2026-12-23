"""Native-land world content: seven biome surfaces, birch/pine/steam-forest trees,
loam topsoil, a shrub, a crystal seed and a planter bed. Block names match
`docs/design/world/content.md`. Surfaces are untinted, with clearly different top
faces; their sides reuse the dirt texture. Deterministic pixel art on the 16 px tile."""
from pack_palette import RAMPS, TILE, blend, centered, fbm, h, new_tile, pick, ramp, vnoise

SURFACES = ("highland", "riverbank", "wetland", "gravel_flat", "snow_ridge", "dry_steppe", "boreal")
TREES = ("birch", "pine", "steam")
BIRCH = ramp("#5a5560", "#8a8590", "#c4c0c4", "#e4e2e0", "#f6f4f0")
PINE = ramp("#2a1c1e", "#44281f", "#63392a", "#82503a", "#a06c4c")
STEAM = ramp("#2a3a40", "#3d5560", "#587480", "#7e9aa4", "#b0c8ce")
STRAW = ramp("#6e5a2a", "#8f7838", "#b09a4a", "#cdb860", "#e6d484")
MOSSY = ramp("#16322c", "#244a3e", "#34664c", "#4c8458", "#74a870")
NEEDLE = ramp("#1a2c26", "#263f35", "#35523f", "#4a6a4a", "#6a8a5a")
GRAVEL = ramp("#4a4c58", "#666874", "#868892", "#a4a6ae", "#c4c6cc")


def _put(img, x, y, color):
    img.putpixel((x % TILE, y % TILE), color)


def _stamp(img, x, y, pattern, palette):
    for dx, dy, tone in pattern:
        _put(img, x + dx, y + dy, palette[tone])


def _tuft(img, x, y, colors, tall=False):
    _put(img, x, y, colors[1])
    _put(img, x - 1, y - 1, colors[3])
    _put(img, x + 1, y - 1, colors[2])
    if tall:
        _put(img, x, y - 2, colors[4])


def _pebble(img, x, y, colors):
    _stamp(img, x, y, ((0, 0, 4), (1, 0, 3), (0, 1, 2), (1, 1, 1)), colors)


def _shingle_tile(colors, seed):
    pts = [(int(gx * 5.3 + h(gx, gy, seed) * 3.1), int(gy * 5.3 + h(gx, gy, seed + 1) * 3.1), h(gx, gy, seed + 2))
           for gy in range(3) for gx in range(3)]
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            near = sorted((((x - px + 8) % TILE - 8) ** 2 + ((y - py + 8) % TILE - 8) ** 2, tone, py) for px, py, tone in pts)
            if near[1][0] - near[0][0] < 5:
                img.putpixel((x, y), colors[0])
            else:
                dy = (y - near[0][2] + 8) % TILE - 8
                lift = 0.16 if dy < 0 else -0.10 if dy > 1 else 0.0
                img.putpixel((x, y), pick(colors, 0.42 + near[0][1] * 0.36 + lift + centered(h(x, y, seed + 3), 0.14)))
    return img


def surface_tiles():
    hl, rb, wl, sr, ds, bo = (new_tile() for _ in range(6))
    for y in range(TILE):
        for x in range(TILE):
            tv = 0.46 + centered(vnoise(x, y, 601, 4), 0.36) + centered(vnoise(x, y, 602, 2), 0.30)
            hl.putpixel((x, y), pick(RAMPS["leaf"], tv + centered(h(x, y, 603), 0.14)))
            rip = 0.09 if (y + int(vnoise(x, y, 604, 4) * 2)) % 4 == 0 else -0.05 if y % 4 == 2 else 0.0
            rb.putpixel((x, y), pick(RAMPS["sand"], 0.56 + rip + centered(vnoise(x, y, 605, 4), 0.26) + centered(h(x, y, 606), 0.14)))
            pud = fbm(x, y, 607)
            wl.putpixel((x, y), (RAMPS["water"][3] if pud > 0.24 else RAMPS["water"][1 + (x + y) % 2]) if pud < 0.30
                        else pick(MOSSY, 0.35 + (pud - 0.30) * 0.95 + centered(h(x, y, 608), 0.18)))
            drift = (x + y * 2 + int(vnoise(x, y, 609, 4) * 2.2)) % 8
            sv = 0.72 + (0.14 if drift < 2 else -0.22 if drift == 4 else -0.08 if drift == 5 else 0.0)
            sr.putpixel((x, y), RAMPS["snow"][4] if h(x, y, 610) > 0.96 else pick(RAMPS["snow"], sv + centered(h(x, y, 611), 0.1)))
            ds.putpixel((x, y), pick(STRAW, 0.44 + centered(vnoise(x, y, 612, 4), 0.38) + centered(vnoise(x, y, 613, 2), 0.24) + centered(h(x, y, 614), 0.14)))
            bo.putpixel((x, y), pick(NEEDLE, 0.40 + centered(vnoise(x, y, 615, 4), 0.36) + centered(vnoise(x, y, 616, 2), 0.26) + centered(h(x, y, 617), 0.16)))
    for x, y in ((3, 4), (11, 10), (7, 14)):
        _pebble(hl, x, y, RAMPS["slate"])
    for x, y in ((2, 3), (9, 8), (13, 13)):
        _tuft(hl, x, y, RAMPS["leaf"], tall=True)
    for x, y in ((3, 5), (10, 12)):
        _tuft(rb, x, y, RAMPS["leaf"])
    for x, y in ((12, 4), (5, 11), (1, 14)):
        _pebble(rb, x, y, GRAVEL)
    for x, y in ((3, 3), (9, 6), (13, 11), (5, 13)):
        _tuft(ds, x, y, STRAW, tall=True)
    for x, y in ((2, 2), (8, 5), (12, 9), (4, 12), (10, 14)):
        _stamp(bo, x, y, ((0, 0, 3), (1, 0, 4), (2, 1, 2)), RAMPS["bark"])
    _stamp(bo, 6, 10, ((0, 0, 2), (1, 1, 3)), RAMPS["wood"])
    _stamp(bo, 13, 3, ((0, 1, 3), (1, 0, 2)), RAMPS["wood"])
    return {f"biome_surface_{n}": t for n, t in zip(SURFACES, (hl, rb, wl, _shingle_tile(GRAVEL, 618), sr, ds, bo))}


def _birch_side(seed):
    """Creamy white papery birch bark with clean horizontal lenticel dashes."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            edge = -0.04 if x in (0, 15) else 0.04 if 5 <= x <= 10 else 0.0
            grain = centered(vnoise(x, y, seed, 4), 0.16) + centered(h(x // 2, y, seed + 1), 0.12)
            img.putpixel((x, y), blend(BIRCH, 0.78 + edge + grain))
    for x, y, width, thick in ((2, 2, 4, False), (10, 4, 5, True), (5, 7, 3, False),
                               (12, 9, 4, False), (1, 11, 5, True), (8, 14, 4, False)):
        for dx in range(width):
            _put(img, x + dx, y, BIRCH[1] if dx in (0, width - 1) else BIRCH[0])
            if thick and dx not in (0, width - 1):
                _put(img, x + dx, y + 1, BIRCH[0] if dx == 1 else BIRCH[1])
        _put(img, x - 1, y, BIRCH[2])
    for x, y in ((7, 1), (1, 5), (14, 6), (9, 11), (13, 13), (3, 15)):
        _put(img, x, y, BIRCH[2])
        _put(img, x + 1, y, BIRCH[2])
    return img


def _bark_plates(colors, seed):
    """Rich vertical bark ridges with broken dark fissures and warm top-left plate highlights."""
    img, pat = new_tile(), (0.14, 0.62, 0.78, 0.50, 0.18, 0.58, 0.80, 0.44)
    for y in range(TILE):
        for x in range(TILE):
            col = (x + (1 if vnoise(x, y, seed + 1, 4) > 0.62 else 0)) % 8
            plate = pat[col]
            brk = (y + (col // 4) * 4 + int(h(x // 4, 0, seed + 2) * 5)) % 7 == 0
            v = 0.24 + (plate * 0.62 if not brk or plate < 0.25 else 0.14)
            img.putpixel((x, y), pick(colors, v + centered(h(x, y // 3, seed + 3), 0.14) + centered(h(x, y, seed + 4), 0.10)))
    return img


def _cut_end_crisp(rind, heart, seed):
    """Sawn log end with rugged bark rim, dark cambium, and concentric growth rings."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            dx, dy = abs(x - 7.5), abs(y - 7.5)
            sq, rd = max(dx, dy), (dx * dx + dy * dy) ** 0.5
            if sq > 6.6 or (dx > 5.8 and dy > 5.8):
                img.putpixel((x, y), pick(rind, 0.48 + centered(h(x, y, seed), 0.36) + (0.12 if x < 8 and y < 8 else -0.08)))
            elif sq > 5.7:
                img.putpixel((x, y), heart[0])
            else:
                ring = int(rd * 0.72 + sq * 0.28)
                v = 0.34 if rd < 1.5 else (0.72 if ring % 2 == 0 else 0.48) - (0.20 if x > 8 and y == x and 1 < rd < 5 else 0.0)
                img.putpixel((x, y), pick(heart, v + centered(h(x, y, seed + 1), 0.12)))
    return img


_LEAF_SHAPES = {
    "birch": ((0, 0, 3), (1, 0, 4), (0, 1, 2), (1, 1, 1), (2, 1, 2)),
    "pine": ((0, 0, 2), (1, 0, 3), (-1, 1, 1), (0, 1, 2), (1, 1, 1), (0, 2, 0)),
    "steam": ((0, 0, 3), (1, 0, 3), (2, 0, 2), (0, 1, 2), (1, 1, 1), (2, 1, 0), (1, 2, 1)),
}


def _leaves(kind):
    """Organic overlapping pixel-art leaf clusters on neutral gray with clean cutout gaps."""
    img = new_tile()
    seed = {"birch": 631, "pine": 641, "steam": 651}[kind]
    shift = {"birch": 0, "pine": -1, "steam": -1}[kind]
    shape = _LEAF_SHAPES[kind]
    count = {"birch": 46, "pine": 52, "steam": 48}[kind]
    for i in range(count):
        cx = int(h(i, 0, seed) * TILE)
        cy = int(h(i, 1, seed) * TILE)
        lift = 1 if i > count * 0.65 else 0
        for dx, dy, tone in shape:
            if h(i, dx + dy * 4, seed + 2) < 0.08:
                continue
            idx = max(0, min(4, tone + shift + lift))
            _put(img, cx + dx, cy + dy, RAMPS["gray_tint"][idx])
    # Punch crisp small cutout gaps where dense clusters overlap
    for y in range(TILE):
        for x in range(TILE):
            if img.getpixel((x, y))[3] > 0 and vnoise(x, y, seed + 3, 2) < 0.20 and h(x, y, seed + 4) < 0.36:
                img.putpixel((x, y), (0, 0, 0, 0))
    return img


def tree_tiles():
    tiles = {}
    for i, (name, colors) in enumerate((("birch", BIRCH), ("pine", PINE), ("steam", STEAM))):
        seed = 621 + i * 3
        tiles[f"log_{name}_side"] = _birch_side(seed) if name == "birch" else _bark_plates(colors, seed)
        tiles[f"log_{name}_top"] = _cut_end_crisp(colors, RAMPS["wood"], seed + 7)
        tiles[f"leaves_{name}"] = _leaves(name)
    return tiles


def topsoil_loam():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            clod = vnoise(x, y, 661, 4) * 0.55 + vnoise(x, y, 662, 2) * 0.45
            img.putpixel((x, y), pick(RAMPS["soil"], 0.36 + centered(clod, 0.46) + centered(h(x, y, 663), 0.16)))
    for x, y in ((3, 4), (10, 2), (12, 9), (5, 12)):
        _stamp(img, x, y, ((0, 0, 1), (1, 0, 0)), RAMPS["bark"])
    for x, y in ((7, 6), (2, 11), (14, 14)):
        _put(img, x, y, RAMPS["soil"][4])
    return img


def shrub():
    img = new_tile()
    for y in range(5, 15):
        half = 2 + min(5, y - 5 if y < 9 else 5 - (y - 9) // 3)
        for x in range(8 - half, 8 + half):
            if y == 5 and x in (8 - half, 7 + half):
                continue
            v = 0.42 + (0.28 if y < 8 else -0.14 if y > 12 else 0.0) + (0.12 if x < 8 else -0.06)
            img.putpixel((x, y), pick(RAMPS["leaf"], v + centered(fbm(x, y, 671), 0.34)))
    for x, y in ((6, 8), (10, 9), (7, 12), (11, 12)):
        img.putpixel((x, y), RAMPS["crystal"][2])
        img.putpixel((x, y - 1), RAMPS["crystal"][4])
    for x in (7, 8):
        img.putpixel((x, 14), RAMPS["bark"][1])
        img.putpixel((x, 15), RAMPS["bark"][2])
    return img


def crystal_seed():
    """Dark slate block with faceted glowing violet crystal shards; a light source."""
    img, cr = new_tile(), RAMPS["violet"]
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), pick(RAMPS["slate"], 0.36 + centered(vnoise(x, y, 681, 4), 0.34) + centered(h(x, y, 682), 0.16)))
    shards = (
        ((6, 3, 4), (5, 4, 4), (6, 4, 3), (7, 4, 1), (5, 5, 4), (6, 5, 3), (7, 5, 2), (5, 6, 3), (6, 6, 2), (7, 6, 1)),
        ((10, 5, 4), (10, 6, 3), (11, 6, 1), (10, 7, 3), (11, 7, 2), (10, 8, 2), (11, 8, 1)),
        ((8, 8, 4), (7, 9, 4), (8, 9, 3), (9, 9, 2), (7, 10, 3), (8, 10, 2), (9, 10, 1), (7, 11, 2), (8, 11, 1)),
    )
    for shard in shards:
        for sx, sy, tone in shard:
            img.putpixel((sx, sy), cr[tone])
    for x, y in ((5, 7), (6, 7), (9, 10), (7, 12)):
        img.putpixel((x, y), cr[1])
    return img


def planter_bed():
    """Mitered wooden frame holding dark soil with crisp young sprouts."""
    top, side = new_tile(), new_tile()
    for y in range(TILE):
        for x in range(TILE):
            edge = min(x, y, 15 - x, 15 - y)
            if edge < 2:
                peg = x in (1, 14) and y in (1, 14)
                v = 0.25 if peg else 0.72 if (x < 2 or y < 2) and edge == 0 else 0.32 if edge == 1 and (x > 13 or y > 13) else 0.56
                top.putpixel((x, y), pick(RAMPS["wood"], v + centered(h(x, y, 691), 0.14)))
            else:
                top.putpixel((x, y), pick(RAMPS["soil"], 0.28 + centered(vnoise(x, y, 692, 2), 0.36) + (0.08 if edge == 2 else 0.0)))
            if y < 3 or y > 12:
                sv = 0.72 if y in (0, 13) else 0.32 if y in (2, 15) else 0.54
                side.putpixel((x, y), pick(RAMPS["wood"], sv + centered(h(x // 2, y, 693), 0.16)))
            elif x in (0, 1, 14, 15):
                side.putpixel((x, y), pick(RAMPS["wood"], 0.44 + (0.14 if x in (0, 14) else -0.10)))
            else:
                side.putpixel((x, y), pick(RAMPS["soil"], 0.28 + centered(vnoise(x, y, 694, 2), 0.34)))
    for x, y in ((4, 5), (9, 5), (5, 10), (10, 10)):
        _tuft(top, x, y, RAMPS["leaf"])
    return top, side


def world_tiles():
    tiles = {**surface_tiles(), **tree_tiles(), "topsoil_loam": topsoil_loam(), "shrub": shrub(), "crystal_seed": crystal_seed()}
    tiles["planter_bed_top"], tiles["planter_bed_side"] = planter_bed()
    return tiles


def world_blocks():
    b = {f"biome_surface_{n}": {"model": "faces", "faces": {"up": f"biome_surface_{n}", "side": "dirt", "down": "dirt"}} for n in SURFACES}
    for n in TREES:
        b[f"log_{n}"] = {"model": "faces", "faces": {"side": f"log_{n}_side", "up": f"log_{n}_top", "down": f"log_{n}_top"}}
        b[f"leaves_{n}"] = {"model": "faces", "render": "cutout", "faces": {"all": {"texture": f"leaves_{n}", "tint": "foliage"}}}
    b["topsoil_loam"] = {"model": "faces", "faces": {"all": "topsoil_loam"}}
    b["shrub"] = {"model": "cross", "render": "cutout", "texture": "shrub"}
    b["crystal_seed"] = {"model": "faces", "faces": {"all": "crystal_seed"}, "light": {"level": 4, "color": "#a68cf4"}}
    b["planter_bed"] = {"model": "faces", "faces": {"up": "planter_bed_top", "side": "planter_bed_side", "down": "planter_bed_side"}}
    return b
