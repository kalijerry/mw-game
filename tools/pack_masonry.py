"""Building blocks: one set of surface patterns, applied to many materials.

A pattern is a function of (ramp, seed) returning a 16-native tile. The table at the
end pairs every building block with a pattern and a ramp, so a new material is one
line. Slabs, stairs and pillars that share a pattern also share its look."""
from pack_chests import mix, rim
from pack_palette import RAMPS, TILE, blend, centered, h, new_tile, pick, ramp, vnoise

DARK, LIGHT = (22, 18, 36), (255, 246, 226)
# Warm terracotta bricks with a slightly muted taupe-brown mortar so joints stay recessed
BRICK = ramp("#66483e", "#944334", "#b0533f", "#c7684e", "#dc8568")
MARBLE = ramp("#a7a3ae", "#c2bfc8", "#d8d5da", "#e8e6e8", "#f7f5f4")
CONCRETE = ramp("#6f7276", "#84878a", "#96999b", "#a6a9aa", "#b8bbbb")
GLAZE = ramp("#2f6f78", "#3f8f94", "#58aaa8", "#7cc4bc", "#a8dfd2")
CREAM = ramp("#8f8372", "#b8ab95", "#d6cab2", "#e8dec8", "#f7f0de")
ARCANE = ramp("#312e3a", "#474353", "#5f5b6e", "#797588", "#9793a6")
AGED = ramp("#33352f", "#4b4e44", "#64685b", "#7d8172", "#989c8a")
STAR = ramp("#3a3f63", "#575e8c", "#7c84b4", "#a9b0d8", "#dadff6")
STELLAR = ramp("#5b3f1e", "#8a6430", "#b98d48", "#dfb768", "#fbe3a0")
CATALYST = ramp("#1d4640", "#2c6b5e", "#40917c", "#64b99b", "#9ee2c2")
PRIMAL = ramp("#3d1f45", "#5f3068", "#86478e", "#b06cb4", "#dba2da")
VOID = ramp("#0b0a16", "#14112a", "#1f1a40", "#2f2760", "#4a3f8c")
HARMONY = ramp("#3b5a58", "#547c74", "#74a093", "#9cc4b0", "#c8e4d0")
RESIN = ramp("#5e2c14", "#86451c", "#ad6228", "#cd813a", "#e7a55a")
VAULT = ramp("#1d2030", "#2b2f44", "#3a405a", "#4c5373", "#666e92")
SPONGE = ramp("#8a6a1c", "#b48e2a", "#d3ad3c", "#e7c95a", "#f6e288")
ACCENT = {"violet": RAMPS["violet"], "teal": RAMPS["glow"], "gold": RAMPS["gold"]}


def tile(color):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), color(x, y))
    return img


def grain(x, y, seed, v=0.5, wide=0.3, fine=0.2):
    return v + centered(vnoise(x, y, seed, 2), wide) + centered(h(x, y, seed + 1), fine)


def _soft_grain(x, y, seed, fine=0.09):
    """Clustered 2px stone mottling with restrained single-pixel texture."""
    return centered(vnoise(x, y, seed, 2), 0.14) + centered(h(x, y, seed + 1), fine)


def bricks(r, seed):
    """Crisp running bond: recessed mortar, beveled top-left faces, varied brick shades."""
    def color(x, y):
        row = y // 4
        along = (x + (row % 2) * 4) % TILE
        bx, by = along % 8, y % 4
        if by == 3 or bx == 7:
            return r[0]
        tone = 0.56 + centered(h(along // 8, row, seed), 0.28)
        edge = (0.16 if bx < 6 else 0.08) if by == 0 else (0.11 if bx == 0 else -0.10 if by == 2 else -0.07 if bx == 6 else 0.02)
        return blend(r, max(0.24, min(0.96, tone + _soft_grain(x, y, seed + 3, 0.08) + edge)))
    return tile(color)


def ashlar(r, seed):
    """Two courses of dressed carved stone with beveled edges and recessed mortar."""
    def color(x, y):
        row, by = y // 8, y % 8
        along = (x + row * 8) % TILE
        if by == 7 or along == 15:
            return r[0]
        tone = 0.55 + centered(h(along // 16, row, seed + 2), 0.18)
        c = blend(r, max(0.26, min(0.94, tone + _soft_grain(x, y, seed, 0.07))))
        if by == 0 or along == 0:
            return mix(c, LIGHT, 0.24 if by == 0 and along == 0 else 0.16)
        return mix(c, r[0], 0.34) if by == 6 or along == 14 else c
    return tile(color)


def cobbles(r, seed):
    """Rounded interlocking stones with top-left dome highlights and clean mortar seams."""
    stones = [(gx * 5.33 + 1.1 + h(gx, gy, seed) * 2.6, gy * 5.33 + 1.1 + h(gx, gy, seed + 1) * 2.6, h(gx, gy, seed + 2))
              for gx in range(3) for gy in range(3)]

    def color(x, y):
        near = sorted((((x - a + 8) % 16 - 8) ** 2 + ((y - b + 8) % 16 - 8) ** 2, tone, (x - a + 8) % 16 - 8, (y - b + 8) % 16 - 8)
                      for a, b, tone in stones)
        d0, tone, dx, dy = near[0]
        gap = near[1][0] - d0
        if gap < 4.5:
            return r[0]
        v = 0.48 + tone * 0.22 + max(0.0, 1.0 - d0 / 16.0) * 0.18 - dx * 0.045 - dy * 0.06
        v += (-0.10 if gap < 8.5 and dx + dy > 0 else 0.0) + centered(h(x, y, seed + 3), 0.08)
        return blend(r, max(0.24, min(0.96, v)))
    return tile(color)


def tiles(r, seed, n=8, other=None):
    """Crisp beveled ceramic/floor tiles `n` pixels wide; `other` alternates a second ramp."""
    def color(x, y):
        cx, cy = x // n, y // n
        lx, ly = x % n, y % n
        c = other if other and (cx + cy) % 2 else r
        if lx == n - 1 or ly == n - 1:
            return r[0]
        base_v = 0.62 + centered(h(cx, cy, seed), 0.12)
        base = blend(c, max(0.26, min(0.95, base_v + centered(vnoise(x, y, seed + 2, 2), 0.06))))
        if lx == 0 or ly == 0:
            return mix(base, LIGHT, 0.22 if lx + ly < 3 else 0.15)
        if lx == n - 2 or ly == n - 2:
            return mix(base, DARK, 0.16)
        if n >= 8 and (lx, ly) in ((2, 1), (1, 2), (2, 2)):
            return mix(base, LIGHT, 0.28)
        return base
    return tile(color)


def smooth(r, seed):
    """Cast stone or ceramic: calm pixel clusters with a subtle chamfered rim."""
    def color(x, y):
        v = 0.56 + centered(vnoise(x, y, seed, 4), 0.14) + centered(vnoise(x, y, seed + 2, 2), 0.12) + centered(h(x, y, seed + 1), 0.06)
        return rim(blend(r, max(0.22, min(0.94, v))), x, y, 0, 0, 16, 16)
    return tile(color)


def veined(r, seed):
    """Polished stone with smooth, continuous wandering diagonal veins that wrap seamlessly."""
    def color(x, y):
        # Smooth periodic warp in 0..16 so both horizontal and vertical seams match exactly
        warp = (vnoise(x, y, seed + 3, 4) - 0.5) * 3.2
        v = 0.78 + centered(vnoise(x, y, seed, 4), 0.14) + centered(vnoise(x, y, seed + 1, 2), 0.06)
        d1 = (x + y + warp) % 16
        d1 = min(d1, 16 - d1)
        d2 = (x - y + warp * 0.9 + 5.5) % 16
        d2 = min(d2, 16 - d2)
        if d1 < 0.72:
            v -= 0.36
        elif d1 < 1.35:
            v -= 0.15
        elif d2 < 0.65 and vnoise(x, y, seed + 5, 4) > 0.42:
            v -= 0.22
        return blend(r, max(0.16, min(0.98, v)))
    return tile(color)


def plate(r, seed):
    """Smooth brushed metallic plate with satin bands and soft corner rivets (no dark pits)."""
    def color(x, y):
        # Gentle horizontal satin sheen plus broad diagonal luster band
        band = 0.08 if (x + y) in (7, 8, 9, 10) else (-0.04 if (x + y) in (21, 22) else 0.0)
        sheen = centered(vnoise(x, y, seed, 4), 0.10) + centered(h(x // 4, y, seed + 1), 0.08)
        c = blend(r, max(0.32, min(0.90, 0.58 + band + sheen)))
        if (x, y) in ((2, 2), (13, 2), (2, 13), (13, 13)):
            return blend(r, 0.92)
        if (x, y) in ((2, 3), (13, 3), (2, 14), (13, 14)):
            return mix(c, r[1], 0.32)
        if x in (0, 15) or y in (0, 15):
            return mix(c, LIGHT, 0.22) if x == 0 or y == 0 else mix(c, DARK, 0.24)
        if x in (1, 14) or y in (1, 14):
            return mix(c, r[3], 0.16) if x == 1 or y == 1 else mix(c, r[1], 0.18)
        return c
    return tile(color)


def grate(r, seed):
    """Crisp beveled metal lattice over a dark recessed void."""
    def color(x, y):
        mx, my = x % 4, y % 4
        if mx < 2 and my < 2:
            return blend(r, 0.86 if mx + my == 0 else 0.62 if mx + my == 1 else 0.38)
        if mx < 2 or my < 2:
            edge = mx if my >= 2 else my
            return blend(r, (0.76 if edge == 0 else 0.42) + centered(h(x, y, seed), 0.08))
        return mix(r[0], DARK, 0.62)
    return tile(color)


def pillar(r, seed):
    """Fluted column shaft between carved capital and base moldings."""
    flute = (0.30, 0.56, 0.80, 0.52)

    def color(x, y):
        if y < 2 or y > 13:
            v = 0.64 + centered(h(x // 2, y, seed), 0.08)
            c = blend(r, v)
            return rim(c, x, y, 0, 0 if y < 2 else 14, 16, 2 if y < 2 else 16)
        shadow = -0.14 if y == 2 else (0.06 if y == 13 else 0.0)
        v = flute[x % 4] + shadow + centered(h(x, y // 2, seed + 1), 0.08)
        return blend(r, max(0.20, min(0.95, v)))
    return tile(color)


def chiseled(r, seed, accent=None):
    """Concentric carved stone panel with crisp top-left bevels and recessed grooves."""
    def color(x, y):
        d = int(max(abs(x - 7.5), abs(y - 7.5)))
        c = blend(r, max(0.24, min(0.92, 0.58 + _soft_grain(x, y, seed, 0.07))))
        if d in (6, 3):
            return r[0]
        if d <= 1 and accent:
            return blend(accent, 0.90 if d == 0 else 0.68)
        if d == 7 or d == 4:
            if x == 7 - d or y == 7 - d:
                return mix(c, LIGHT, 0.22)
            if x == 8 + d or y == 8 + d:
                return mix(c, r[0], 0.30)
        if d in (5, 2) and (x < 8 or y < 8):
            return mix(c, LIGHT, 0.16)
        return c
    return tile(color)


def cracked(base, r, seed):
    """`base` with a branching jagged crack and a subtle lit lower-right lip."""
    img, px, marks = base.copy(), 5 + int(h(0, 0, seed) * 6), []
    for y in range(TILE):
        px = max(1, min(14, px + int(h(y, 1, seed) * 3) - 1))
        marks.append((px, y))
        if y in (4, 10):
            marks.extend(((px + k * (1 if y == 4 else -1)) % TILE, min(15, y + k // 2)) for k in range(1, 5))
    crack_set = set(marks)
    for x, y in marks:
        if x + 1 < TILE and (x + 1, y) not in crack_set:
            img.putpixel((x + 1, y), mix(img.getpixel((x + 1, y)), LIGHT, 0.18))
    for x, y in marks:
        img.putpixel((x, y), r[0])
    return img


def overgrown(base, seed):
    """`base` with organic moss clusters draping from the top edge and mortar pockets."""
    img, moss = base.copy(), RAMPS["leaf"]
    mask = [[vnoise(x, y, seed, 4) + 0.38 * h(x, y, seed + 1) - y * 0.036 > 0.66
             for x in range(TILE)] for y in range(TILE)]
    for y in range(TILE):
        for x in range(TILE):
            if mask[y][x]:
                top_edge = y == 0 or not mask[y - 1][x]
                shade = 0.16 if top_edge else (-0.12 if y < 15 and not mask[y + 1][x] else 0.0)
                img.putpixel((x, y), blend(moss, max(0.18, min(0.95, 0.56 + shade + _soft_grain(x, y, seed + 2, 0.12)))))
            elif y > 0 and mask[y - 1][x]:
                img.putpixel((x, y), mix(img.getpixel((x, y)), DARK, 0.28))
    return img


def glass(r, seed, frame=None):
    """Clear pane in a crisp beveled 1px frame with subtle diagonal glints."""
    img, edge = new_tile(), frame or r
    for i in range(TILE):
        img.putpixel((i, 0), pick(edge, 0.80 if i < 15 else 0.52))
        img.putpixel((0, i), pick(edge, 0.76 if i < 15 else 0.48))
        if i > 0:
            img.putpixel((i, 15), pick(edge, 0.34 if i > 1 else 0.50))
            img.putpixel((15, i), pick(edge, 0.38 if i > 1 else 0.54))
    for p in ((1, 1), (14, 1), (1, 14), (14, 14)):
        img.putpixel(p, (*pick(edge, 0.68)[:3], 150))
    for x, y in ((3, 4), (4, 3), (3, 6), (4, 5), (5, 4), (11, 12), (12, 11)):
        img.putpixel((x, y), pick(r, 0.96))
    return img


def lamp(r, seed, glow, dimmest=0.36):
    """A glowing jewel core behind a beveled metal cage with smooth radial falloff."""
    def color(x, y):
        d = max(abs(x - 7.5), abs(y - 7.5))
        if d > 6 or (x in (5, 10) or y in (5, 10)) and d > 1:
            base = blend(r, 0.48 + centered(h(x, y, seed), 0.10))
            if d > 6:
                return rim(base, x, y, 0, 0, 16, 16)
            return mix(base, LIGHT, 0.14) if x == 5 or y == 5 else mix(base, DARK, 0.22)
        fade = (((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5 / 8.2) ** 1.25
        return blend(glow, max(dimmest, min(1.0, 1.0 - fade * 0.66 + centered(h(x, y, seed + 1), 0.12))))
    return tile(color)


def glyph(base, accent):
    """A crisp carved glowing rune on `base` with a dark recessed upper lip."""
    img = base.copy()
    rune = set([(8, y) for y in range(3, 13)] + [(5 + k, 6 - k) for k in range(3)]
               + [(8 + k, 4 + k) for k in range(4)] + [(k, 10) for k in range(5, 12)])
    for x, y in rune:
        if y > 0 and (x, y - 1) not in rune:
            img.putpixel((x, y - 1), mix(img.getpixel((x, y - 1)), DARK, 0.35))
    for x, y in rune:
        img.putpixel((x, y), pick(accent, 0.90 if x == 8 and 5 <= y <= 10 else 0.72))
    return img
