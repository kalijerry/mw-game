"""Storage chests: textures and one shared box model, told apart by body and fittings.

Every chest is the same timber or metal box with two straps, a lid gap and a latch.
Bigger and special chests change the body material and the strap metal, so they read
apart in the world and in the inventory. Tiles are 16-native pixel art."""
from pack_palette import RAMPS, TILE, blend, centered, h, new_tile
from pack_terrain import plank_color

WOOD, STEEL, HULL = RAMPS["wood"], RAMPS["steel"], RAMPS["hull"]
LIT, DARK = (255, 240, 215), (20, 16, 34)
STRAPS = (2, 3, 12, 13)

# name: (body kind, body ramp, strap ramp, latch ramp)
CHESTS = {
    "chest": ("boards", WOOD, STEEL, RAMPS["gold"]),
    "chest_copper": ("boards", WOOD, RAMPS["copper"], RAMPS["copper"]),
    "chest_iron": ("plates", RAMPS["tin"], STEEL, RAMPS["gold"]),
    "chest_t3": ("plates", STEEL, RAMPS["gold"], RAMPS["gold"]),
    "freq_chest": ("plates", HULL, RAMPS["violet"], RAMPS["glow"]),
}
SAME_LOOK = {"chest_t1": "chest_copper", "chest_t2": "chest_iron", "ruin_sealed_chest": "chest"}


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)) + (255,)


def rim(c, x, y, x0, y0, x1, y1):
    """Lights the upper left edge of a panel and darkens its lower right edge."""
    if not (x0 <= x < x1 and y0 <= y < y1):
        return c
    if x == x0 or y == y0:
        return mix(c, LIT, 0.22)
    if x == x1 - 1 or y == y1 - 1:
        return mix(c, DARK, 0.28)
    return c


def _body(kind, colors, x, y):
    if kind == "boards":
        c = plank_color(colors, x, y, 91)
        if y % 4 == 0:
            return mix(c, LIT, 0.12)
        if y % 4 == 3:
            return mix(c, DARK, 0.22)
        return c
    if y % 8 == 7:
        return colors[0]
    v = 0.54 + centered(h(x // 3, y, 92), 0.12) + (0.12 if y % 8 == 0 else (-0.06 if y % 8 == 6 else 0.0))
    return blend(colors, max(0.18, min(0.92, v)))


def _panel(kind, colors, strap, lid):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            if x in STRAPS:
                lit_col = x in (2, 12)
                c = blend(strap, max(0.28, min(0.92, 0.56 + (0.18 if lit_col else -0.06) + centered(h(x, y // 2, 93), 0.10))))
                if y % 6 == 3 and lit_col:
                    c = strap[4]  # crisp bright rivet
                elif y % 6 == 4 and lit_col:
                    c = mix(c, DARK, 0.24)
            else:
                c = _body(kind, colors, x, y)
                if x in (4, 14) and not lid:
                    c = mix(c, DARK, 0.24)  # subtle contact shadow beside strap
            # The lid shows rows 2 to 6 of a side tile, the box rows 7 to 15.
            if lid:
                c = rim(c, x, y, 0, 0, 16, 16)
            else:
                c = rim(rim(c, x, y, 0, 2, 16, 7), x, y, 1, 7, 15, 16)
                if y == 7 and 1 <= x < 15:
                    c = mix(c, DARK, 0.28)  # overhang shadow below lid lip
            img.putpixel((x, y), c)
    return img


def _latch(colors):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            v = 0.68 + centered(h(x, y, 94), 0.12)
            c = blend(colors, max(0.32, min(0.96, v)))
            if x in (7, 8) and y == 7:
                c = colors[0]  # sharp keyhole slot
            elif (x, y) in ((6, 5), (7, 5)):
                c = mix(colors[4], LIT, 0.30)  # top-left clasp glint
            else:
                c = rim(c, x, y, 6, 5, 10, 9)
            img.putpixel((x, y), c)
    return img


def _front(side, latch):
    """The side with its latch painted on, for the flat look where models are off."""
    img = side.copy()
    img.paste(latch.crop((6, 5, 10, 9)), (6, 5))
    return img


def chest_tiles():
    out = {}
    for name, (kind, colors, strap, lock) in CHESTS.items():
        side, latch = _panel(kind, colors, strap, False), _latch(lock)
        out.update({name + "_side": side, name + "_top": _panel(kind, colors, strap, True),
                    name + "_latch": latch, name + "_front": _front(side, latch)})
    return out


def chest_blocks():
    out = {}
    for name in CHESTS:
        side, top = name + "_side", name + "_top"
        out[name] = {"model": "faces", "faces": {"front": name + "_front", "side": side, "up": top, "down": top},
                     "parts": {"boxes": [
                         {"from": [1, 0, 1], "to": [15, 9, 15], "faces": {"all": side, "down": top}},
                         {"from": [1.5, 9, 1.5], "to": [14.5, 9.5, 14.5], "faces": {"all": "soot"}},
                         {"from": [0.5, 9.5, 0.5], "to": [15.5, 14, 15.5], "faces": {"all": side, "up": top, "down": top}},
                         {"from": [6.5, 7, 0], "to": [9.5, 11, 1], "faces": {"all": name + "_latch"}}]}}
    for name, source in SAME_LOOK.items():
        out[name] = dict(out[source])
    for name in out:
        if name not in ("chest", "ruin_sealed_chest"):  # the others are registered with the factory group
            out[name]["feature"] = "factory"
    return out
