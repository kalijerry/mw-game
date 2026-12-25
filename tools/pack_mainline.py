"""Base mainline block tiles and block manifest entries."""
import math

from pack_palette import RAMPS, TILE, h, new_tile, pick, ramp
from pack_terrain import stone

CRYSTAL = ramp("#164e63", "#0e7490", "#22b8cf", "#5ce1f2", "#c5f6ff")
RIFT = ramp("#161124", "#241b38", "#352852", "#4c3975", "#765aa8")
SANCTUM = ramp("#1e2236", "#2f3550", "#454d70", "#616c96", "#8d9bc4")
EMBER = ramp("#5c1a08", "#a83810", "#ff6e2a", "#ffab52", "#ffe39e")
VOID = ramp("#241459", "#4a2bb8", "#7b5cff", "#a991ff", "#dfd6ff")
AMETHYST = ramp("#4b1c78", "#7c32ba", "#b15cf0", "#d499ff", "#f3dbff")
RETURN = ramp("#5b7ba8", "#8cb2dc", "#bdd9f5", "#e8f4ff", "#ffffff")
WOOD, IRON, GOLD = RAMPS["wood"], RAMPS["iron"], RAMPS["gold"]


def _ore_deep_crystal():
    img = stone()
    for px, py, tone in (
        (3, 4, 3), (4, 4, 2), (4, 5, 4), (5, 5, 2), (3, 5, 1),
        (10, 3, 2), (11, 3, 4), (11, 4, 3), (12, 4, 1),
        (6, 10, 4), (7, 10, 3), (7, 11, 2), (6, 11, 1), (8, 11, 3),
        (11, 10, 2), (12, 10, 4), (12, 11, 3), (11, 11, 1),
    ):
        img.putpixel((px, py), CRYSTAL[tone])
    return img


def _rift_stone():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            n = h(x, y, 613)
            band = (x * 2 + y * 3) % 11
            tone = 0.22 + n * 0.42
            if band == 0 and n > 0.35:
                tone = 0.85
            elif (x + y * 2) % 9 == 0:
                tone = 0.1
            img.putpixel((x, y), pick(RIFT, tone))
    return img


def _portal(colors, seed, alpha_min=150, alpha_span=65):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            dx, dy = x - 7.5, y - 7.5
            r = math.hypot(dx, dy)
            ang = math.atan2(dy, dx)
            swirl = 0.5 + 0.5 * math.sin(r * 0.9 + ang * 2.0 + h(x, y, seed) * 0.6)
            edge = max(0.0, 1.0 - r / 11.0)
            c = pick(colors, 0.2 + swirl * 0.55 + edge * 0.25)
            alpha = int(alpha_min + swirl * alpha_span)
            img.putpixel((x, y), (c[0], c[1], c[2], min(225, alpha)))
    return img


def _sanctum_brick():
    img = new_tile()
    for y in range(TILE):
        row = y // 4
        off = 4 if row % 2 else 0
        for x in range(TILE):
            mortar = y % 4 == 0 or (x + off) % 8 == 0
            if mortar:
                img.putpixel((x, y), SANCTUM[0])
            else:
                bevel = 0.18 if y % 4 == 1 else (-0.12 if y % 4 == 3 else 0.0)
                img.putpixel((x, y), pick(SANCTUM, 0.5 + bevel + (h(x, y, 709) - 0.5) * 0.22))
    return img


def _pedestal_side():
    img = _sanctum_brick()
    for y in range(2, 14):
        img.putpixel((3, y), SANCTUM[0])
        img.putpixel((12, y), SANCTUM[0])
        img.putpixel((4, y), SANCTUM[3])
        img.putpixel((11, y), SANCTUM[1])
    for x in range(5, 11):
        img.putpixel((x, 2), SANCTUM[4])
        img.putpixel((x, 13), SANCTUM[0])
    return img


def _pedestal_top(lit):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            edge = x in (0, 15) or y in (0, 15)
            d = max(abs(x - 7.5), abs(y - 7.5))
            if edge:
                img.putpixel((x, y), SANCTUM[0])
            elif d <= 3.6:
                if lit:
                    img.putpixel((x, y), CRYSTAL[4 if d <= 1.8 else 3])
                else:
                    img.putpixel((x, y), SANCTUM[0 if d <= 2.2 else 1])
            elif d <= 4.6:
                img.putpixel((x, y), CRYSTAL[2] if lit else SANCTUM[3])
            else:
                img.putpixel((x, y), pick(SANCTUM, 0.48 + (h(x, y, 733) - 0.5) * 0.18))
    return img


def _sanctum_crystal():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            d = (abs(x - 7.5) + abs(y - 7.5)) / 15.0
            facet = 0.25 if (x + y) % 5 == 0 else (-0.1 if (x - y) % 4 == 0 else 0.0)
            tone = 0.92 - d * 0.68 + facet + (h(x, y, 811) - 0.5) * 0.12
            img.putpixel((x, y), pick(AMETHYST, tone))
    return img


def mainline_tiles():
    """Ten 16x16 RGBA tiles for the nine base mainline blocks."""
    return {
        "ore_deep_crystal": _ore_deep_crystal(),
        "rift_stone": _rift_stone(),
        "cinder_portal": _portal(EMBER, 821),
        "sanctum_brick": _sanctum_brick(),
        "sanctum_pedestal_side": _pedestal_side(),
        "sanctum_pedestal_top": _pedestal_top(False),
        "sanctum_pedestal_lit_top": _pedestal_top(True),
        "sanctum_portal": _portal(VOID, 827),
        "sanctum_crystal": _sanctum_crystal(),
        "return_portal": _portal(RETURN, 829, alpha_min=155, alpha_span=60),
    }


def mainline_blocks():
    """Block manifest entries without the base: prefix."""
    def cube(tex, render=None, light=None):
        entry = {"model": "faces", "faces": {"all": tex}}
        if render:
            entry["render"] = render
        if light:
            entry["light"] = {"level": light[0], "color": light[1]}
        return entry

    def capped(top, light=None):
        entry = {"model": "faces", "faces": {"up": top, "down": "sanctum_brick", "side": "sanctum_pedestal_side"}}
        if light:
            entry["light"] = {"level": light[0], "color": light[1]}
        return entry

    return {
        "ore_deep_crystal": cube("ore_deep_crystal"),
        "rift_stone": cube("rift_stone"),
        "cinder_portal": cube("cinder_portal", "translucent", (12, "#ff6e2a")),
        "sanctum_brick": cube("sanctum_brick"),
        "sanctum_pedestal": capped("sanctum_pedestal_top"),
        "sanctum_pedestal_lit": capped("sanctum_pedestal_lit_top", (11, "#66e0ff")),
        "sanctum_portal": cube("sanctum_portal", "translucent", (13, "#7b5cff")),
        "sanctum_crystal": cube("sanctum_crystal", None, (15, "#c084fc")),
        "return_portal": cube("return_portal", "translucent", (14, "#e8f4ff")),
    }
