"""Material tiles for the modelled hand gear (bows, blades, tool heads).

Each box of the client's gear models samples one of these: `held_wood`,
`held_wrap`, `held_cord`, `held_feather` and one `held_head_{material}` per
tier. Drawn on the 16 px grid; finer sizes add a second layer of speckle."""
from pack_canvas import Canvas
from pack_palette import RAMPS, h, ramp

_HEADS = {
    "wood": RAMPS["wood"], "stone": RAMPS["slate"], "flint": RAMPS["basalt"],
    "copper": RAMPS["copper"], "bronze": RAMPS["bronze"], "iron": RAMPS["tin"], "steel": RAMPS["pearl"],
}
_WOOD = ramp("#3c261e", "#533527", "#6e4830", "#8a5e3a", "#a67848")
_WRAP = ramp("#2c1c16", "#43291c", "#5c3a24", "#75492c", "#8e5c38")
_CORD = ramp("#8f8b80", "#b3ae9f", "#d2cdbc", "#e8e3d3", "#f8f4e6")
_FEATHER = ramp("#6f1f22", "#9c2f2c", "#c4453a", "#dfdcd6", "#f6f4ee")


def _tile(size, color_at):
    c = Canvas(size)
    step = 16 / size if size > 16 else 1
    cells = size if size > 16 else 16
    for j in range(cells):
        for i in range(cells):
            x, y = i * step, j * step
            c.rect(x, y, x + step, y + step, color_at(int(x), int(y), h(i, j, 911)))
    return c.image()


def _wood(x, y, n):
    # Grain runs up the shaft.
    return _WOOD[min(4, max(0, (3, 2, 3, 1)[x % 4] + (n > 0.86) - (n < 0.12)))]


def _wrap(x, y, n):
    band = (x + y * 2) % 6
    return _WRAP[0 if band < 1 else 3 if band < 3 and n > 0.3 else 2]


def _cord(x, y, n):
    return _CORD[3 if (x + y) % 3 else 1]


def _feather(x, y, n):
    return _FEATHER[(3 if y % 7 < 3 else 2) if (x + y) % 5 else 1]


def _head(colors):
    def at(x, y, n):
        # A bright leading edge, a darker back and a few scratches.
        base = 4 if (x + y) % 11 == 0 else 3 if x % 8 < 3 else 2
        return colors[min(4, max(0, base + (n > 0.9) - (n < 0.1)))]
    return at


def gear_tiles(size=16):
    tiles = {"held_wood": _tile(size, _wood), "held_wrap": _tile(size, _wrap),
             "held_cord": _tile(size, _cord), "held_feather": _tile(size, _feather)}
    for name, colors in _HEADS.items():
        tiles["held_head_" + name] = _tile(size, _head(colors))
    return tiles
