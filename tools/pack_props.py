"""Workbench, furnace, torch and ladders: tiles and box models of the everyday props.

Boxes are in 1/16 units, multiples of 0.5, drawn facing north. A box face shows the
part of its tile the box covers, so tiles are painted with the model in mind. The flat
`faces` stay as the look where models are off. Tiles are 16-native pixel art."""
from pack_chests import mix, rim
from pack_palette import RAMPS, TILE, blend, centered, h, new_tile, pick, ramp
from pack_terrain import plank_color

WOOD, STEEL, SLATE, AMBER = RAMPS["wood"], RAMPS["steel"], RAMPS["slate"], RAMPS["amber"]
LEG = ramp("#38231c", "#523326", "#6c4532", "#865a40", "#a27252")
SOOT = ramp("#18151d", "#231f2a", "#302b38")
FIRE = ramp("#241416", "#6e2210", "#c9561a", "#f59d2c", "#ffe07d")
MODEL_ICONS = ("workbench", "furnace")  # item icons that show the model
FLAT_ICONS = ("ladder_wood", "rope_ladder")  # thin things read better from the front
FIRE_LIGHT = {"level": 14, "color": "#ffb25a"}
DARK, LIGHT = (28, 18, 16), (255, 238, 208)


def _tile(color):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), color(x, y))
    return img


def _oak(x, y, v, seed, grain_y=True):
    """Warm pixel-art oak grain helper."""
    g = centered(h(x // 4 if grain_y else x, y if grain_y else y // 4, seed), 0.14)
    return blend(WOOD, max(0.08, min(0.96, v + g)))


def _bench_top(x, y):
    """Iconic 3x3 inlaid crafting grid framed by a warm beveled oak border and corner dowels."""
    # Outer beveled oak frame (2px wide)
    if x < 2 or x > 13 or y < 2 or y > 13:
        if (x, y) in ((1, 1), (14, 1), (1, 14), (14, 14)):
            return LEG[1]  # corner dowels
        c = _oak(x, y, 0.56 if (x < 2 or y < 2) else 0.44, 81)
        return rim(c, x, y, 0, 0, 16, 16)
    # 3x3 grid inside (2..13, 2..13) — 4px pitch: 3px cell + 1px groove on 5, 9
    lx, ly = x - 2, y - 2
    if lx in (3, 7) or ly in (3, 7):
        return mix(WOOD[0], DARK, 0.35)
    # Recessed cell bevel with warm inner wood tone
    cx, cy = lx % 4, ly % 4
    cell = (lx // 4) + (ly // 4) * 3
    v = 0.68 + centered(h(cell, 3, 81), 0.10)
    if cx == 0 or cy == 0:
        v += 0.14
    elif cx == 2 or cy == 2:
        v -= 0.08
    return blend(WOOD, max(0.18, min(0.95, v + centered(h(x, y, 82), 0.06))))


def _bench_edge(x, y):
    """Thick oak tabletop apron with lit upper bevel and subtle plank grain."""
    if y == 0:
        return mix(_oak(x, y, 0.72, 82), LIGHT, 0.18)
    if y == 2:
        return mix(_oak(x, y, 0.30, 82), DARK, 0.25)
    return _oak(x, y, 0.56, 82)


def _bench_leg(x, y):
    """Sturdy vertical walnut/oak leg with left highlight and right shadow."""
    side = (0.18 if x in (1, 12) else -0.16 if x in (3, 14) else 0.0)
    return blend(LEG, max(0.10, min(0.92, 0.56 + side + centered(h(x, y // 3, 83), 0.12))))


def _bench_drawer(x, y):
    """Beveled oak drawer front with a neat metallic pull handle."""
    if y == 5 and x in (7, 8):
        return pick(STEEL, 0.88 if x == 7 else 0.62)
    if y == 6 and x in (7, 8):
        return mix(WOOD[0], DARK, 0.28)
    c = _oak(x, y, 0.48, 84)
    return rim(c, x, y, 3, 3, 13, 8)


def _bench_side(x, y):
    """Warm carpentry workbench side: beveled top, legs, paneled oak, and hand tools."""
    if y < 3:
        return _bench_edge(x, y)
    if x in (1, 2, 3, 12, 13, 14):
        return _bench_leg(x, y)
    if x in (0, 15):
        return _oak(x, y, 0.36 if x == 0 else 0.28, 86, False)
    if y < 8:
        return _bench_drawer(x, y)
    # Warm paneled oak back (rows 8..15) replacing the old black cavity
    panel = _oak(x, y, 0.36 if (y % 4 == 3 or y == 8) else 0.48, 87)
    if y == 8:
        panel = mix(panel, DARK, 0.30)  # overhang shadow under drawer
    if y == 14:
        return mix(WOOD[1], LIGHT, 0.12)  # lower shelf stretcher
    if y == 15:
        return mix(WOOD[0], DARK, 0.25)
    # Hand saw (left side: handle + steel blade)
    saw = {(5, 9): LEG[3], (6, 9): LEG[4], (5, 10): LEG[2],
           (6, 10): STEEL[4], (6, 11): STEEL[3], (6, 12): STEEL[2], (6, 13): STEEL[3]}
    # Hammer (right side: steel head + wooden shaft)
    hammer = {(9, 9): STEEL[4], (10, 9): STEEL[3], (11, 9): STEEL[2],
              (9, 10): STEEL[2], (10, 10): LEG[3], (10, 11): LEG[2], (10, 12): LEG[3], (10, 13): LEG[2]}
    tool = saw.get((x, y)) or hammer.get((x, y))
    return tool if tool else panel


def _masonry(x, y):
    """Dressed carved stone courses in a running bond with beveled top-left edges."""
    row = y // 4
    along = (x + (row % 2) * 4) % TILE
    bx, by = along % 8, y % 4
    if by == 3 or bx == 7:
        return SLATE[0]
    tone = 0.56 + centered(h(along // 8, row, 95), 0.24)
    edge = 0.18 if by == 0 else (0.10 if bx == 0 else (-0.10 if by == 2 else 0.0))
    return blend(SLATE, max(0.24, min(0.95, tone + edge + centered(h(x, y, 96), 0.08))))


def _embers(x, y):
    """Warm layered coal bed under bright dancing flame tongues."""
    if y >= 11:
        coal = 0.42 + centered(h(x // 2, y, 98), 0.36) + (0.26 if (x + y) % 3 == 0 else 0.0)
        return blend(FIRE, max(0.16, min(0.98, coal)))
    # Three lively flame peaks centered around x = 5, 8, 11
    height = 7.0 - abs(x - 7.5) * 0.45 - (1.2 if x in (5, 8, 10) else 0.0)
    if y < height:
        return FIRE[0]
    heat = (y - height) / max(1.0, 11.5 - height) + centered(h(x, y // 2, 97), 0.18)
    return blend(FIRE, max(0.22, min(1.0, heat)))


def _furnace_front(x, y):
    """Carved stone hearth with arched firebox bezel and glowing embers (zero metal)."""
    # Arched opening: wider lower hearth (4..11, 8..12), narrower corbeled top (5..10, 7)
    in_fire = (4 <= x < 12 and 8 <= y < 13) or (5 <= x < 11 and y == 7)
    if in_fire:
        # Bright glowing flame & ember bed inside (3..12, 6..13) for hearth() emission
        if y == 12:
            return FIRE[3] if x in (5, 6, 8, 9, 10) else FIRE[2]
        if y == 11:
            return FIRE[4] if x in (6, 7, 8, 9) else FIRE[2]
        if y == 10:
            return FIRE[4] if x in (7, 8) else (FIRE[3] if x in (6, 9) else FIRE[1])
        if y == 9:
            return FIRE[3] if x in (6, 8) else (FIRE[2] if x in (5, 7, 9, 10) else FIRE[0])
        if y == 8:
            return FIRE[2] if x in (7, 8) else FIRE[0]
        return FIRE[0]
    # Chiseled neutral stone hearth surround (kept cool/neutral so metal share == 0)
    if 3 <= x < 13 and 6 <= y < 14:
        if y == 6:
            return SLATE[4] if 4 <= x < 12 else SLATE[2]
        if y == 13:
            return SLATE[1] if x in (3, 12) else SLATE[2]
        return SLATE[3] if x == 3 else (SLATE[1] if x == 12 else SLATE[2])
    c = _masonry(x, y)
    # Subtle warm soot darkening just above the arch lip (staying neutral stone)
    if 4 <= x < 12 and y == 5:
        return mix(c, SOOT[1], 0.32)
    return c


def _stick(x, y):
    """Clean vertical oak torch shaft with warm grain and subtle bevel."""
    edge = 0.14 if x in (1, 5, 9, 13) else (-0.10 if x % 4 == 3 else 0.0)
    return blend(WOOD, max(0.18, min(0.92, 0.48 + edge + centered(h(x, y // 2, 99), 0.14))))


def _flame(x, y):
    """Vibrant glowing torch flame cluster with a bright pale-gold core and amber halo."""
    dx = (x - 7.5) / 6.5
    dy = (y - 9.5) / 7.5
    heat = 1.0 - (dx * dx * 0.72 + dy * dy * 0.58)
    v = heat + centered(h(x, y, 100), 0.22)
    return blend(AMBER, max(0.22, min(1.0, v)))


def _rung(x, y):
    """Seamless horizontal oak grain for ladder rails and rungs."""
    wave = (x + (y % 4) * 4) % TILE
    grain = centered(h(wave // 4, y // 2, 101), 0.16)
    bevel = 0.14 if y % 4 == 1 else (-0.10 if y % 4 == 3 else 0.0)
    return blend(WOOD, max(0.18, min(0.94, 0.58 + grain + bevel)))


def _rope(x, y):
    """Braided warm hemp rope with crisp diagonal strand twists."""
    straw = RAMPS["sand"]
    twist = (x + y) % 3
    v = 0.74 if twist == 0 else (0.52 if twist == 1 else 0.32)
    return blend(straw, max(0.14, min(0.96, v + centered(h(x, y, 102), 0.10))))


def _ladder_flat(rail, rung):
    """A clear tile with two sturdy rails, four beveled rungs, and contact shadows."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            if x in (2, 3, 12, 13):
                c = rail(x, y)
                if x in (2, 12):
                    c = mix(c, LIGHT, 0.18)
                else:
                    c = mix(c, DARK, 0.18)
                img.putpixel((x, y), c)
            elif y % 4 == 1 and 1 <= x < 15:
                img.putpixel((x, y), mix(rung(x, y), LIGHT, 0.14))
            elif y % 4 == 2 and 1 <= x < 15:
                img.putpixel((x, y), mix(rung(x, y), DARK, 0.32))
    # Tie/join highlight where rungs cross rails
    for ry in (1, 5, 9, 13):
        for rx in (2, 3, 12, 13):
            img.putpixel((rx, ry), mix(rung(rx, ry), LIGHT, 0.18))
            if ry + 1 < TILE:
                img.putpixel((rx, ry + 1), mix(rung(rx, ry + 1), DARK, 0.35))
    return img


def prop_tiles():
    return {"workbench_top": _tile(_bench_top), "workbench_side": _tile(_bench_side),
            "workbench_edge": _tile(_bench_edge), "workbench_leg": _tile(_bench_leg),
            "workbench_drawer": _tile(_bench_drawer), "bench_board": _tile(lambda x, y: plank_color(WOOD, x, y, 63)),
            "furnace_side": _tile(_masonry), "furnace_front": _tile(_furnace_front), "furnace_fire": _tile(_embers),
            "soot": _tile(lambda x, y: pick(SOOT, h(x, y, 97))),
            "iron_bar": _tile(lambda x, y: pick(STEEL, 0.62 + centered(h(x, y, 85), 0.2))),
            "torch_stick": _tile(_stick), "torch_flame": _tile(_flame),
            "ladder_wood": _ladder_flat(_rung, _rung), "ladder_rail": _tile(_rung),
            "rope_ladder": _ladder_flat(_rope, _rung), "rope": _tile(_rope)}


def _box(lo, hi, faces):
    return {"from": lo, "to": hi, "faces": {"all": faces} if isinstance(faces, str) else faces}


def _workbench():
    drawer = {"all": "bench_board", "front": "workbench_drawer", "south": "workbench_drawer"}
    legs = [_box([x, 0, z], [x + 3, 13, z + 3], "workbench_leg") for x in (1, 12) for z in (1, 12)]
    return [_box([0, 13, 0], [16, 16, 16], {"all": "workbench_edge", "up": "workbench_top", "down": "bench_board"}),
            *legs, _box([3, 8, 1.5], [13, 13, 14.5], drawer), _box([2, 2, 2], [14, 3.5, 14], "bench_board")]


def _furnace():
    stone = "furnace_side"
    return [_box([0, 0, 0], [16, 3, 16], stone),
            _box([1, 3, 1], [4, 9, 15], stone), _box([12, 3, 1], [15, 9, 15], stone),
            _box([4, 3, 6], [12, 9, 15], {"all": stone, "front": "furnace_fire"}),
            _box([1, 9, 1], [15, 13, 15], stone), _box([0, 13, 0], [16, 14.5, 16], stone),
            _box([4, 14.5, 4], [12, 16, 12], {"all": stone, "up": "soot"}),
            _tongue([4.5, 3, 4.5], [7.5, 6.5, 5.5]), _tongue([8, 3, 4.5], [11, 6, 5.5]),
            *[_box([x, 3, 2], [x + 1, 7, 3], "iron_bar") for x in (5.5, 9.5)]]


def _tongue(lo, hi, faces="torch_flame"):
    return {**_box(lo, hi, faces), "flame": True}


def _torch(leaning):
    boxes = [_box([7, 0, 7], [9, 9, 9], "torch_stick"), _box([6.5, 8, 6.5], [9.5, 9, 9.5], "iron_bar"),
             _tongue([6.5, 9, 6.5], [9.5, 12, 9.5]), _tongue([7.5, 12, 7.5], [8.5, 13.5, 8.5])]
    for box in boxes if leaning else ():  # out of the north wall
        box["tilt"] = {"dir": "south", "deg": 25, "pivot": [8, 0, 8], "shift": [0, 3, -5.5]}
    return boxes


def _ladder(rail, width):
    rails = [_box([x, 0, 14], [x + width, 16, 14 + width], rail) for x in (2, 14 - width)]
    return rails + [_box([1, y, 13], [15, y + 1.5, 14], "ladder_rail") for y in (1.5, 5.5, 9.5, 13.5)]


def prop_blocks():
    b = {"workbench": {"model": "faces", "faces": {"up": "workbench_top", "down": "bench_board", "side": "workbench_side"},
                       "parts": {"boxes": _workbench()}},
         "furnace": {"model": "faces", "faces": {"front": "furnace_front", "side": "furnace_side", "up": "furnace_side",
                                                 "down": "furnace_side"}, "parts": {"boxes": _furnace()}}}
    # The torch is a five-variant family: north, east, south, west wall and floor.
    # Wall variants are authored on the north wall and turned.
    for turns, label in enumerate(("north", "east", "south", "west", "floor")):
        parts = {"boxes": _torch(label != "floor")}
        if 0 < turns < 4:
            parts["rotate_y"] = turns
        b["torch_" + label] = {"model": "faces", "render": "cutout", "faces": {"all": "torch"},
                               "light": dict(FIRE_LIGHT), "parts": parts}
    # The wooden ladder turns with the player, so the game owns its shape (mw-sandbox `construction`).
    b["rope_ladder"] = {"feature": "factory", "model": "faces", "render": "cutout", "faces": {"all": "rope_ladder"},
                        "parts": {"boxes": _ladder("rope", 1)}}
    return b
