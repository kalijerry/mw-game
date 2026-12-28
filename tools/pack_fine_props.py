"""Chests, workbench, furnace, ladders, torch and plain materials above 16 px.

The layouts are those of `pack_chests`, `pack_props` and `pack_fittings`: a box model shows the part of a tile
that it covers, so every edge stays on its design pixel and only what lies between them gets finer."""
import math

import pack_fittings as fittings
from pack_chests import CHESTS
from pack_fine_masonry import FineMasonry
from pack_groves import DYES, shades
from pack_fine_terrain import boards, chip, fibres, lit, noise, tile
from pack_palette import RAMPS, TILE, blend, centered, h, mixed, pick
from pack_props import FIRE, LEG, SOOT

LIGHT, DARK = (255, 240, 215, 255), (20, 16, 34, 255)
WOOD, STEEL = RAMPS["wood"], RAMPS["steel"]
# plain tiles of `pack_fittings` and `pack_props`: ramp, middle tone and texture
PLAIN = {
    "dark_wood": (fittings.DARKWOOD, 0.55, "grain"), "linen": (fittings.LINEN, 0.7, "weave"), "terracotta": (fittings.TERRACOTTA, 0.55, "clay"),
    "lamp_off": (fittings.OFF, 0.5, "clay"), **{"dye_" + name: (shades(color), 0.52, "clay") for name, color in DYES.items()},
    "wax": (fittings.WAX, 0.75, "clay"), "gold_bar": (RAMPS["gold"], 0.6, "brushed"), "burlap": (RAMPS["sand"], 0.5, "weave"),
    "iron_bar": (STEEL, 0.62, "brushed"), "soot": (SOOT, 0.5, "clay"), "rope": (RAMPS["sand"], 0.5, "twist"),
    "torch_stick": (WOOD, 0.5, "fibres"), "ladder_rail": (WOOD, 0.58, "grain"),
    **{"bar_" + name: (r, 0.55, "brushed") for name, r in fittings.METALS.items()},
}
STORAGE = {"copper_block": ("copper", 241), "iron_block": ("tin", 251), "coal_block": ("coal", 261)}


def _grain(xd, yd, x, y, seed):
    """Wood fibres along x, -0.5 to 0.5."""
    return (fibres(xd, yd, seed) - 0.5) * 0.8 + (h(x // 5, y, seed + 1) - 0.5) * 0.2


def _plain(size, ramp, v, kind, seed):
    def color(xd, yd, x, y):
        if kind == "grain":
            t = _grain(xd, yd, x, y, seed) * 0.5
        elif kind == "fibres":
            t = _grain(yd, xd, y, x, seed) * 0.5 + (0.14 if xd % 2 >= 1 else -0.08)
        elif kind == "brushed":
            t = (h((x + int(h(y, 1, seed) * size)) % size // 7, y, seed) - 0.5) * 0.3
        elif kind == "weave":
            over = (x // 2 + y // 2) % 2 == 0
            t = (0.12 if (x if over else y) % 2 == 0 else -0.12) + (h(x // 2, y // 2, seed) - 0.5) * 0.16
        elif kind == "twist":
            across = (xd + yd) % 3.2
            t = 0.24 - 0.22 * across + (h(x, y, seed) - 0.5) * 0.12
        else:
            t = (noise(xd, yd, seed, 2) - 0.5) * 0.2 + (noise(xd, yd, seed + 1, 0.5) - 0.5) * 0.22 + (h(x, y, seed + 2) - 0.5) * 0.08
        return blend(ramp, round(max(0, min(1, v + t)) * 14) / 14)
    return tile(size, color)


def _bevel(c, xd, yd, box, px, light=0.22, dark=0.28):
    """The lit and dark edge of a panel, one fine pixel wide."""
    x0, y0, x1, y1 = box
    if not (x0 <= xd < x1 and y0 <= yd < y1):
        return c
    if xd - x0 < px or yd - y0 < px:
        return mixed(c, LIGHT, light)
    return mixed(c, DARK, dark) if x1 - xd <= px or y1 - yd <= px else c


def _chest(size, kind, colors, strap, lid):
    px = TILE / size
    planks = boards(size, colors, 91) if kind == "boards" else None

    def color(xd, yd, x, y):
        for left in (2, 12):
            if left <= xd < left + 2:
                c = pick(strap, 0.56 + centered(h(x // 2, y // 5, 93), 0.12))
                dx, dy = xd - left - 1, yd % 6 - 3.5
                away = math.hypot(dx, dy)
                if away < 0.62:
                    return strap[4] if dx + dy < 0.15 else strap[2]
                if away < 0.62 + px and dx + dy > 0:
                    return strap[0]
                c = mixed(c, LIGHT, 0.3) if xd - left < px else mixed(c, DARK, 0.4) if left + 2 - xd <= px else c
                break
        else:
            shade = 0.3 if 0 <= xd - 4 < px or 0 <= xd - 14 < px else 0  # the strap's shadow
            if planks:
                c = planks.getpixel((x, y))
            elif yd % 8 >= 8 - max(px, 0.5):
                c = colors[0]
            else:
                c = pick(colors, 0.54 + centered(h((x + int(h(y, 2, 92) * size)) % size // 8, y, 92), 0.16) + (0.2 if yd % 8 < px else 0))
            c = mixed(c, DARK, shade)
        if lid:
            return _bevel(c, xd, yd, (0, 0, 16, 16), px)
        return _bevel(_bevel(c, xd, yd, (0, 2, 16, 7), px), xd, yd, (1, 7, 15, 16), px)
    return tile(size, color)


def _latch(size, colors):
    px = TILE / size

    def color(xd, yd, x, y):
        c = _bevel(pick(colors, 0.62 + centered(h(x // 3, y, 94), 0.1)), xd, yd, (6, 5, 10, 9), px, 0.4, 0.4)
        hole = math.hypot(xd - 8, yd - 6.8) < 0.7 or abs(xd - 8) < 0.3 and 6.8 <= yd < 8.2
        return colors[0] if hole else c
    return tile(size, color)


def _chests(size):
    out, k = {}, size // TILE
    for name, (kind, colors, strap, lock) in CHESTS.items():
        side, latch = _chest(size, kind, colors, strap, False), _latch(size, lock)
        front, box = side.copy(), (6 * k, 5 * k, 10 * k, 9 * k)
        front.paste(latch.crop(box), box[:2])
        out.update({name + "_side": side, name + "_top": _chest(size, kind, colors, strap, True), name + "_latch": latch, name + "_front": front})
    return out


def _embers(size):
    """Glowing coals under tongues of flame."""
    def color(xd, yd, x, y):
        tone, dx, dy, gap = chip(xd, yd, 98, 2)
        if yd > 11:
            return FIRE[0] if gap < 0.35 else pick(FIRE, 0.62 + centered(tone, 0.4) + 0.2 * lit(dx, dy, 1))
        tongue = noise(xd, 0, 99, 2) * 4 + noise(xd, yd, 97, 1) * 1.6
        return pick(FIRE, max(0.0, min(1.0, (yd - 8.6 + tongue) / 5.4)))
    return tile(size, color)


def _furnace(size):
    stone, fire, px = FineMasonry(size).bricks(RAMPS["slate"], 95), _embers(size), TILE / size

    def front(xd, yd, x, y):
        if 4 <= xd < 12 and 7 <= yd < 13:
            for bar in (5, 10):
                if bar <= xd < bar + 1 and yd >= 9:
                    return pick(STEEL, 0.85 if xd - bar < px else 0.55 if bar + 1 - xd > px else 0.25)
            return fire.getpixel((x, y)) if min(xd - 4, 12 - xd, yd - 7) >= px else FIRE[0]
        c = stone.getpixel((x, y))
        rim = 4 - px <= xd < 12 + px and 7 - px <= yd < 13 + px  # soot around the mouth
        return mixed(c, DARK, 0.5 if rim else 0.25 if 4 < xd < 12 and 5 <= yd < 7 and noise(xd, yd, 90, 1) > 0.45 else 0)
    return {"furnace_side": stone, "furnace_fire": fire, "furnace_front": tile(size, front)}


def _bench(size):
    px = TILE / size

    def wood(ramp, v, seed, xd, yd, x, y):
        return blend(ramp, round(max(0, min(1, v + _grain(xd, yd, x, y, seed) * 0.4)) * 14) / 14)

    def top(xd, yd, x, y):
        across = yd % 5
        c = pick(WOOD, 0.24) if across < max(px, 0.5) and yd > 1 else wood(WOOD, 0.64 + centered(h(int(yd // 5), 0, 81), 0.12), 81, xd, yd, x, y)
        cut = abs(xd - 5 - (yd - 7) * 0.35) < px / 2 and 6.5 < yd < 9.5 or abs(xd - 10.5 + (yd - 11) * 0.5) < px / 2 and 10.8 < yd < 13.5
        return _bevel(mixed(c, WOOD[0], 0.4) if cut else c, xd, yd, (0, 0, 16, 16), px)

    def edge(xd, yd, x, y):
        return _bevel(wood(WOOD, 0.55, 82, xd, yd, x, y), xd, yd, (0, 0, 16, 3), px)

    def leg(xd, yd, x, y):
        side = xd - 1 if xd < 8 else xd - 12
        v = 0.55 + (0.2 if 0 <= side < px else -0.18 if 3 - px <= side < 3 else 0)
        return blend(LEG, round(max(0, min(1, v + _grain(yd, xd, y, x, 83) * 0.4)) * 14) / 14)

    def drawer(xd, yd, x, y):
        away = math.hypot((xd - 8) * 0.8, yd - 5.4)
        if away < 0.85:
            return pick(STEEL, 0.95 if xd + yd < 13.1 else 0.6)
        c = mixed(wood(WOOD, 0.44, 84, xd, yd, x, y), DARK, 0.3 if away < 0.85 + px and yd > 5.4 else 0)
        return _bevel(c, xd, yd, (3, 3, 13, 8), px)

    def side(xd, yd, x, y):
        if yd < 3:
            return edge(xd, yd, x, y)
        if 1 <= xd < 4 or 12 <= xd < 15:
            return leg(xd, yd, x, y)
        return drawer(xd, yd, x, y) if yd < 8 else pick(SOOT, noise(xd, yd, 85, 1))
    return {"workbench_top": tile(size, top), "workbench_edge": tile(size, edge), "workbench_leg": tile(size, leg),
            "workbench_drawer": tile(size, drawer), "workbench_side": tile(size, side), "bench_board": boards(size, WOOD, 63)}


def _ladder(size, rail, rung):
    """Two rails and four round rungs lashed to them."""
    px = TILE / size

    def color(xd, yd, x, y):
        for left in (2, 12):
            if left <= xd < left + 2:
                c = rail.getpixel((y, x)) if rail is rung else rail.getpixel((x, y))
                return mixed(c, LIGHT, 0.22) if xd - left < px else mixed(c, DARK, 0.3) if left + 2 - xd <= px else c
        down = yd % 4 - 1
        if 0 <= down < 1.75 and 1 <= xd < 15:
            c = rung.getpixel((x, y))
            return mixed(c, LIGHT, 0.24) if down < px else mixed(c, DARK, 0.42 if down > 1.1 else 0)
        return None
    return tile(size, color)


def _storage(size, ramp, seed):
    """A framed block of raw material: a clean riveted plate for metals, lumps for coal."""
    px = TILE / size

    def color(xd, yd, x, y):
        near, far = min(xd, yd), TILE - max(xd, yd)
        edge = min(near, far)
        if edge < 1:
            return ramp[1] if edge >= px and near <= far else ramp[0]
        if edge < 2:
            return ramp[4] if near <= far else ramp[3] if edge < 2 - px else ramp[1]
        if ramp is RAMPS["coal"]:
            tone, dx, dy, gap = chip(xd, yd, seed, 16 / 6)
            return ramp[0] if gap < px else pick(ramp, 0.42 + centered(tone, 0.3) + 0.3 * lit(dx, dy, 1.4))
        if 3 <= xd % 9 < 4 and 3 <= yd % 9 < 4:
            return ramp[1]  # rivets
        if 5 <= xd < 11 and 5 <= yd < 11:
            return ramp[2] if min(xd, yd) < 5 + px else ramp[4] if max(xd, yd) >= 11 - px else ramp[3]
        return ramp[3]
    return tile(size, color)


def _torch(size, stick):
    amber = RAMPS["amber"]

    def color(xd, yd, x, y):
        if yd >= 8:
            return stick.getpixel((x, y)) if 7 <= xd < 9 else None
        wide = 1.9 * math.sin(min(1, max(0, yd - 2.6) / 5.4) * math.pi * 0.86) + 0.12
        away = abs(xd - 8 + 0.25 * math.sin(yd * 2)) / wide if yd > 2.7 else 9
        return None if away > 1 else amber[4] if away < 0.42 and yd > 4 else amber[3] if away < 0.76 else amber[2]
    return tile(size, color)


def fine_props(size):
    plain = {name: _plain(size, ramp, v, kind, 1100 + i * 7) for i, (name, (ramp, v, kind)) in enumerate(PLAIN.items())}
    masonry = FineMasonry(size)
    grates = {"grate_" + name: masonry.grate(r, 1161 + i * 2) for i, (name, r) in enumerate(fittings.METALS.items())}
    return {**plain, **grates, **_chests(size), **_furnace(size), **_bench(size),
            "ladder_wood": _ladder(size, plain["ladder_rail"], plain["ladder_rail"]), "rope_ladder": _ladder(size, plain["rope"], plain["ladder_rail"]),
            "torch": _torch(size, _plain(size, RAMPS["bark"], 0.5, "fibres", 1099)), **{n: _storage(size, RAMPS[r], seed) for n, (r, seed) in STORAGE.items()}}
