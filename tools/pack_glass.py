"""Building glass of the survival base: clear and sixteen dyes, each as a block and a thin pane,
with a line between neighbours (`glass`, `glass_pane`) or joined into one sheet (`sheet_glass`,
`sheet_glass_pane`), plus light-blocking tinted glass (`tinted_glass`)."""
from pack_fine_terrain import tile
from pack_groves import DYES, shades
from pack_iso import iso_cube
from pack_palette import RAMPS, TILE, new_tile

COLORS = (
    "white", "black", "red", "orange", "yellow", "green", "blue", "purple",
    "light_gray", "gray", "brown", "lime", "cyan", "light_blue", "magenta", "pink",
)
KINDS = {"glass": "line", "sheet_glass": "sheet"}
CLEAR = "#eaf6f2"  # display colour of white light after one block
TINTS = {
    "white": "#dcdce0", "black": "#4a4c58", "red": "#e0605c", "orange": "#f0a058",
    "yellow": "#f2dc70", "green": "#78c078", "blue": "#7088e0", "purple": "#a880e0",
    "light_gray": "#b8bcc4", "gray": "#6c727a", "brown": "#9c7458", "lime": "#a4dc60",
    "cyan": "#58c4c4", "light_blue": "#74c8e8", "magenta": "#d880ce", "pink": "#f4a8c0",
}
EXTRA_HEX = {"light_gray": "#9d9d97", "gray": "#474f52", "brown": "#835432",
             "light_blue": "#3ab3da", "pink": "#f38baa"}
BODY = 88  # how solid the coloured body is where light is not traced through it
TINTED_GLASS = "tinted_glass"
TINTED_HEX = "#2b2838"
TINTED_TINT = "#343040"
TINTED_BODY = 205


def _ramp(color):
    fixed = {"white": RAMPS["snow"], "black": RAMPS["coal"], "purple": shades(DYES["violet"])}
    if color in fixed:
        return fixed[color]
    if color in EXTRA_HEX:
        return shades(EXTRA_HEX[color])
    return shades(DYES[color])


def _glass(ramp, size=TILE, body=BODY):
    """Crisp 1px light-tinted frame, subtle inner corners, and delicate diagonal glints."""
    if size > TILE:
        return _fine_glass(ramp, size, body)
    img = new_tile()
    img.paste((*ramp[2][:3], body), (1, 1, TILE - 1, TILE - 1))
    for i in range(TILE):
        img.putpixel((i, 0), ramp[3] if i < 15 else ramp[2])
        img.putpixel((0, i), ramp[3] if i < 15 else ramp[2])
        if i > 0:
            img.putpixel((i, 15), ramp[1] if i > 1 else ramp[2])
            img.putpixel((15, i), ramp[1] if i > 1 else ramp[2])
    # Subtle inner corner accents
    for p in ((1, 1), (14, 1), (1, 14)):
        img.putpixel(p, (*ramp[3][:3], min(255, body + 58)))
    img.putpixel((14, 14), (*ramp[1][:3], min(255, body + 58)))
    # Delicate diagonal pixel glints
    for x, y in ((3, 4), (4, 3), (3, 6), (4, 5), (5, 4)):
        img.putpixel((x, y), ramp[4])
    for x, y in ((11, 12), (12, 11)):
        img.putpixel((x, y), (*ramp[4][:3], 210))
    return img


def _fine_glass(ramp, size, body=BODY):
    """The same pane with a lit and a shaded side to its frame and thinner glints."""
    def color(xd, yd, x, y):
        near, far = min(xd, yd), TILE - max(xd, yd)
        if min(near, far) < 1:
            outer = min(near, far) < 0.5
            return ramp[3 if outer else 2] if near <= far else ramp[1 if outer else 2]
        slope, along = xd - yd, xd + yd
        if abs(slope - 1) < 0.5 and 5 < along < 16 or abs(slope - 2.5) < 0.3 and 7 < along < 13:
            return ramp[4]
        if abs(slope - 4) < 0.5 and 16 < along < 20.5:
            return ramp[3]
        return (*ramp[2][:3], body) if body else None
    return tile(size, color)


def _edge(ramp):
    img = new_tile()
    img.paste(tuple(ramp[2]), (0, 0, TILE, TILE))
    return img


def glass_tiles(size=TILE):
    edge = new_tile()
    edge.paste((169, 194, 198, 255), (0, 0, TILE, TILE))
    out = {"glass_edge": edge}
    for color in COLORS:
        ramp = _ramp(color)
        out[f"glass_{color}"], out[f"glass_edge_{color}"] = _glass(ramp, size), _edge(ramp)
    out[TINTED_GLASS] = _glass(shades(TINTED_HEX), size, TINTED_BODY)
    return out


def _pane(tile, edge):
    """Two pixels thick: a post that reaches out to its neighbours like a fence."""
    def box(lo, hi):
        sides = {side: tile for side in ("north", "south", "east", "west")}
        return {"from": lo, "to": hi, "faces": {**sides, "up": edge, "down": edge}}
    return {"core": [box([7, 0, 7], [9, 16, 9])], "arm": [box([9, 0, 7], [16, 16, 9])], "fence": True}


def glass_blocks():
    out = {}
    for kind, joins in KINDS.items():
        for color in ("", *COLORS):
            tail = "_" + color if color else ""
            look = {"model": "faces", "render": "translucent", "faces": {"all": "glass" + tail}, "joins": joins,
                    "inside": {"tint": TINTS.get(color, CLEAR)}}
            out[kind + tail] = look
            out[f"{kind}_pane{tail}"] = look | {"parts": _pane("glass" + tail, "glass_edge" + tail)}
    out[TINTED_GLASS] = {"model": "faces", "render": "translucent", "faces": {"all": TINTED_GLASS},
                         "joins": "sheet", "inside": {"tint": TINTED_TINT}}
    return out


def glass_icons(tile, color=""):
    """Framed glass shows a cross of bars, seamless glass only its outer edge."""
    barred = tile.copy()
    middle = tile.width // 2
    for i in range(tile.width):
        barred.putpixel((middle, i), tile.getpixel((0, i)))
        barred.putpixel((i, middle), tile.getpixel((i, 0)))
    return {"glass" + color: iso_cube(barred, barred), "sheet_glass" + color: iso_cube(tile, tile),
            "glass_pane" + color: barred, "sheet_glass_pane" + color: tile}
