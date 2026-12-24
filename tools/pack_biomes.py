"""Surfaces, wood, leaves and flowers of the added biomes, at any tile size.
Every pixel samples continuous noise in 16-unit design space (see `pack_terrain_hd`).
Grass tops carry their own color (no climate tint), so each biome reads apart."""
from pack_palette import RAMPS, TILE, blend, centered, even_wood, h, pick, ramp, vnoise_f
from pack_terrain_hd import Grid

# Grass tops, darkest to lightest.
GRASS = {
    "lavender": ramp("#3c5a3a", "#527046", "#6a8a54", "#84a466", "#9ebc7a"),
    "blossom": ramp("#3e6a26", "#57862e", "#70a238", "#8cbc46", "#aad45c"),
    "redwood": ramp("#33401f", "#46552a", "#5a6c34", "#728442", "#8c9c54"),
    "rain": ramp("#14502a", "#1c6a32", "#27843a", "#38a044", "#56bc54"),
    "grove": ramp("#4a6a2e", "#628438", "#7c9e44", "#98b854", "#b6d06a"),
    "birch": ramp("#3a6a40", "#4e864e", "#66a25e", "#82bc72", "#a2d48a"),
    "golden": ramp("#646030", "#807c3c", "#9c984c", "#b8b460", "#d2ce7c"),
}


def _lively(colors, keep=0.86):
    """Keep biome greens fresh and natural without turning garish or muddy olive."""
    out = []
    for r, g, b, a in colors:
        gray = 0.30 * r + 0.59 * g + 0.11 * b
        out.append(tuple(int(max(0, min(255, gray + (c - gray) * keep + lift)))
                         for c, lift in ((r, 4), (g, 5), (b, -2))) + (a,))
    return out


GRASS = {name: _lively(colors) for name, colors in GRASS.items()}
# Fallen leaves and petals scattered on some tops: color list and density.
LITTER = {
    "lavender": (RAMPS["violet"][3:], 0.04),
    "redwood": ([(148, 78, 46, 255), (118, 58, 36, 255)], 0.12),
    "golden": ([(222, 134, 40, 255), (238, 190, 58, 255), (176, 86, 36, 255)], 0.06),
    "blossom": ([(246, 244, 232, 255), (248, 210, 76, 255)], 0.04),
}
LEAVES = {
    "redwood": (ramp("#122a1e", "#1c3e2a", "#285236", "#376844", "#4c8256"), 0.16),
    "violet": (ramp("#3a2260", "#553288", "#7448ac", "#9668c8", "#bc92e0"), 0.20),
    "golden": (ramp("#7a3a14", "#a8561a", "#d07c22", "#e8a634", "#f6cc58"), 0.22),
    "rain": (_lively(ramp("#0c3a20", "#12542a", "#1c7034", "#2c8c3e", "#48a84c"), 0.78), 0.14),
}
REDWOOD = ramp("#2e1410", "#4a1e16", "#6a2c1e", "#8a3e28", "#a85636")


def _fringe_depth(xd, seed):
    col = int(xd) % TILE
    wave = vnoise_f(xd, 0.5, seed + 4, 4) * 2.2
    step = (h(col, 0, seed + 5) - 0.5) * 1.4
    return max(2.2, min(6.2, 3.0 + wave + step))


def _surface(size, name, seed):
    """Top face and side face: organic turf clusters and a smooth draped grass fringe."""
    top, side = Grid(size, seed), Grid(size, seed + 1)
    colors = GRASS[name]
    litter, chance = LITTER.get(name, ((), 0))
    for x, y, xd, yd in top.each():
        broad = (vnoise_f(xd, yd, seed, 4) - 0.5) * 0.44
        tuft = (vnoise_f(xd, yd, seed + 2, 2) - 0.5) * 0.46
        v = 0.52 + broad + tuft + centered(h(x, y, seed + 3), 0.14)
        top.img.putpixel((x, y), pick(colors, v))
        gx, gy = int(xd) % TILE, int(yd) % TILE
        if litter and h(gx, gy, seed + 6) > 1 - chance:
            idx = int(h(gx, gy, seed + 8) * len(litter))
            top.img.putpixel((x, y), litter[idx])
    for x, y, xd, yd in side.each():
        fringe = _fringe_depth(xd, seed)
        if yd < fringe:
            edge = 0.18 if yd < 1.0 else -0.18 if yd > fringe - 0.9 else 0.0
            blade = 0.09 if int(xd + yd * 0.5) % 3 == 0 else -0.06 if int(xd) % 3 == 2 else 0.0
            v = 0.54 + edge + blade + (vnoise_f(xd, yd, seed + 9, 4) - 0.5) * 0.26
            side.img.putpixel((x, y), pick(colors, v))
        else:
            lip = -0.22 if yd < fringe + 1.0 else 0.0
            clod = (vnoise_f(xd, yd, seed + 10, 4) - 0.5) * 0.34 + (vnoise_f(xd, yd, seed + 11, 2) - 0.5) * 0.28
            side.img.putpixel((x, y), pick(RAMPS["soil"], 0.48 + lip + clod + centered(h(x, y, seed + 12), 0.12)))
    return top.img, side.img


def _leaves(size, colors, gap, seed):
    """Organic overlapping leaf clusters in 16-unit design space with clean cutout gaps."""
    g = Grid(size, seed)
    count = 56
    shape = ((0, 0, 2), (1, 0, 3), (0, 1, 1), (1, 1, 0), (2, 1, 1), (1, 2, 0))
    canvas = [[None] * TILE for _ in range(TILE)]
    for i in range(count):
        cx = int(h(i, 0, seed) * TILE)
        cy = int(h(i, 1, seed) * TILE)
        lift = 1 if i > count * 0.68 else 0
        for dx, dy, tone in shape:
            if h(i, dx + dy * 4, seed + 2) < 0.08:
                continue
            canvas[(cy + dy) % TILE][(cx + dx) % TILE] = max(0, min(4, tone + lift))
    for x, y, xd, yd in g.each():
        gx, gy = int(xd) % TILE, int(yd) % TILE
        idx = canvas[gy][gx]
        if idx is None:
            continue
        if vnoise_f(xd, yd, seed + 3, 2) < gap * 1.05 and h(gx, gy, seed + 4) < 0.35:
            continue
        jitter = 1 if h(x, y, seed + 5) > 0.85 else -1 if h(x, y, seed + 5) < 0.12 else 0
        g.img.putpixel((x, y), colors[max(0, min(4, idx + jitter))])
    return g.img


def _redwood_log(size):
    """Fibrous vertical reddish-brown bark (strictly seamless horizontally) and ringed end."""
    side, top = Grid(size, 741), Grid(size, 742)
    bark = even_wood(REDWOOD)
    pattern = (0.16, 0.58, 0.80, 0.48, 0.22, 0.60, 0.78, 0.42)
    for x, y, xd, yd in side.each():
        wobble = (vnoise_f(xd, yd, 743, 4) - 0.5) * 1.4
        col = int((xd + wobble) % 8)
        ridge = pattern[col]
        seam = (yd + (col % 3) * 2.5 + h(col, 0, 744) * 3.0) % 6.0 < 0.8 and ridge > 0.35
        v = (0.18 if seam else ridge * 0.76 + 0.14) + centered(vnoise_f(xd, yd, 745, 2), 0.18) + centered(h(x, y, 746), 0.08)
        side.img.putpixel((x, y), blend(bark, v))
    for x, y, xd, yd in top.each():
        dx, dy = abs(xd - 8), abs(yd - 8)
        sq, dist = max(dx, dy), (dx * dx + dy * dy) ** 0.5
        if sq > 6.6 or (dx > 5.8 and dy > 5.8):
            top.img.putpixel((x, y), pick(bark, 0.45 + centered(h(x, y, 747), 0.38)))
        elif sq > 5.7:
            top.img.putpixel((x, y), RAMPS["wood"][0])
        else:
            ring = int(dist * 0.7 + sq * 0.3)
            v = 0.36 if dist < 1.5 else (0.78 if ring % 2 == 0 else 0.48)
            top.img.putpixel((x, y), pick(RAMPS["wood"], v + centered(h(x, y, 748), 0.12)))
    return side.img, top.img


def biome_tiles(size):
    out = {}
    for i, name in enumerate(GRASS):
        out[f"biome_surface_{name}"], out[f"biome_surface_{name}_side"] = _surface(size, name, 701 + i * 6)
    for i, (name, (colors, gap)) in enumerate(LEAVES.items()):
        out[f"leaves_{name}"] = _leaves(size, colors, gap, 751 + i * 3)
    out["log_redwood_side"], out["log_redwood_top"] = _redwood_log(size)
    return out


def biome_blocks():
    """Manifest entries for blocks.json."""
    b = {f"biome_surface_{n}": {"model": "faces", "faces": {
        "up": f"biome_surface_{n}", "side": f"biome_surface_{n}_side", "down": "dirt"}} for n in GRASS}
    for n in LEAVES:
        b[f"leaves_{n}"] = {"model": "faces", "render": "cutout", "faces": {"all": f"leaves_{n}"}}
    b["log_redwood"] = {"model": "faces", "faces": {
        "up": "log_redwood_top", "down": "log_redwood_top", "side": "log_redwood_side"}}
    return b
